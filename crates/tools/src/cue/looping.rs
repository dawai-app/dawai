//! What `cue` does to the loop: some bars that go round, for everybody. How it's read, and what a reply says besides when it
//! lands.
use super::{Action, does};
use crate::places::plain;
use crate::undo::whose;
use crate::{Call, Refusal};
use serde_json::Value;
use song::Who;
use stage::{Act, Asked, Loops, Refused, Stage, Told, bars_in_words};
use time::{BarBeat, Ticks, TimeMap};

type Band = (Ticks, Ticks);

const SUCH: &str = r#"{"loop": "bars 17-20"}"#;

fn wrong(wrong: impl Into<String>) -> Refusal {
    Refusal::new(wrong, format!("Use {SUCH}"))
}

/// `bars 17-20`, `17-20`, `bar 17`, `17`, `on`, `off` or `remove`.
pub fn read(value: &Value, stage: &Stage) -> Result<Action, Refusal> {
    let text = match value {
        Value::String(text) => plain(text).replace('–', "-"),
        Value::Number(bar) => bar.to_string(),
        _ => return Err(anything_else()),
    };
    let loops = match text.as_str() {
        "on" if stage.looping().is_none() => {
            return Err(Refusal::new(
                "There's no loop to turn on",
                format!("Say which bars: {SUCH}"),
            ));
        }
        "on" => Loops::On,
        "off" => Loops::Off,
        "remove" => Loops::Remove,
        bars => these(bars, stage)?,
    };
    does(vec![Act::Loop(loops)], stage.title_of(loops))
}

fn anything_else() -> Refusal {
    wrong("`loop` takes bars of the song, \"off\", \"on\" or \"remove\"")
}

fn these(text: &str, stage: &Stage) -> Result<Loops, Refusal> {
    let bars = text.strip_prefix("bars").or(text.strip_prefix("bar"));
    let bars = bars.unwrap_or(text).trim();
    let is_of_bars = |c: char| c.is_ascii_digit() || " -|.+/".contains(c);
    if !bars.starts_with(|c: char| c.is_ascii_digit()) || !bars.chars().all(is_of_bars) {
        return Err(anything_else());
    }
    let (first, last) = bars.split_once('-').unwrap_or((bars, bars));
    let read = |bar: &str| bar.trim().parse::<i64>().ok();
    let Some((first, last)) = read(first).zip(read(last)) else {
        return Err(wrong("A loop is made of whole bars"));
    };
    if first > last {
        return Err(Refusal::new(
            format!("Bars {first}-{last} are the wrong way round"),
            format!("Use {{\"loop\": \"bars {last}-{first}\"}}"),
        ));
    }
    let map = time_map(stage);
    let start = |bar| map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 }).ok();
    let from = start(first).filter(|_| first >= 1);
    let to = last.checked_add(1).and_then(start);
    let Some((from, to)) = from.zip(to) else {
        return Err(wrong(format!("The song has no bars {first}-{last}")));
    };
    Ok(Loops::These { from, to })
}

/// The bars of the song with every edit in it, as everything an agent writes.
fn time_map(stage: &Stage) -> TimeMap {
    stage::time_map(stage.song().records())
}

/// The stage only knows that it takes more bars, and here they are.
pub fn with_more_bars(why: Refused, acts: &[Act], stage: &Stage) -> Refused {
    let these = acts.iter().find_map(|act| match act {
        Act::Loop(Loops::These { from, to }) => Some((*from, *to)),
        _ => None,
    });
    match (why, these) {
        (Refused::Stage { wrong, fix }, Some((from, to))) if fix == stage::MORE_BARS => {
            let map = time_map(stage);
            let (first, last) = (map.bar_beat(from).bar, map.bar_beat(Ticks(to.0 - 1)).bar);
            let twice = last + (last - first + 1);
            let fix = format!("{fix}, such as {{\"loop\": \"bars {first}-{twice}\"}}");
            Refused::Stage { wrong, fix }
        }
        (why, _) => why,
    }
}

/// A person's is for the same moment.
pub fn persons_first(call: &Call, number: u64, by: &Who) -> Refusal {
    let stage = call.dawai.stage();
    let mut waiting = stage.waiting().into_iter();
    let theirs = waiting.find(|one| one.number == number);
    let theirs = theirs.and_then(|one| loop_in(&one.acts));
    let what = begins(called(call, by, theirs));
    Refusal::new(
        format!("{what} is for the same moment, so this one won't happen"),
        "Leave it, or ask them",
    )
}

fn loop_in(acts: &[Act]) -> Option<Loops> {
    acts.iter().find_map(|act| match act {
        Act::Loop(loops) => Some(*loops),
        _ => None,
    })
}

/// `Moss's loop of bars 5-8`.
fn called(call: &Call, who: &Who, loops: Option<Loops>) -> String {
    let whose = match who == call.by {
        true => "Your".into(),
        false => whose(call, who),
    };
    let stage = call.dawai.stage();
    match loops.map(|loops| (loops, stage.band_of(loops))) {
        Some((_, Some(band))) => format!("{whose} loop of {}", words(stage, band)),
        Some((loops, None)) => format!("{whose} cue to {}", stage.title_of(loops)),
        None => format!("{whose} loop"),
    }
}

