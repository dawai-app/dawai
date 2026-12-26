//! `add: "player"`, and new code for one. Whatever code an edit brings is run for two loops before any of the edit is done, away from
//! the song, so that code that fails never gets in.
use super::step::{Fields, maybe, only};
use super::{Found, Making, Whole, from_draft, in_song, in_step};
use crate::about::{counted, info, shown_name};
use crate::cue::{setting_called, settings_in};
use crate::look::values::Reading;
use crate::names::Names;
use crate::places::{Bars, plain};
use crate::players::{LoopAt, On, clip_of, on, on_called, put_right, some_of, starts_it};
use crate::project::another;
use crate::slow::{self, Waits};
use crate::{Call, Refusal};
use serde_json::json;
use song::{Id, Kind, Records, Step};
use stage::{Gave, PlayerIs, PlayersNote, Stopped, To, ToRun, changed_in_words, sets_tried};
use std::cell::LazyCell;
use std::collections::BTreeSet;
use std::sync::Arc;
use time::Ticks;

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

    /// Which of the players with new code it was.
    fn whose(&self, players: &[(Id, usize)], song: &Records) -> Option<(Id, usize)> {
        let mut all = players.iter().enumerate();
        let one = all.find(|(nth, one)| self.is_of(*nth, **one, song));
        one.map(|(_, one)| *one)
    }
}

struct OneLoop {
    n: u64,
    bar: i64,
    /// In its clip.
    written: Vec<PlayersNote>,
    /// On every track, by name.
    tracks: Arc<Vec<(String, Vec<PlayersNote>)>>,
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
    let to = needed(
        "to",
        "A new player needs \"to\": a clip, a setting or \"song\"",
    )?;
    let code = needed("code", "A new player needs \"code\"")?;
    let its = {
        let reading = making.reading();
        reading.names.can_call(None, None, name)?;
        goes_on(&reading, to)?
    };
    let player = from_draft(making, |draft| {
        let id = draft.new_id(Kind::Player);
        let (on, setting) = match its {
            On::Clip(clip) => (clip, None),
            On::Song => (Id::SONG, None),
            On::Setting(node, setting) => (node, Some(setting)),
        };
        let mut of_it: Vec<(&str, song::Value)> = vec![
            ("name", name.trim().into()),
            ("on", on.into()),
            ("code", code.into()),
            // No two have the same id, so no two get the same chances.
            ("seed", (id.number() as i64).into()),
            ("by", by.into()),
        ];
        of_it.extend(setting.map(|setting| ("setting", setting.into())));
        draft.step(Step::make(id, of_it))?;
        Ok(id)
    })?;
    let reading = making.reading();
    Ok(format!(
        "Added {}, a player on {}. It isn't running yet: {{\"do\": [{}]}} in `cue` starts it",
        reading.names.with_id(player),
        on_called(reading.song, &reading.names, player),
        starts_it(reading.song, player)
    ))
}

/// What a new player goes on by this name.
fn goes_on(reading: &Reading, to: &str) -> Result<On, Refusal> {
    let names = &reading.names;
    let thing = names.find(to)?;
    let (id, is_whole) = (thing.id, thing.part.is_none());
    match id.kind() {
        Kind::Song if is_whole => return Ok(On::Song),
        Kind::Clip if is_whole => return Ok(On::Clip(id)),
        Kind::Node => {
            if let Some((node, setting)) = setting_called(to, names)? {
                let of = info(reading.song, node).and_then(|info| info.setting(&setting));
                if of.is_some_and(|of| of.can_be_automated()) {
                    return Ok(On::Setting(node, setting));
                }
            }
        }
        _ => {}
    }
    if !is_whole {
        return Err(Refusal::new(
            format!("{} can't be moved while it plays", json!(to)),
            r#"Use a clip, "song", or a setting such as "bass/filter.cutoff""#,
        ));
    }
    let clip = reading.song.naming_of(id, Kind::Clip).next();
    let clip = clip.map_or("drums/Four".into(), |clip| plain(&names.name(clip)));
    Err(Refusal::new(
        format!(
            "A player goes on a clip, a setting or the song, and {} is a {}",
            names.name(id),
            id.kind()
        ),
        format!("Name a clip, such as {}, or use \"song\"", json!(clip)),
    ))
}

