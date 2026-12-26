//! Players in words: how it is with one, and what an agent is told when its own fails. `cue` starts and stops them, and `look` shows
//! them.
use crate::about::{info, shown_name};
use crate::look::values::Reading;
use crate::names::Names;
use crate::performed::together;
use crate::places::{Bars, Note, Rows, plain};
use serde_json::json;
use song::{Id, Kind, Records, Value, Who};
use stage::{
    Act, Ended, LeftOut, LoopPlays, OnTrack, PlayerIs, PlayersNote, PointThen, PutRight, Stage,
    Told,
};
use time::Ticks;

/// The most notes, or points of a setting, that one line shows.
const MOST_SHOWN: usize = 24;

/// What a player is on, as the song has it. That can be gone.
#[derive(Clone, Debug, PartialEq)]
pub enum On {
    Clip(Id),
    Setting(Id, String),
    Song,
}

pub fn on(records: &Records, player: Id) -> Option<On> {
    let on = records.value(player, "on")?.id()?;
    match on.kind() {
        Kind::Clip => Some(On::Clip(on)),
        Kind::Song => Some(On::Song),
        _ => {
            let setting = records.value(player, "setting")?.text()?.to_string();
            Some(On::Setting(on, setting))
        }
    }
}

pub fn clip_of(records: &Records, player: Id) -> Option<Id> {
    match on(records, player)? {
        On::Clip(clip) => Some(clip),
        _ => None,
    }
}

/// `Drums/Four`, `Bass/Filter.cutoff` or `the song`, or something to say in its place if that's gone. `records` say what it's on, and
/// `names` what that's called. Working out all names takes long in a large song, so whoever asks for many players does it once.
pub fn on_called(records: &Records, names: &Names, player: Id) -> String {
    let is_there = |id: Id| names.records.get(id).is_some();
    match on(records, player) {
        Some(On::Song) => "the song".into(),
        Some(On::Clip(clip)) if is_there(clip) => names.name(clip),
        Some(On::Setting(node, setting)) if is_there(node) => names.setting(node, &setting),
        Some(On::Setting(..)) => "its setting".into(),
        _ => "its clip".into(),
    }
}

/// The call in `cue` that starts it.
pub fn starts_it(records: &Records, player: Id) -> String {
    format!(
        "{{\"start\": {}}}",
        json!(plain(&shown_name(records, player)))
    )
}

/// What's said of the running players that a `file`, the `files` of stems or a `recording` leaves out. `again` is what makes
/// another. One that was kept can still run, so this has to be true then too.
pub fn left_out(names: &Names, all: &[LeftOut], file: &str, again: &str) -> Option<String> {
    let records = names.records;
    let called: Vec<String> = { all.iter() }
        .map(|one| shown_name(records, one.player))
        .collect();
    let (run, give) = match (all, &called[..]) {
        ([], _) => return None,
        ([one], [name]) => (
            format!(
                "{name} is running on {}",
                on_called(records, names, one.player)
            ),
            format!("{name} gives"),
        ),
        _ => (
            format!("{} are running", together(&called)),
            "they give".into(),
        ),
    };
    let (has, them) = match file {
        "files" => ("have", "them"),
        _ => ("has", "it"),
    };
    Some(format!(
        "{run}. The {file} {has} what's written, so what {give} is only in {them} where it was kept. To keep it, see \"keep\" \
         in find, then {again} again."
    ))
}

/// The other player that runs on the same clip or setting. On the song any number can run.
pub fn other_on_the_same(stage: &Stage, player: Id) -> Option<Id> {
    let its = on(stage.song().records(), player).filter(|on| *on != On::Song)?;
    let all = stage.players().into_iter();
    let mut running = all.filter(|(_, is)| matches!(is, PlayerIs::Running { .. }));
    let other =
        running.find(|(id, _)| *id != player && on(stage.sound(), *id).as_ref() == Some(&its));
    other.map(|(id, _)| id)
}

/// Whether this clip plays at a place in the song, if nothing else changes than these acts.
pub fn plays_at(stage: &Stage, clip: Id, at: Ticks, acts: &[Act]) -> bool {
    let records = stage.song().records();
    let track = records.get(clip).and_then(|clip| clip.owner());
    let plays = stage
        .tracks()
        .into_iter()
        .find(|line| Some(line.track) == track);
    let mut plays = plays.map_or(OnTrack::Timeline, |line| line.plays);
    // Only a clip in the grid has to be this very one.
    let is_launched =
        |plays: &OnTrack| matches!(plays, OnTrack::Clip { clip: one, .. } if *one == clip);
    let mut launched = is_launched(&plays);
    for act in acts {
        match act {
            Act::Launch { clip: one } if *one == clip => launched = true,
            Act::Launch { clip: one } if records.get(*one).and_then(|one| one.owner()) == track => {
                (launched, plays) = (
                    false,
                    OnTrack::Clip {
                        clip: *one,
                        since: at,
                        by: Who::new(""),
                    },
                );
            }
            Act::Silence { track: one } if Some(*one) == track => {
                (launched, plays) = (false, OnTrack::Nothing { by: Who::new("") });
            }
            Act::Back { track: one } if one.is_none() || *one == track => {
                (launched, plays) = (false, OnTrack::Timeline);
            }
            _ => {}
        }
    }
    let time = |field| records.value(clip, field).and_then(|value| value.time());
    let is_here = || {
        let (from, long) = time("at").zip(time("for"))?;
        Some(from <= at && at.0 < from.0 + long.0)
    };
    launched || plays == OnTrack::Timeline && is_here() == Some(true)
}