fn words(stage: &Stage, band: Band) -> String {
    bars_in_words(stage.time_map(), band)
}

fn begins(text: impl AsRef<str>) -> String {
    let mut letters = text.as_ref().chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// The word for one bar or for more: `bars 17-20 go round`, and `bar 17 goes round`.
fn go<'a>(bars: &str, one: &'a str, more: &'a str) -> &'a str {
    let is_more = bars.starts_with("bars") || bars.starts_with("Bars");
    if is_more { more } else { one }
}

/// How the loop was before a cue, for saying what that changes.
pub struct Before {
    /// What the cue does about it, and the bars that go round by that.
    does: Option<(Loops, Option<Band>)>,
    /// The loop that was on, also with the song elsewhere.
    on: Option<Band>,
    /// The song went round it, or came to it.
    comes_there: bool,
    /// It would be as it is.
    same: bool,
    /// Every cue that was waiting and does something about the loop.
    waiting: Vec<(u64, String)>,
    was_playing: bool,
}

impl Before {
    pub fn new(call: &Call, acts: &[Act]) -> Before {
        let stage = call.dawai.stage();
        let now = stage.looping();
        let on = now.as_ref().filter(|now| now.is_on);
        let on = on.map(|now| (now.from, now.to));
        let does = loop_in(acts).map(|loops| (loops, stage.band_of(loops)));
        let waiting = stage.waiting();
        // Something that waits can still change it, and then it isn't sure.
        let is_sure = !waiting.iter().any(|one| turns(&one.acts));
        let was_playing = call.dawai.playback().is_playing;
        let is_there = !was_playing || stage.goes_round_now().is_some();
        let same = match does {
            Some((Loops::These { .. } | Loops::On, band)) => band == on && on.is_some() && is_there,
            Some((Loops::Off, _)) => on.is_none(),
            Some((Loops::Remove, _)) => now.is_none(),
            None => false,
        };
        let loops = waiting.iter().filter_map(|one| {
            let what = called(call, &one.who, Some(loop_in(&one.acts)?));
            Some((one.number, what))
        });
        Before {
            does,
            on,
            same: same && is_sure,
            waiting: loops.collect(),
            comes_there: stage.course().goes_round().is_some(),
            was_playing,
        }
    }

    pub fn does_something(&self) -> bool {
        self.does.is_some()
    }

    /// `Bars 17-20 go round already`, if the cue leaves it as it is.
    pub fn like_that(&self, stage: &Stage) -> Option<String> {
        self.same.then(|| match self.on {
            Some(band) => {
                let bars = begins(&words(stage, band));
                format!("{bars} {} round already", go(&bars, "goes", "go"))
            }
            None => "Nothing is looping".into(),
        })
    }

    /// `, and bars 17-20 go round`, after `It plays from 17|1`.
    pub fn from_the_start(&self, stage: &Stage) -> String {
        let Some((_, Some(band))) = self.does else {
            return String::new();
        };
        let bars = words(stage, band);
        format!(", and {bars} {} round", go(&bars, "goes", "go"))
    }

    /// What's worth knowing about it, each as a sentence. `asked` is what became of it.
    pub fn says(&self, call: &Call, acts: &[Act], asked: &Asked) -> Vec<String> {
        let stage = call.dawai.stage();
        let lands = asked.waiting.as_ref().map(|waiting| waiting.lands);
        // Another cue can take the song elsewhere before it lands, and then nobody can say yet.
        let is_before =
            |running: Ticks| lands.is_some_and(|at| at.is_none_or(|at| running <= at.running));
        let is_sure = !stage.waiting().iter().any(|one| {
            let at = one.lands.map(|at| at.running);
            one.number != asked.number && turns(&one.acts) && at.is_some_and(is_before)
        });
        let mut says = vec![];
        if is_sure {
            says.extend(match self.does {
                Some((_, Some(band))) => self.comes_on(stage, acts, band, asked),
                Some((_, None)) => self.goes_off(stage, lands.is_some()),
                None => self.is_left(stage, acts, lands.is_some()),
            });
        }
        let still = stage.waiting();
        let is_there = |number: u64| still.iter().any(|one| one.number == number);
        let landed = asked.landed.iter().flat_map(|landed| &landed.cues);
        let landed: Vec<u64> = landed.copied().collect();
        for (number, what) in self.waiting.iter().filter(|_| self.does.is_some()) {
            if !is_there(*number) && !landed.contains(number) {
                says.push(format!("{what} was still waiting, and won't happen now."));
            }
        }
        says
    }

    fn comes_on(&self, stage: &Stage, acts: &[Act], band: Band, asked: &Asked) -> Vec<String> {
        let bars = words(stage, band);
        let first = stage.time_map().bar_beat(band.0).bar;
        let goes = |to: &Act| matches!(to, Act::Play { from: Some(_) });
        // Where it goes is in the title then.
        let has_jump = acts.iter().any(goes);
        if let Some(waiting) = &asked.waiting {
            let Some(at) = waiting.lands.filter(|_| !has_jump) else {
                return vec![];
            };
            let mut says = vec![match stage.stays_in(band, at.running) {
                true => format!(
                    "The song is in {} then, so it doesn't jump.",
                    go(&bars, "it", "them")
                ),
                false => format!("The song jumps to bar {first} then."),
            }];
            let on = self.on.filter(|on| *on != band && self.comes_there);
            if let Some(on) = on {
                let bars = begins(&words(stage, on));
                says.push(format!(
                    "{bars} {} round until then.",
                    go(&bars, "goes", "go")
                ));
            }
            return says;
        }
        let went = asked
            .landed
            .as_ref()
            .is_some_and(|landed| landed.turn.is_some());
        let they = go(&bars, "it goes", "they go");
        match (stage.is_playing(), went) {
            // It says where the song plays from.
            (true, _) if !self.was_playing || has_jump => vec![],
            (true, true) => vec![format!("The song is at bar {first} now.")],
            (true, false) => vec![],
            // Nothing plays, so what counts is where Play would begin, and not where the song stands.
            (false, _) => {
                let play_at = stage.play_begins_at();
                // A loop that starts after the song's end doesn't keep the song going to it.
                let end = stage.song().records().ends_at();
                let before_end = end.is_none_or(|end| band.0 <= end.max(play_at));
                let place = |at: Ticks| {
                    let at = stage.time_map().bar_beat(at);
                    format!("{}|{}", at.bar, (at.beat * 1000.0).round() / 1000.0)
                };
                let them = go(&bars, "it", "them");
                let stands = if play_at >= band.1 {
                    format!("Play begins at {}, past {them}", place(play_at))
                } else if before_end || stage.goes_round_now().is_some() {
                    return vec![format!("{} round once the song plays.", begins(they))];
                } else {
                    let at = place(stage.now().song);
                    format!("The song stands at {at}, outside {them}")
                };
                vec![format!(
                    "{stands}. Play it from bar {first} to hear {them}."
                )]
            }
        }
    }

    fn goes_off(&self, stage: &Stage, waits: bool) -> Vec<String> {
        let last = self
            .on
            .filter(|_| self.comes_there)
            .map(|on| stage.time_map().bar_beat(Ticks(on.1.0 - 1)).bar);
        let then = if waits { " then" } else { "" };
        let says = last.map(|last| format!("The song{then} goes on past bar {last}."));
        says.into_iter().collect()
    }

    /// It stays on, also after a jump to a place outside.
    fn is_left(&self, stage: &Stage, acts: &[Act], waits: bool) -> Vec<String> {
        let Some(on) = self.on else {
            return vec![];
        };
        let to = acts.iter().find_map(|act| match act {
            Act::Play { from } => from.filter(|at| !(on.0..on.1).contains(at)),
            _ => None,
        });
        let Some(to) = to else {
            return vec![];
        };
        let (bars, then) = (words(stage, on), if waits { " then" } else { "" });
        vec![match to < on.0 {
            true => format!(
                "The song{then} plays on into {bars}, and {} round.",
                go(&bars, "that goes", "those go")
            ),
            false => format!(
                "The loop of {bars} stays on, but the song is past {}{then}.",
                go(&bars, "it", "them")
            ),
        }]
    }
}

/// What an agent is told of a cue or an edit of its own that waited, if the loop had to do with it.
pub fn told(call: &Call, number: u64, what: &Told) -> Option<String> {
    let stage = call.dawai.stage();
    match what {
        Told::OtherLoop { by, bars } => {
            let by = call.name_of(by);
            let did = match bars {
                Some(bars) => format!("chose {bars} to loop"),
                None => "turned the loop off".into(),
            };
            Some(format!(
                "#{number} won't happen: {by} {did} instead. If you still want it, ask them first."
            ))
        }
        Told::WentBy { bar, to } => {
            let mut said = format!(
                "#{number} was for bar {bar}, which has gone by and doesn't come round any more."
            );
            let mut waiting = stage.waiting().into_iter();
            let still = waiting.find(|one| one.number == number);
            let lands = still.map_or(*to, |one| one.lands);
            if let Some(at) = lands {
                let bar = stage.time_map().bar_beat(at.song).bar;
                let left = stage.seconds_until(at);
                said += &match left > 0.0 {
                    true => format!(
                        " It lands at bar {bar}, in {} s.",
                        (left * 100.0).round() / 100.0
                    ),
                    false => format!(" It landed at bar {bar}."),
                };
            }
            Some(said)
        }
        _ => None,
    }
}

/// Whether the song can be somewhere else after this, or go round elsewhere.
pub fn turns(acts: &[Act]) -> bool {
    acts.iter()
        .any(|act| matches!(act, Act::Play { from: Some(_) } | Act::Stop | Act::Loop(_)))
}