/// The players whose code is new by this edit, each with the agent's step that brings it.
pub(super) fn with_new_code(whole: &Whole) -> Vec<(Id, usize)> {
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

/// The first code of this edit that nobody has tried yet, if there is any. It's refused if code that was tried sets something that it
/// can't. What's wrong with the edit as a whole is said when it's done.
pub(super) fn to_try(
    call: &mut Call,
    whole: &Whole,
    found: &[Found],
    all: usize,
) -> Result<Option<ToTry>, Refusal> {
    let players = with_new_code(whole);
    if players.is_empty() {
        return Ok(None);
    }
    let steps = whole.steps.clone();
    let Ok(Some(song)) = in_song(call, |song| song.as_if(steps)) else {
        return Ok(None);
    };
    let names = LazyCell::new(|| Names::new(&song));
    for tried in found.iter().filter_map(Found::tried) {
        let Some((player, _)) = tried.whose(&players, &song) else {
            continue;
        };
        for one in &tried.loops {
            sets_tried(&song, player, &one.gave, &|_, all| settings_in(&names, all))
                .map_err(|why| in_step(tried.step, all, refused(&tried.name, one.n, &why)))?;
        }
    }
    let is_tried = |(nth, player): &(usize, (Id, usize))| {
        let mut tried = found.iter().filter_map(Found::tried);
        tried.any(|one| one.is_of(*nth, *player, &song))
    };
    // One that's taken out again by a later step is nowhere.
    let mut left =
        { players.into_iter().enumerate() }.filter(|(_, (id, _))| song.get(*id).is_some());
    let Some((nth, (player, step))) = left.find(|one| !is_tried(one)) else {
        return Ok(None);
    };
    Ok(Some(ToTry {
        nth,
        step,
        name: shown_name(&song, player),
        loops: call.dawai.stage().loops_to_try(&song, player),
    }))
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
    let asked = loops.iter().map(|one| {
        let (to, tracks) = (one.to.clone(), one.tracks.clone());
        (one.n, one.bar, to, tracks)
    });
    let asked: Vec<_> = asked.collect();
    let code = loops.first().map_or(String::new(), |one| one.code.clone());
    slow::try_players(call, found, busy, loops, move |went| {
        let each = asked
            .into_iter()
            .zip(went)
            .map(|((n, bar, to, tracks), went)| {
                let gave = went.map_err(|why| match why {
                    // It's about no step.
                    Stopped::LetGo => another(),
                    why => in_step(step, all, refused(&name, n, &why)),
                })?;
                let written = match to {
                    To::Clip(notes) => notes,
                    _ => vec![],
                };
                Ok(OneLoop {
                    n,
                    bar,
                    written,
                    tracks,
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

/// What went wrong with its code in this loop.
pub(crate) fn refused(name: &str, n: u64, why: &Stopped) -> Refusal {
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
                "gave {} notes and points in loop {n}, and 5,000 is the most",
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
        let Some((player, _)) = tried.whose(&players, reading.song) else {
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
            lines.push(one_loop(reading, player, one, before));
            before = Some(one);
        }
        if on(reading.song, player) == Some(On::Song) {
            lines.extend(left_out(&tried.loops));
        }
    }
    lines
}

/// `Loop 1, at bar 5: 3 notes, for 4 written: 1|1 C2 .25 v110, 1|2 C2 .25 v110, 1|4 C2 .25 v110`
fn one_loop(reading: &Reading, player: Id, one: &OneLoop, before: Option<&OneLoop>) -> String {
    let (song, gave) = (reading.song, &one.gave);
    let begins = Bars::of_song(song).start_of(one.bar).unwrap_or(Ticks(0));
    let at = LoopAt::new(song, player, begins);
    // It was looked at before the edit was done, so there's nothing wrong with it.
    let sets = sets_tried(song, player, gave, &|_, all| {
        settings_in(&reading.names, all)
    })
    .unwrap_or_default();
    let mut values = sets.sets.iter().map(|(node, setting, points)| {
        let name = reading.names.setting(*node, setting);
        (name, at.value(reading, (*node, setting), points))
    });
    // The loop before, if it gave the same.
    let same = |is_same: bool| before.filter(|_| is_same).map(|before| before.n);
    let was = before.map(|before| &before.gave);
    let gives = match on(song, player) {
        Some(On::Setting(..)) => match same(was.is_some_and(|was| was.value == gave.value)) {
            Some(n) => format!("the same as loop {n}"),
            None => values.next().map_or(String::new(), |(_, value)| value),
        },
        Some(On::Song) if gave.tracks.is_empty() => "notes for no track".into(),
        Some(On::Song) => match same(was.is_some_and(|was| was.tracks == gave.tracks)) {
            Some(n) => format!("the same notes as loop {n}"),
            None => on_tracks(gave),
        },
        _ => on_its_clip(reading, player, (one, before), &at),
    };
    let mut says = format!("Loop {}, at bar {}: {gives}", one.n, one.bar);
    for (change, notes) in &gave.changed {
        says += &format!(". {}", changed_in_words(*change, *notes));
    }
    if !gave.set.is_empty() {
        match same(was.is_some_and(|was| was.set == gave.set)) {
            Some(n) => says += &format!(". The same settings as loop {n}"),
            None => says.extend(values.map(|(name, value)| format!(". {name}: {value}"))),
        }
    }
    // What's the same as in the loop before has been said there.
    let is_told = was.is_some_and(|was| (&was.set, &was.value) == (&gave.set, &gave.value));
    let all = sets.put_right.iter().filter(|_| !is_told);
    says.extend(all.map(|one| format!(". {}", put_right(reading, one))));
    says
}

/// `3 notes, for 4 written: 1|1 C2 .25 v110, 1|2 C2 .25 v110, 1|4 C2 .25 v110`
fn on_its_clip(
    reading: &Reading,
    player: Id,
    (one, before): (&OneLoop, Option<&OneLoop>),
    at: &LoopAt,
) -> String {
    let Some(notes) = &one.gave.notes else {
        return "only settings, so what's written plays".into();
    };
    let in_order = |notes: &[PlayersNote]| {
        let mut all = notes.to_vec();
        all.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.pitch.total_cmp(&b.pitch)));
        all
    };
    let count = counted(notes.len(), "note");
    let they = if notes.len() == 1 { "it's" } else { "they're" };
    match before {
        _ if notes.is_empty() => {
            let clip = on_called(reading.song, &reading.names, player);
            format!("no notes, so {clip} is silent in it")
        }
        Some(before) if before.gave.notes == one.gave.notes => {
            format!("the same notes as loop {}", before.n)
        }
        _ if in_order(notes) == in_order(&one.written) => format!("{count}, as {they} written"),
        _ => {
            let clip = clip_of(reading.song, player).and_then(|clip| reading.song.get(clip));
            let track = clip.and_then(|clip| clip.owner());
            let shown = some_of(at.notes(reading.song, track, notes));
            format!("{count}, for {} written: {shown}", one.written.len())
        }
    }
}

/// `Bass 8 notes, Drums silent`
fn on_tracks(gave: &Gave) -> String {
    let each = gave.tracks.iter().map(|(name, notes)| match notes.len() {
        0 => format!("{name} silent"),
        n => format!("{name} {}", counted(n, "note")),
    });
    some_of(each.collect())
}

/// What a player on the song did nothing with: the tracks that have notes and got none, and those whose name isn't clear.
fn left_out(loops: &[OneLoop]) -> Vec<String> {
    let given = loops.iter().flat_map(|one| &one.gave.tracks);
    let given: BTreeSet<&str> = given.map(|(name, _)| name.as_str()).collect();
    let tracks = || loops.iter().flat_map(|one| one.tracks.iter());
    let with_notes = tracks().filter(|(_, notes)| !notes.is_empty());
    let with_notes: BTreeSet<&str> = with_notes.map(|(name, _)| name.as_str()).collect();
    let names = loops.first().into_iter().flat_map(|one| one.tracks.iter());
    // Capitals don't matter in a name.
    let mut called: Vec<(String, Vec<&str>)> = vec![];
    for (name, _) in names {
        let plain = name.to_lowercase();
        match called.iter_mut().find(|(one, _)| *one == plain) {
            Some((_, all)) => all.push(name),
            None => called.push((plain, vec![name])),
        }
    }
    let mut lines = vec![];
    let alone = called.iter().filter(|(_, all)| all.len() == 1);
    let none = alone.map(|(_, all)| all[0]);
    let none = none.filter(|name| with_notes.contains(name) && !given.contains(name));
    let none: Vec<String> = none.map(str::to_string).collect();
    if !none.is_empty() {
        let they = if none.len() == 1 {
            "it plays"
        } else {
            "they play"
        };
        lines.push(format!(
            "Given nothing in either loop, so {they} as without this player: {}",
            some_of(none)
        ));
    }
    for (_, all) in called.iter().filter(|(_, all)| all.len() > 1) {
        let many = match all.len() {
            2 => "two".into(),
            n => n.to_string(),
        };
        lines.push(format!(
            "Left out: {many} tracks are called {}. Rename one to use them",
            all[0]
        ));
    }
    lines
}