/// How it is with a player: `running, in loop 12, at bar 17`. `names` are those of the whole song.
pub fn how_it_is(
    stage: &Stage,
    names: &Names,
    player: Id,
    name_of: &dyn Fn(&Who) -> String,
) -> String {
    let bars = Bars::of_song(stage.sound());
    // What there is instead of a loop that isn't ready.
    let instead = match on(stage.sound(), player) {
        Some(On::Setting(..)) => "it stays where it was",
        _ => "what's written plays",
    };
    let start = Act::StartPlayer { player };
    let is = stage.player(player);
    if !matches!(is, PlayerIs::Running { .. })
        && let Some(waits) = stage
            .waiting()
            .into_iter()
            .find(|one| one.acts.contains(&start))
    {
        return match waits.lands.filter(|_| stage.is_playing()) {
            Some(at) => format!("starts at {}", bars.place(at.song)),
            None => "starts when the music plays".into(),
        };
    }
    match is {
        PlayerIs::NotStarted => format!(
            "not running. {} in cue starts it",
            starts_it(stage.song().records(), player)
        ),
        PlayerIs::Starting { .. } if !stage.is_playing() => "starts when the music plays".into(),
        PlayerIs::Starting { .. } => "starts as soon as its first loop is ready".into(),
        PlayerIs::Running {
            too_short: true, ..
        } => format!(
            "running, but the loop of {} is shorter than a sixteenth of a beat, so what's written plays",
            on_called(stage.sound(), names, player)
        ),
        PlayerIs::Running { in_loop: None, .. } if clip_of(stage.sound(), player).is_none() => {
            "running, and its next loop is still to come".into()
        }
        PlayerIs::Running { in_loop: None, .. } => format!(
            "running, but {} isn't playing now",
            on_called(stage.sound(), names, player)
        ),
        PlayerIs::Running {
            in_loop: Some(one), ..
        } => match one.plays {
            LoopPlays::Given(_) => {
                format!(
                    "running, in loop {}, at bar {}",
                    one.n,
                    bars.bar(one.began.song)
                )
            }
            LoopPlays::WrittenYet => {
                format!("running, but loop {} isn't ready yet, so {instead}", one.n)
            }
            LoopPlays::WrittenBehind => format!(
                "running, but loop {} had to wait for other players, so {instead} until it's ready",
                one.n
            ),
            LoopPlays::Written => format!(
                "running, but loop {} wasn't ready in time, so {instead}",
                one.n
            ),
        },
        PlayerIs::Ended { how, at } => {
            ended(stage.song().records(), &how, bars.bar(at.song), name_of)
        }
    }
}

/// The same in a word or two, for a list.
pub fn in_short(stage: &Stage, player: Id) -> &'static str {
    let start = Act::StartPlayer { player };
    match stage.player(player) {
        PlayerIs::Running { .. } => "running",
        _ if stage.waiting().iter().any(|one| one.acts.contains(&start)) => "waits to start",
        PlayerIs::Starting { .. } => "about to start",
        PlayerIs::NotStarted => "not running",
        PlayerIs::Ended { how, .. } => match how {
            Ended::Failed { .. } => "failed",
            Ended::DidntStart { .. } => "didn't start",
            _ => "stopped",
        },
    }
}

/// Where a loop is, for writing down what's in it: a clip's from the clip's start, and any other by the song's bars.
pub struct LoopAt {
    bars: Bars,
    from: Ticks,
}

impl LoopAt {
    /// `begins` is where it does in the song.
    pub fn new(records: &Records, player: Id, begins: Ticks) -> LoopAt {
        match clip_of(records, player) {
            Some(clip) => LoopAt {
                bars: Bars::of_clip(records, clip),
                from: Ticks(0),
            },
            None => LoopAt {
                bars: Bars::of_song(records),
                from: begins,
            },
        }
    }

    /// `1|1 C2 .25 v110`, for each note that it gave for a track, as `look` writes a clip's own.
    pub fn notes(
        &self,
        records: &Records,
        track: Option<Id>,
        notes: &[PlayersNote],
    ) -> Vec<String> {
        let rows = track.map_or_else(Rows::default, |track| Rows::of_track(records, track));
        let each = notes.iter().map(|note| Note {
            at: Ticks(self.from.0 + Ticks::from_quarters(note.at).0),
            pitch: note.pitch as i64,
            length: Ticks::from_quarters(note.length),
            velocity: note.velocity as i64,
        });
        let mut notes: Vec<Note> = each.collect();
        notes.sort_by_key(|note| (note.at, note.pitch));
        let each = notes.iter().map(|note| note.written(&self.bars, &rows));
        each.collect()
    }

