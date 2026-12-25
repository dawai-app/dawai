//! `add: "player"`, and new code for one. Whatever code an edit brings is run for two loops before any of the edit is done, away from
//! the song, so that code that fails never gets in.
use super::step::{Fields, maybe, only};
use super::{Found, Making, Whole, from_draft, in_song, in_step};
use crate::about::shown_name;
use crate::look::values::Reading;
use crate::places::plain;
use crate::players::{clip_called, notes_of, starts_it};
use crate::project::another;
use crate::slow::{self, Waits};
use crate::{Call, Refusal};
use serde_json::json;
use song::{Id, Kind, Records, Step};
use stage::{Gave, PlayerIs, PlayersNote, Stopped, To, ToRun, changed_in_words};

/// The most notes of a loop that a reply shows.
const MOST_SHOWN: usize = 24;
const SUCH: &str = r#"Use {"add": "player", "name": "gaps", "to": "drums/Four", "code": "function loop({notes}) { return notes }"}"#;

/// Code that has to be run before the edit can be done.
pub(crate) struct ToTry {
    nth: usize,
    step: usize,
    name: String,
    loops: Vec<ToRun>,
}

/// How it went.
pub(crate) struct Tried {
    pub name: String,
    /// Which it is of the players that get new code. A new one's id is another each time the edit is put together.
    nth: usize,
    step: usize,
    code: String,
    loops: Vec<OneLoop>,
}

impl Tried {
    /// Whether it was this player with this code. Two can get the same code in one step, and it can fail on only one's clip.
    fn is_of(&self, nth: usize, (player, step): (Id, usize), song: &Records) -> bool {
        self.nth == nth && self.step == step && self.code == code_of(song, player)
    }
}

struct OneLoop {
    n: u64,
    bar: i64,
    written: Vec<PlayersNote>,
    gave: Gave,
}

/// Puts a player in the song that's being put together. It isn't started. `by` is what the agent is called.
pub fn add(making: &mut Making, fields: &Fields, by: &str) -> Result<String, Refusal> {
    only(fields, "add", &["add", "name", "to", "code"])?;
    let needed = |field: &str, wrong: &str| {
        let has = maybe(fields, field)?;
        has.ok_or_else(|| Refusal::new(wrong, SUCH))
    };
    let name = needed("name", "A new player needs a name")?;
    let to = needed("to", "A new player needs \"to\": the clip it plays")?;
    let code = needed("code", "A new player needs \"code\"")?;
    let clip = {
        let reading = making.reading();
        reading.names.can_call(None, None, name)?;
        let thing = reading.names.find(to)?;
        if thing.part.is_some() || thing.id.kind() != Kind::Clip {
            return Err(not_on(&reading, thing.id, thing.part.is_some()));
        }
        thing.id
    };
    let player = from_draft(making, |draft| {
        let id = draft.new_id(Kind::Player);
        let of_it: [(&str, song::Value); 5] = [
            ("name", name.trim().into()),
            ("on", clip.into()),
            ("code", code.into()),
            // No two have the same id, so no two get the same chances.
            ("seed", (id.number() as i64).into()),
            ("by", by.into()),
        ];
        draft.step(Step::make(id, of_it))?;
        Ok(id)
    })?;
    let reading = making.reading();
    Ok(format!(
        "Added {}, a player on {}. It isn't running yet: {{\"do\": [{}]}} in `cue` starts it",
        reading.names.with_id(player),
        reading.names.name(clip),
        starts_it(reading.song, player)
    ))
}

fn not_on(reading: &Reading, id: Id, is_a_part: bool) -> Refusal {
    let name = reading.names.name(id);
    let kind = match is_a_part {
        true => "setting".into(),
        false => id.kind().to_string(),
    };
    let clip = reading.song.naming_of(id, Kind::Clip).next();
    let clip = clip.map_or("drums/Four".into(), |clip| plain(&reading.names.name(clip)));
    Refusal::new(
        format!("So far a player goes on a clip, and {name} is a {kind}"),
        format!("Name one of its clips, such as {}", json!(clip)),
    )
}

