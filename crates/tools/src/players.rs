//! Players in words: how it is with one, and what an agent is told when its own fails. `cue` starts and stops them, and `look` shows
//! them.
use crate::about::shown_name;
use crate::names::Names;
use crate::places::{Bars, Note, Rows, plain};
use serde_json::json;
use song::{Id, Records, Who};
use stage::{Act, Ended, LoopPlays, OnTrack, PlayerIs, Stage, Told};
use time::Ticks;

/// The clip it's on. Until #142 a player can't be on anything else.
pub fn clip_of(records: &Records, player: Id) -> Option<Id> {
    records.value(player, "on").and_then(|on| on.id())
}

/// `Drums/Four`, or something to say in its place if that's gone. `records` say which clip it's on, and `names` what that's called.
/// Working out all names takes long in a large song, so whoever asks for many players does it once.
pub fn clip_called(records: &Records, names: &Names, player: Id) -> String {
    let clip = clip_of(records, player).filter(|clip| names.records.get(*clip).is_some());
    clip.map_or("its clip".into(), |clip| names.name(clip))
}

/// The call in `cue` that starts it.
pub fn starts_it(records: &Records, player: Id) -> String {
    format!(
        "{{\"start\": {}}}",
        json!(plain(&shown_name(records, player)))
    )
}

/// The other player that runs on the same clip.
pub fn other_on_the_clip(stage: &Stage, player: Id) -> Option<Id> {
    let clip = clip_of(stage.song().records(), player)?;
    let all = stage.players().into_iter();
    let mut running = all.filter(|(_, is)| matches!(is, PlayerIs::Running { .. }));
    let other = running.find(|(id, _)| *id != player && clip_of(stage.sound(), *id) == Some(clip));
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
            clip_called(stage.sound(), names, player)
        ),
        PlayerIs::Running { in_loop: None, .. } => format!(
            "running, but {} isn't playing now",
            clip_called(stage.sound(), names, player)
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
            LoopPlays::WrittenYet => format!(
                "running, but loop {} isn't ready yet, so what's written plays",
                one.n
            ),
            LoopPlays::WrittenBehind => format!(
                "running, but loop {} had to wait for other players, so what's written plays until it's ready",
                one.n
            ),
            LoopPlays::Written => format!(
                "running, but loop {} wasn't ready in time, so what's written plays",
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
            Ended::DidntStart(_) => "didn't start",
            _ => "stopped",
        },
    }
}

/// `1|1 C2 .25 v110`, for each note that it gave for one loop, as `look` writes the clip's own.
pub fn notes_of(records: &Records, player: Id, gave: &stage::Gave) -> Vec<String> {
    let Some(clip) = clip_of(records, player) else {
        return vec![];
    };
    let track = records.get(clip).and_then(|clip| clip.owner());
    let rows = track.map_or_else(Rows::default, |track| Rows::of_track(records, track));
    let bars = Bars::of_clip(records, clip);
    let mut notes: Vec<Note> = { gave.notes.iter().flatten() }
        .map(|note| Note {
            at: Ticks::from_quarters(note.at),
            pitch: note.pitch as i64,
            length: Ticks::from_quarters(note.length),
            velocity: note.velocity as i64,
        })
        .collect();
    notes.sort_by_key(|note| (note.at, note.pitch));
    notes
        .iter()
        .map(|note| note.written(&bars, &rows))
        .collect()
}

/// `stopped by Robin at bar 21`.
fn ended(records: &Records, how: &Ended, bar: i64, name_of: &dyn Fn(&Who) -> String) -> String {
    match how {
        Ended::By(who) => format!("stopped by {} at bar {bar}", name_of(who)),
        Ended::TookOver(other) => {
            let other = shown_name(records, *other);
            format!("stopped at bar {bar}: {other} took over on its clip")
        }
        Ended::OutOfTime => format!(
            "stopped at bar {bar}: it ran out of time three loops in a row. The Mac may be busy"
        ),
        Ended::Late => format!("stopped at bar {bar}: it was late three loops in a row"),
        Ended::Failed { n, why } => {
            format!("failed at bar {bar}, in loop {n}: {}", reason(why))
        }
        Ended::DidntStart(why) => format!("didn't start: {}", reason(why)),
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
                    let clip = clip_called(records, &Names::new(records), *player);
                    format!("{clip} plays what's written.")
                }
            };
            Some(format!("{name} didn't start: {}. {then}", reason(why)))
        }
        Told::PlayerEnded { player, how } => {
            let name = shown_name(records, *player);
            // The bar is where it was then, if it hasn't been started again since.
            let bar = match stage.player(*player) {
                PlayerIs::Ended { at, .. } => at.song,
                _ => stage.now().song,
            };
            let bar = Bars::of_song(stage.sound()).bar(bar);
            let was = if matches!(how, Ended::By(_)) {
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