    /// `400 Hz`, or its points as a curve's are written: `5|1 400 Hz line, 7|1 2 kHz`.
    pub fn value(
        &self,
        reading: &Reading,
        which: (Id, &str),
        points: &[(Ticks, Value, PointThen)],
    ) -> String {
        if let [(Ticks(0), is, _)] = points {
            return value_called(reading, which, is);
        }
        let each = points.iter().map(|(at, is, then)| {
            let line = match then {
                PointThen::Line => " line",
                _ => "",
            };
            let place = self.bars.place(Ticks(self.from.0 + at.0));
            format!("{place} {}{line}", value_called(reading, which, is))
        });
        some_of(each.collect())
    }
}

/// `C2, D2 and 5 more`, once there are too many for a line.
pub fn some_of(mut all: Vec<String>) -> String {
    let more = all.len().saturating_sub(MOST_SHOWN);
    all.truncate(MOST_SHOWN);
    match more {
        0 => all.join(", "),
        more => format!("{} and {more} more", all.join(", ")),
    }
}

/// `400 Hz`
pub fn value_called(reading: &Reading, (node, setting): (Id, &str), value: &Value) -> String {
    let of = info(reading.song, node).and_then(|info| info.setting(setting));
    reading.value(of, Some(value))
}

/// `Bass/Filter.cutoff can't be 99 kHz, so it's 20 kHz`
pub fn put_right(reading: &Reading, one: &PutRight) -> String {
    let is = value_called(reading, (one.node, &one.setting), &one.is);
    let name = reading.names.setting(one.node, &one.setting);
    format!("{name} can't be {}, so it's {is}", one.gave)
}

/// The track that a player on the song means by this name.
pub fn track_called(records: &Records, name: &str) -> Option<Id> {
    let tracks = records.of(Kind::Track).map(|(id, _)| id);
    let mut tracks = tracks.filter(|id| *id != Id::MAIN);
    tracks.find(|id| records.name(*id) == Some(name))
}

/// `stopped by Robin at bar 21`.
fn ended(records: &Records, how: &Ended, bar: i64, name_of: &dyn Fn(&Who) -> String) -> String {
    match how {
        Ended::By(who) | Ended::TookBack(who) => {
            format!("stopped by {} at bar {bar}", name_of(who))
        }
        Ended::TookOver(other) => {
            let its = match on(records, *other) {
                Some(On::Setting(..)) => "setting",
                _ => "clip",
            };
            let other = shown_name(records, *other);
            format!("stopped at bar {bar}: {other} took over on its {its}")
        }
        Ended::OutOfTime => format!(
            "stopped at bar {bar}: it ran out of time three loops in a row. The Mac may be busy"
        ),
        Ended::Late => format!("stopped at bar {bar}: it was late three loops in a row"),
        Ended::Failed { n, why } => {
            format!("failed at bar {bar}, in loop {n}: {}", reason(why))
        }
        Ended::DidntStart { why, .. } => format!("didn't start: {}", reason(why)),
    }
}

/// The runner's own words, to go in the middle of a line.
fn reason(why: &str) -> &str {
    why.trim_end_matches('.')
}

/// What an agent is told of a player that it started, or tried to.
pub fn told(stage: &Stage, what: &Told, name_of: &dyn Fn(&Who) -> String) -> Option<String> {
    // It can be gone from the song by now.
    let records = stage.song().records();
    match what {
        Told::PlayerIsGone { player } => {
            let name = shown_name(records, *player);
            Some(format!(
                "{name} didn't start: it isn't in the song any more."
            ))
        }
        Told::PlayerDidntStart {
            player,
            why,
            goes_on,
        } => {
            let name = shown_name(records, *player);
            let then = match goes_on {
                Some(other) => format!("{} goes on.", shown_name(records, *other)),
                None => {
                    let its = on_called(records, &Names::new(records), *player);
                    match on(records, *player) {
                        Some(On::Song | On::Setting(..)) => {
                            format!("Without it, {its} goes on as it was.")
                        }
                        _ => format!("{its} plays what's written."),
                    }
                }
            };
            Some(format!("{name} didn't start: {}. {then}", reason(why)))
        }
        Told::PlayerEnded { player, how } => {
            // Or it's only gone from the song as it will be.
            let name = shown_name(Names::and_heard(stage).records_with(*player), *player);
            // The bar is where it was then, if it hasn't been started again since.
            let bar = match stage.player(*player) {
                PlayerIs::Ended { at, .. } => at.song,
                _ => stage.now().song,
            };
            let bar = Bars::of_song(stage.sound()).bar(bar);
            let was = if matches!(how, Ended::By(_) | Ended::TookBack(_)) {
                "was "
            } else {
                ""
            };
            Some(format!(
                "Your player {name} {was}{}.",
                ended(records, how, bar, name_of)
            ))
        }
        _ => None,
    }
}