/// The players whose code is new by this edit, each with the agent's step that brings it.
fn with_new_code(whole: &Whole) -> Vec<(Id, usize)> {
    let mut all: Vec<(Id, usize)> = vec![];
    for (step, of) in whole.steps.iter().zip(&whole.of) {
        let id = match step {
            Step::Make { id, .. } if id.kind() == Kind::Player => *id,
            Step::Set { id, field, .. } if id.kind() == Kind::Player && *field == "code" => *id,
            _ => continue,
        };
        // The last one counts.
        all.retain(|(one, _)| *one != id);
        all.push((id, *of));
    }
    all
}

fn code_of(records: &Records, player: Id) -> String {
    let code = records.value(player, "code");
    code.as_ref()
        .and_then(|code| code.text())
        .unwrap_or_default()
        .into()
}

/// The first code of this edit that nobody has tried yet, if there is any. What's wrong with the edit as a whole is said when it's
/// done.
pub(super) fn to_try(call: &mut Call, whole: &Whole, found: &[Found]) -> Option<ToTry> {
    let players = with_new_code(whole);
    if players.is_empty() {
        return None;
    }
    let steps = whole.steps.clone();
    let song = in_song(call, |song| song.as_if(steps)).ok()??;
    let is_tried = |(nth, player): &(usize, (Id, usize))| {
        let mut tried = found.iter().filter_map(Found::tried);
        tried.any(|one| one.is_of(*nth, *player, &song))
    };
    // One that's taken out again by a later step is nowhere.
    let mut left =
        { players.into_iter().enumerate() }.filter(|(_, (id, _))| song.get(*id).is_some());
    let (nth, (player, step)) = left.find(|one| !is_tried(one))?;
    Some(ToTry {
        nth,
        step,
        name: shown_name(&song, player),
        loops: call.dawai.stage().loops_to_try(&song, player),
    })
}

/// `all` is how many steps the edit has.
pub(crate) fn try_it(
    call: &mut Call,
    found: Vec<Found>,
    ToTry {
        nth,
        step,
        name,
        loops,
    }: ToTry,
    all: usize,
) -> Result<Waits, Refusal> {
    let busy = Refusal::new(
        format!("dawai was too busy to try the code of {name}"),
        "Send the edit again",
    );
    let asked = loops.iter().map(|one| (one.n, one.bar, one.to.clone()));
    let asked: Vec<(u64, i64, To)> = asked.collect();
    let code = loops.first().map_or(String::new(), |one| one.code.clone());
    slow::try_players(call, found, busy, loops, move |went| {
        let each = asked.into_iter().zip(went).map(|((n, bar, to), went)| {
            let gave = went.map_err(|why| match why {
                // It's about no step.
                Stopped::LetGo => another(),
                why => in_step(step, all, refused(&name, n, &why)),
            })?;
            if !gave.set.is_empty() || gave.notes.is_none() {
                return Err(in_step(step, all, no_set(&name, n)));
            }
            let written = match to {
                To::Clip(notes) => notes,
                _ => vec![],
            };
            Ok(OneLoop {
                n,
                bar,
                written,
                gave,
            })
        });
        let loops = each.collect::<Result<_, _>>()?;
        Ok(Found::Tried(Tried {
            name,
            nth,
            step,
            code,
            loops,
        }))
    })
}

fn refused(name: &str, n: u64, why: &Stopped) -> Refusal {
    let (wrong, fix) = match why {
        Stopped::Failed { .. } => (
            format!(
                "fails in loop {n}: {}",
                why.to_string().trim_end_matches('.')
            ),
            "Correct it and send the edit again",
        ),
        Stopped::OutOfTime { .. } => (
            format!("used 50 ms in loop {n} without finishing"),
            "Look for something in it that never ends. If there's nothing, the Mac may be busy: send it once more",
        ),
        Stopped::TooManyNotes(notes) => (
            format!(
                "gave {} notes in loop {n}, and 5,000 is the most",
                with_commas(*notes)
            ),
            "Let it give fewer",
        ),
        // Only another song lets go of a try.
        Stopped::LetGo => return another(),
        Stopped::Late(why) => (
            format!("couldn't be tried: {}", why.trim_end_matches('.')),
            "Send the edit again",
        ),
    };
    Refusal::new(format!("The code of {name} {wrong}"), fix)
}

