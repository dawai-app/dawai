//! What dawai measures of the song for windows, as they're told of it. It's only data: a window picks the words.
use serde_json::{Value as Json, json};
use song::Id;
use time::Ticks;

/// What can be asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToMeasure {
    WholeSong,
    /// From the start of the bar where the song is heard, or would play on.
    FourBars,
    /// Only how far to turn up the limiter on the final mix, so that the whole song is as loud as it aims for.
    Push,
}

impl ToMeasure {
    pub(crate) fn read(what: Option<&Json>) -> Option<ToMeasure> {
        match what?.as_str()? {
            "song" => Some(ToMeasure::WholeSong),
            "4 bars" => Some(ToMeasure::FourBars),
            "push" => Some(ToMeasure::Push),
            _ => None,
        }
    }

    fn written(self) -> &'static str {
        match self {
            ToMeasure::WholeSong => "song",
            ToMeasure::FourBars => "4 bars",
            ToMeasure::Push => "push",
        }
    }
}

/// The one there is. A new one takes its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Measurement {
    /// Its own, for as long as dawai runs.
    pub number: u64,
    pub what: ToMeasure,
    /// For a push: the loudness it's to reach.
    pub aim: Option<f64>,
    /// The first bar and the last.
    pub bars: (i64, i64),
    /// The song's newest change when it was asked for, which is in it. 0 if there was none.
    pub after: u64,
    /// The changes that are in it, although they hadn't landed yet.
    pub not_landed: Vec<u64>,
    /// The names of recordings that aren't loaded, so they're silent in it.
    pub missing: Vec<String>,
    pub how: MeasurementIs,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MeasurementIs {
    Waiting,
    /// From 0 to 1.
    Going(f64),
    /// The same for a push, which takes a few tries. The first is number 1.
    Trying {
        nth: usize,
        done: f64,
    },
    /// The push, which isn't set yet.
    Found(FoundPush),
    Done(Box<Measured>),
    Failed {
        /// For a person, without a capital or a full stop.
        why: String,
        /// The node that broke on the way, if that's why.
        broke: Option<Broke>,
    },
    Cancelled,
}

impl MeasurementIs {
    /// Whether it hasn't ended.
    pub fn goes_on(&self) -> bool {
        use MeasurementIs::{Going, Trying, Waiting};
        matches!(self, Waiting | Going(_) | Trying { .. })
    }
}

/// How far to turn it, in dB, and how loud the song was with that, in LUFS. If it doesn't get there, it's the nearest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundPush {
    pub push: f64,
    pub loudness: f64,
    pub is_reached: bool,
    /// It's as far as it goes.
    pub end: Option<End>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Up,
    Down,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Broke {
    pub node: Id,
    pub name: String,
    /// Nothing for one that's in the song itself.
    pub track: Option<Id>,
}

/// The numbers are as `hear` has them, and not rounded.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    /// In LUFS. Nothing for silence, or what's too quiet for one.
    pub loudness: Option<f64>,
    /// In dB. Nothing for silence.
    pub peak: Option<f64>,
    /// How many samples would clip.
    pub over: u64,
    /// The share of each of the six bands, in dB against all of it.
    pub balance: [Option<f64>; 6],
    /// In the song's order, without Master.
    pub tracks: Vec<OfTrack>,
    /// The worst first. Nothing if there aren't two tracks to compare that can be heard.
    pub clashes: Option<Vec<Clash>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OfTrack {
    pub id: Id,
    /// Why, if nothing is heard of it: one of the words in messages.ts.
    pub silent: Option<&'static str>,
    pub notes: usize,
    /// How many of them begin with a kick's note. Nothing if there's no kick, or all it plays is the kick.
    pub on_kick: Option<usize>,
    /// It reaches neither Master nor another track, so it isn't in the mix.
    pub goes_nowhere: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clash {
    pub tracks: [Id; 2],
    pub hz: (f64, f64),
    pub at: Vec<(Ticks, Ticks)>,
}

pub fn told(one: Option<&Measurement>) -> Json {
    let Some(one) = one else {
        return Json::Null;
    };
    let mut line = json!({
        "measuring": one.number,
        "what": one.what.written(),
        "bars": {"first": one.bars.0, "last": one.bars.1},
        "after": one.after,
    });
    if let Some(aim) = one.aim {
        line["aim"] = aim.into();
    }
    if !one.not_landed.is_empty() {
        line["not_landed"] = one.not_landed.clone().into();
    }
    if !one.missing.is_empty() {
        line["missing"] = one.missing.clone().into();
    }
    let how = match &one.how {
        MeasurementIs::Waiting => "waiting",
        MeasurementIs::Going(done) => {
            line["done"] = hundredths(*done).into();
            "going"
        }
        MeasurementIs::Trying { nth, done } => {
            line["try"] = (*nth).into();
            line["done"] = hundredths(*done).into();
            "going"
        }
        MeasurementIs::Found(found) => {
            line["found"] = json!({
                "push": found.push,
                "loudness": found.loudness,
                "reached": found.is_reached,
            });
            if let Some(end) = found.end {
                line["found"]["end"] = match end {
                    End::Up => "up".into(),
                    End::Down => "down".into(),
                };
            }
            "found"
        }
        MeasurementIs::Done(found) => {
            line["found"] = measured(found);
            "done"
        }
        MeasurementIs::Failed { why, broke } => {
            line["why"] = why.as_str().into();
            if let Some(broke) = broke {
                line["broke"] = json!({"id": broke.node.to_string(), "name": broke.name});
                if let Some(track) = broke.track {
                    line["broke"]["track"] = track.to_string().into();
                }
            }
            "failed"
        }
        MeasurementIs::Cancelled => "cancelled",
    };
    line["how"] = how.into();
    line
}

/// So that it isn't news each time.
fn hundredths(done: f64) -> f64 {
    (done.clamp(0.0, 1.0) * 100.0).round() / 100.0
}

fn measured(found: &Measured) -> Json {
    let tracks = found.tracks.iter().map(|track| {
        let mut said = json!({"id": track.id.to_string(), "notes": track.notes});
        if let Some(why) = track.silent {
            said["silent"] = why.into();
        }
        if let Some(on) = track.on_kick {
            said["on_kick"] = on.into();
        }
        if track.goes_nowhere {
            said["goes_nowhere"] = true.into();
        }
        said
    });
    let mut said = json!({
        "loudness": found.loudness,
        "peak": found.peak,
        "over": found.over,
        "balance": found.balance,
        "tracks": tracks.collect::<Vec<_>>(),
    });
    if let Some(clashes) = &found.clashes {
        let clashes = clashes.iter().map(|clash| {
            let at = clash.at.iter();
            let at = at.map(|(from, to)| json!({"from": from.quarters(), "to": to.quarters()}));
            json!({
                "tracks": clash.tracks.map(|id| id.to_string()),
                "hz": {"from": clash.hz.0, "to": clash.hz.1},
                "at": at.collect::<Vec<_>>(),
            })
        });
        said["clashes"] = clashes.collect();
    }
    said
}

/// Whether it hasn't ended, as it was told.
pub fn goes_on(told: &Json) -> bool {
    let how = told["how"].as_str();
    how.is_some_and(|how| ["waiting", "going"].contains(&how))
}