fn no_set(name: &str, n: u64) -> Refusal {
    Refusal::new(
        format!("The code of {name} gives a set in loop {n}, and a player can't move settings yet"),
        "Let it return only the list of notes",
    )
}

/// `6,200`
fn with_commas(n: usize) -> String {
    match n {
        0..1_000 => n.to_string(),
        _ => format!("{},{:03}", with_commas(n / 1_000), n % 1_000),
    }
}

/// `gaps.code is changed. It takes over at the next loop, and n goes on`
pub fn new_code(reading: &Reading, player: Id) -> String {
    let name = shown_name(reading.song, player);
    let is = reading.room.map(|room| room.stage.player(player));
    match is {
        Some(PlayerIs::Running { .. } | PlayerIs::Starting { .. }) => {
            format!("{name}.code is changed. It takes over at the next loop, and n goes on")
        }
        _ => format!(
            "{name}.code is changed. It isn't running: {{\"do\": [{}]}} in `cue` starts it",
            starts_it(reading.song, player)
        ),
    }
}

/// What the loops gave that were tried, in the song as it is after the edit.
pub(super) fn lines(reading: &Reading, whole: &Whole, found: &[Found]) -> Vec<String> {
    let players = with_new_code(whole);
    let mut lines = vec![];
    for tried in found.iter().filter_map(Found::tried) {
        let mut all = players.iter().enumerate();
        let player = all.find(|(nth, one)| tried.is_of(*nth, **one, reading.song));
        let Some((_, (player, _))) = player else {
            continue;
        };
        lines.push(match players.len() {
            1 => "Tried for two loops, and nobody heard them:".into(),
            _ => format!(
                "{} was tried for two loops, and nobody heard them:",
                tried.name
            ),
        });
        let mut before = None;
        for one in &tried.loops {
            lines.push(one_loop(reading, *player, one, before));
            before = Some(one);
        }
    }
    lines
}

/// `Loop 1, at bar 5: 3 notes, for 4 written: 1|1 C2 .25 v110, 1|2 C2 .25 v110, 1|4 C2 .25 v110`
fn one_loop(reading: &Reading, player: Id, one: &OneLoop, before: Option<&OneLoop>) -> String {
    let notes = one.gave.notes.as_deref().unwrap_or_default();
    let in_order = |notes: &[PlayersNote]| {
        let mut all = notes.to_vec();
        all.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.pitch.total_cmp(&b.pitch)));
        all
    };
    let (count, they) = match notes.len() {
        1 => ("1 note".to_string(), "it's"),
        n => (format!("{n} notes"), "they're"),
    };
    let gives = match before {
        _ if notes.is_empty() => {
            let clip = clip_called(reading.song, &reading.names, player);
            format!("no notes, so {clip} is silent in it")
        }
        Some(before) if before.gave.notes == one.gave.notes => {
            format!("the same notes as loop {}", before.n)
        }
        _ if in_order(notes) == in_order(&one.written) => format!("{count}, as {they} written"),
        _ => {
            let all = notes_of(reading.song, player, &one.gave);
            let more = all.len().saturating_sub(MOST_SHOWN);
            let shown = all[..all.len() - more].join(", ");
            let and_more = match more {
                0 => String::new(),
                more => format!(" and {more} more"),
            };
            let written = one.written.len();
            format!("{count}, for {written} written: {shown}{and_more}")
        }
    };
    let changed = one.gave.changed.iter();
    let changed = changed.map(|(change, notes)| changed_in_words(*change, *notes));
    let changed: String = changed.map(|words| format!(". {words}")).collect();
    format!("Loop {}, at bar {}: {gives}{changed}", one.n, one.bar)
}
