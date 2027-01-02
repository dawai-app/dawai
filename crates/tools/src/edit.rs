//! `edit`: changes the song. All its steps happen, or none do.
//!
//! They're put together in the song's own draft, where each step finds the song as the steps before it leave it. What
//! comes out is one ordinary change.
//!
//! - `step` reads what an agent wrote and does it to the draft.
//! - `copy` is `copy` and `clear`, and what was in the way of a clip.
//! - `bars` puts whole bars into the song or takes them out.
//! - `add`, `connect`, `send` and `remove` are the steps on tracks, nodes and what joins them. `ends` is what they connect,
//!   and `connect_tempo` is a macro on the tempo.
//! - `node` is `copy` and `move` for a node.
//! - `rack` is what's done with a rack, and `saved` brings in one that's saved for every song.
//! - `values` is one value of anything that has one, read and written. `lists` is a whole list, `entries` one entry of it
//!   by its id, and `slices` is where a sample is cut, with `hits` for finding where.
//! - `files` brings sound files in as new samples, and `from_file` is what a file's name says.
//! - `record` turns some bars of the song into a new sample. `by_hand` is that for a person.
//! - `notes` is the notes of a clip as text, and what has to change for them to be like that.
//! - `shape` uses a note tool on the notes of a clip.
//! - `act` is what's read of a step, and what the reply says about it.
//! - `now` is what the reply says of the whole edit: the tracks as they are now, and what's worth knowing.
//! - `private` is an agent's private tries: `try`, `apply` and `drop`.
//! - `unseen` refuses what would undo someone's work without the agent knowing.
use crate::about::{self, few, plain_spaces};
use crate::look::Room;
use crate::look::landings;
use crate::look::values::Reading;
use crate::look::written;
use crate::names::{Known, Numbered, Of, Shared, Thing};
use crate::performed::{covered, moved};
use crate::slow::{self, Turn, Waits};
use crate::{BroughtIn, Call, Refusal, SavedRacks, heard, tempo};
use act::Act;
pub(crate) use players::refused as code_refused;
pub(crate) use rack::{is_macro, members, rack_of};
use serde_json::Value as Json;
use song::saving::Sound as Ready;
use song::{Fact, Id, Kind, Outcome, Records, Song, SongDraft, Step, Who};
use stage::{Ask, Refused, When};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;
use time::BarBeat;

mod act;
mod add;
pub(crate) use add::{Role, role};
pub(crate) use connect::by_in_another_unit;
mod bars;
pub(crate) mod by_hand;
mod connect;
mod connect_tempo;
mod copy;
mod curve;
pub(crate) use curve::can_be_a_line;
mod double;
mod ends;
mod entries;
pub(crate) mod files;
mod from_file;
mod hits;
mod keep;
mod lists;
mod marks;
mod node;
mod notes;
mod now;
pub(crate) mod players;
pub(crate) mod private;
mod rack;
mod record;
mod remove;
mod saved;
mod send;
mod shape;
mod slices;
mod step;
mod swap;
#[cfg(test)]
mod tests;
mod unseen;
mod values;

/// Something slow that was worked out for one of the steps.
pub(crate) enum Found {
    Hits(hits::Found),
    Recorded(record::Recorded),
    Files(files::Files),
    Rack(saved::Brought),
    Fits(swap::Fitted),
    Tried(players::Tried),
}

/// What a step needs before it can be done.
pub(crate) enum Wanted {
    Hits(hits::Wanted),
    Recording(record::ToRecord),
    Files(files::ToRead),
    Rack(saved::ToBring),
    Fits(swap::ToMeasure),
}

impl Wanted {
    /// Whether an edit in a private try can wait for it. A recording would be of the song and not of the try, and a rack in the place
    /// of a sound is measured against the song.
    fn can_be_in_a_try(&self) -> bool {
        match self {
            Wanted::Hits(_) | Wanted::Files(_) => true,
            Wanted::Rack(wanted) => !wanted.is_instead(),
            Wanted::Recording(_) | Wanted::Fits(_) => false,
        }
    }

    /// Which of the edit's steps it's for.
    fn step(&self) -> usize {
        match self {
            Wanted::Hits(wanted) => wanted.step,
            Wanted::Recording(asked) => asked.step,
            Wanted::Files(wanted) => wanted.step,
            Wanted::Rack(wanted) => wanted.step,
            Wanted::Fits(wanted) => wanted.step,
        }
    }
}

impl Found {
    fn recorded(&self) -> Option<&record::Recorded> {
        match self {
            Found::Recorded(one) => Some(one),
            _ => None,
        }
    }

    fn tried(&self) -> Option<&players::Tried> {
        match self {
            Found::Tried(one) => Some(one),
            _ => None,
        }
    }

    /// The recordings that come in with it.
    fn new(&self) -> Vec<&BroughtIn> {
        match self {
            Found::Hits(_) | Found::Tried(_) | Found::Fits(_) => vec![],
            Found::Recorded(one) => vec![&one.new],
            Found::Files(files) => files.all().map(|one| &one.new).collect(),
            Found::Rack(one) => one.new().collect(),
        }
    }
}

/// More than this and a reply can't have a line for each.
pub(crate) const MOST_STEPS: usize = 50;
/// The most lines of notes and points in one edit, and the most values. Everybody's changes wait while one is worked out.
const MOST_NOTES: usize = 2_500;
const MOST_VALUES: usize = 500;
/// The most characters of what was wrong in a step, and of what to do about it. Both can quote what was sent.
const LONGEST_WRONG: usize = 500;
const LONGEST_FIX: usize = 3_000;
/// The most characters for the lines of a reply.
const LONGEST: usize = 7_800;

/// The whole edit at once, for whoever has the song to themselves, such as a test. It waits for what's slow.
pub fn edit(call: &mut Call) -> Result<String, Refusal> {
    let until = Instant::now() + slow::MOST;
    let mut found = vec![];
    loop {
        match in_turns(call, found)? {
            Turn::Done(says) => return Ok(says),
            Turn::Leaves(no, _) => return Err(no),
            Turn::Waits(waits) => found = waits.wait(until, || Ok(()))?,
        }
    }
}

/// Does it with what was found so far, or says what it has to wait for. Then the song is as it was, and so is what the agent
/// has seen.
pub(crate) fn in_turns(call: &mut Call, found: Vec<Found>) -> Result<Turn, Refusal> {
    let has_recorded = has_recorded(&found);
    let done = landings::around(call, |call| work(call, found));
    done.map_err(|no| nothing_changed(no, has_recorded))
}

/// For an edit that's refused with these found.
pub(crate) fn not_done(no: Refusal, found: &[Found]) -> Refusal {
    nothing_changed(no, has_recorded(found))
}

fn has_recorded(found: &[Found]) -> bool {
    found.iter().any(|one| one.recorded().is_some())
}

fn nothing_changed(no: Refusal, has_recorded: bool) -> Refusal {
    let mut fix = format!("{}. Nothing was changed", plain_spaces(&no.fix));
    if has_recorded {
        fix += ". The recording wasn't kept, because the edit wasn't made";
    }
    Refusal {
        wrong: plain_spaces(&no.wrong),
        fix,
    }
}

/// What came of putting it together.
enum Put {
    Whole(Whole),
    /// One of its steps first needs something slow.
    Wants(Wanted),
}

/// An edit that's put together, before it's done.
struct Whole {
    acts: Vec<Act>,
    steps: Vec<Step>,
    /// Which of the agent's steps each of those is part of.
    of: Vec<usize>,
    outcome: Outcome,
    /// The slices it names by a number that isn't of its own making.
    numbers: Vec<Numbered>,
    /// The samples it cuts, whose new slices the reply names.
    cut: HashSet<Id>,
    /// What putting bars in or taking them out only moves along. That someone else changed it is no reason to refuse.
    moves: Moves,
    /// What it was worked out from and doesn't write. That someone else changed it is a reason to refuse too.
    reads: Vec<unseen::Read>,
}

/// Fields that are only set because what has them moves.
pub(crate) type Moves = HashSet<(Id, String)>;

/// The song as an edit with these steps would leave it, for whoever wants to know before it's made.
pub(crate) struct Tried {
    /// How many steps there were.
    pub steps: usize,
    /// The plain steps that were done, with those of the try that's in it first.
    pub done: Vec<Step>,
    /// `None` if they change nothing.
    pub song: Option<Records>,
    /// The private try that's in it, by its name.
    pub in_try: Option<String>,
    /// A line for each edit of that try that isn't.
    pub left_out: Vec<String>,
}

/// Does everything `edit` does with its steps, but for making the change: the song is as it was afterwards. Refused in the same
/// words, except that what others changed in the meantime doesn't matter, because nothing of theirs is written over.
pub(crate) fn as_if(call: &mut Call) -> Result<Tried, Refusal> {
    if let Some(name) = call.fields.get("try").and_then(Json::as_str) {
        return private::reads::as_if(call, name);
    }
    let steps = steps_of(call)?;
    entries::gone(call, &steps)?;
    let by = call.name.to_string();
    let shelf = Shelf::of(call);
    let whole = in_song(call, |song| only_tried(song, &steps, &shelf, &by))?;
    let song = in_song(call, |song| song.as_if(whole.steps.clone()));
    let song = song.map_err(|no| why_not(call, &whole, steps.len(), &no));
    Ok(Tried {
        steps: steps.len(),
        done: whole.steps,
        song: song?,
        in_try: None,
        left_out: vec![],
    })
}

/// These steps, for `hear`, which has no time for what takes work of its own.
fn only_tried(song: &mut Song, steps: &[Json], shelf: &Shelf, by: &str) -> Result<Whole, Refusal> {
    match put_together(song, steps, &[], shelf, (by, true))? {
        Put::Whole(whole) => Ok(whole),
        Put::Wants(wanted) => {
            let wrong = "hear can't try that yet, because it takes work of its own first";
            let no = Refusal::new(wrong, "Leave it out, or make it with edit");
            Err(in_step(wanted.step(), steps.len(), no))
        }
    }
}

fn steps_of(call: &Call) -> Result<Vec<Json>, Refusal> {
    let steps = call.fields.get("steps").and_then(Json::as_array).cloned();
    let steps = steps.ok_or_else(|| {
        let fix = "Pass a list of them, or `apply` or `drop` with the name of a try";
        Refusal::new("`edit` needs `steps`", fix)
    })?;
    if steps.is_empty() {
        let fix = "Pass at least one, such as {\"set\": {\"bass.level\": \"-6 dB\"}}";
        return Err(Refusal::new("`steps` is empty", fix));
    }
    if steps.len() > MOST_STEPS {
        let wrong = format!("That's {} steps in one edit", steps.len());
        return Err(Refusal::new(wrong, format!("Send {MOST_STEPS} at most")));
    }
    not_too_much(&steps)?;
    saved::not_too_many(&steps)?;
    Ok(steps)
}

/// Why the song refused all of it together, in the names of the song as it would have been, with the step that's behind it.
fn why_not(call: &mut Call, whole: &Whole, all: usize, no: &song::Refusal) -> Refusal {
    in_song(call, |song| why_in(song, whole, all, no))
}

/// The same for an edit of this song.
fn why_in(song: &mut Song, whole: &Whole, all: usize, no: &song::Refusal) -> Refusal {
    let mut each = whole.steps.iter().zip(&whole.of);
    let step = each.find(|(step, _)| Some(about(step)) == no.id);
    let mut draft = song.draft();
    for step in &whole.steps {
        if draft.step(step.clone()).is_err() {
            break;
        }
    }
    let said = act::why(&Reading::of(draft.records()), no);
    match step {
        Some((_, n)) => in_step(*n, all, said),
        None => in_short(said),
    }
}

fn work(call: &mut Call, found: Vec<Found>) -> Result<Turn, Refusal> {
    if private::is_asked(call) {
        return private::edit(call, found);
    }
    unseen::has_looked(call)?;
    let steps = steps_of(call)?;
    entries::gone(call, &steps)?;
    let mut ask = heard::ask(call, call.fields.get("say").and_then(Json::as_str))?;
    let by = call.name.to_string();
    let keep = keep::read(call, &steps)?;
    let put = match &keep {
        Some(keep) => {
            ask = ask.at(When::Now);
            in_song(call, |song| put_a_keep(song, keep))?
        }
        None => {
            let shelf = Shelf::of(call);
            in_song(call, |song| {
                put_together(song, &steps, &found, &shelf, (&by, false))
            })?
        }
    };
    let whole = match put {
        Put::Whole(whole) => whole,
        Put::Wants(wanted) => {
            return begins(call, found, wanted, &steps, &ask).map(Turn::Waits);
        }
    };
    unseen::check(
        call,
        &whole.steps,
        &whole.numbers,
        &whole.moves,
        &whole.reads,
    )?;
    if let Some(player) = players::to_try(call, &whole, &found, steps.len())? {
        let waits = players::try_it(call, found, player, steps.len());
        return Ok(Turn::Waits(waits?));
    }
    let before = with_reading(call, |reading| now::Before::new(reading, &whole.steps));
    if let Some(late) = gone_by(call, &ask).and_then(|bar| too_late(&found, bar)) {
        return Err(late);
    }
    let new: Vec<_> = found.iter().flat_map(Found::new).collect();
    let shared = Shared::of(call.dawai.stage().song().records());
    let mut ask = ask.cutting(&whole.outcome.cut);
    if !whole.outcome.moved_bars.is_empty() {
        // The stage moves the loop by these, and others are told that bar numbers have changed.
        ask.moved_bars.clone_from(&whole.outcome.moved_bars);
        ask.deed.clone_from(&whole.outcome.deed);
    }
    let ask = match &keep {
        Some(asked) => ask.holding(asked.keep.stay()),
        None => ask,
    };
    let asked = match &new[..] {
        [] => call.dawai.edit(whole.steps.clone(), ask),
        new => call.dawai.edit_with(whole.steps.clone(), ask, new),
    };
    let asked = asked.map_err(|no| match no {
        Refused::Stage { wrong, fix } => Refusal { wrong, fix },
        Refused::Song(no) => why_not(call, &whole, steps.len(), &no),
        no @ Refused::PersonsLoop { .. } => only_a_loop(&no),
    })?;
    unseen::has_cut(call, &whole.cut);
    if let Some(asked) = &asked {
        written::has_written(call, asked.number);
    }
    let first = match &asked {
        Some(asked) => heard::first_line(call.dawai, asked),
        None => "It was all like that already, so nothing was changed.".into(),
    };
    // Not one that a later step of the edit took away again.
    let records = call.dawai.stage().song().records();
    let mut launched: Vec<Id> = whole.acts.iter().filter_map(Act::to_launch).collect();
    launched.retain(|clip| records.get(*clip).is_some());
    let lines = with_reading(call, |reading| {
        let mut told = act::Told::default();
        // So no line says of one of these that it isn't heard until it's launched.
        told.unheard.extend(&launched);
        let mut lines: Vec<String> = whole
            .acts
            .iter()
            .flat_map(|act| act.lines(reading, &whole.outcome, &mut told))
            .collect();
        lines.extend(shared.new_in(reading.song));
        lines.extend(players::lines(reading, &whole, &found));
        let is_waiting = asked.as_ref().is_some_and(|asked| asked.waiting.is_some());
        if keep.is_some() && is_waiting {
            lines.insert(0, keep::NOT_YET.into());
        }
        lines.extend(told.more());
        lines.extend(after_the_end(reading, &whole, &launched));
        lines.extend(now::lines(reading, &before, &whole.steps, &whole.outcome));
        let stage = call.dawai.stage();
        if let Some(asked) = &asked {
            lines.extend(covered(stage, asked.number));
            let name_of = |who: &Who| call.name_of(who);
            lines.extend(moved(stage, asked.number, call.by, &name_of));
            lines.extend(tempo::unheard(stage, asked.number, call.by, &name_of));
        }
        lines
    });
    // Performing, not editing: it has a number of its own, and `undo` leaves it be.
    let launch = asked
        .as_ref()
        .filter(|_| !launched.is_empty())
        .map(|asked| crate::cue::launch_added(call, &launched, asked.number));
    let says = match launch {
        Some(launch) => {
            let room = LONGEST.saturating_sub(launch.chars().count() + 1);
            format!("{}\n{launch}", short_of(first, &lines, room, MORE))
        }
        None => short(first, &lines),
    };
    Ok(Turn::Done(plain_spaces(&says)))
}

/// Has done what one of the steps needs first.
fn begins(
    call: &mut Call,
    found: Vec<Found>,
    wanted: Wanted,
    steps: &[Json],
    ask: &Ask,
) -> Result<Waits, Refusal> {
    let all = steps.len();
    match wanted {
        Wanted::Hits(wanted) => hits::look_for(call, found, wanted, all, ask),
        Wanted::Recording(asked) => record::record(call, found, asked, all, ask),
        Wanted::Files(wanted) => files::bring_in(call, found, wanted, steps, ask),
        Wanted::Rack(wanted) => saved::bring_in(call, found, wanted, all, ask),
        Wanted::Fits(wanted) => Ok(swap::measures(call, found, wanted)),
    }
}

/// For clips that this put after an end that's set for the song. Not those that went along with bars, nor one that's launched.
fn after_the_end(reading: &Reading, whole: &Whole, launched: &[Id]) -> Option<String> {
    let put = whole.steps.iter().filter_map(|step| match step {
        Step::Make { id, .. } => Some(*id),
        Step::Set { id, field, .. } if field == "at" => {
            Some(*id).filter(|id| !whole.moves.contains(&(*id, "at".into())))
        }
        _ => None,
    });
    let put = put.filter(|id| id.kind() == Kind::Clip && !launched.contains(id));
    let put: BTreeSet<Id> = put
        .filter(|id| reading.song.is_after_the_end(*id))
        .collect();
    let names: Vec<String> = put.into_iter().map(|id| reading.names.name(id)).collect();
    match &names[..] {
        [] => None,
        [one] => Some(format!(
            "{one}: It's after the song's end, so it isn't heard"
        )),
        all => Some(format!(
            "{} are after the song's end, so they aren't heard",
            few(all)
        )),
    }
}

/// Only a cue about looping gets this, so an edit or an undo never does.
pub(crate) fn only_a_loop(no: &Refused) -> Refusal {
    Refusal::new(&no.to_string(), "Try again once it has landed")
}

/// The bar this asks for, if the song has gone past it.
fn gone_by(call: &Call, ask: &Ask) -> Option<i64> {
    let Some(When::AtBar(bar)) = ask.when else {
        return None;
    };
    let stage = call.dawai.stage();
    let start = stage
        .time_map()
        .ticks_at_bar_beat(BarBeat { bar, beat: 1.0 });
    let has_gone = start.is_ok_and(|start| stage.now().song > start);
    (stage.is_playing() && has_gone).then_some(bar)
}

/// For a bar that went by while something was being worked out.
fn too_late(found: &[Found], bar: i64) -> Option<Refusal> {
    let what = match found.last()? {
        Found::Hits(one) => format!("the hits of {} were being found", one.name),
        Found::Recorded(one) => format!("{} was being recorded", one.name),
        Found::Files(files) => files.meanwhile(),
        Found::Rack(one) => format!("{} was being copied", crate::saved::called(&one.name)),
        Found::Fits(_) => "the old sound and the new one were being measured".into(),
        Found::Tried(one) => format!("the code of {} was being tried", one.name),
    };
    let wrong = format!("Bar {bar} went by while {what}");
    let fix = "Ask for a later bar, or leave `when` out";
    Some(Refusal::new(wrong, fix))
}

fn in_step(n: usize, all: usize, no: Refusal) -> Refusal {
    let no = in_short(no);
    match all {
        1 => no,
        _ => Refusal {
            wrong: format!("Step {}: {}", n + 1, no.wrong),
            ..no
        },
    }
}

/// A keep is an edit of its own.
fn put_a_keep(song: &mut Song, asked: &keep::Asked) -> Result<Put, Refusal> {
    let before = Reading::of(song.records());
    let acts = keep::says(&before, asked).into_iter().map(Act::Said);
    let acts = acts.collect();
    let mut draft = song.draft();
    let put = asked.keep.put(&mut draft, false);
    put.map_err(|no| from_song(&no))?;
    let (steps, outcome) = draft.done();
    Ok(Put::Whole(Whole {
        acts,
        of: vec![0; steps.len()],
        steps,
        outcome,
        numbers: vec![],
        cut: HashSet::new(),
        moves: Moves::new(),
        reads: vec![],
    }))
}

/// Every step after the other, up to one that needs something first. The song is as it was afterwards.
fn put_together(
    song: &mut Song,
    steps: &[Json],
    found: &[Found],
    shelf: &Shelf,
    (by, is_tried): (&str, bool),
) -> Result<Put, Refusal> {
    let mut making = Making {
        is_tried,
        ..Making::new(song, found, shelf)
    };
    let (mut acts, mut of, mut numbers) = (vec![], vec![], vec![]);
    let all = steps.len();
    let (mut moves, mut changes) = (Moves::new(), Moves::new());
    // Each new track, what it's called and which step made it.
    let mut tracks: Vec<(Id, String, usize)> = vec![];
    for (n, step) in steps.iter().enumerate() {
        making.step = n;
        let wants = step::wants(&making, step);
        if let Some(wanted) = wants.map_err(|no| in_step(n, all, no))? {
            return Ok(Put::Wants(wanted));
        }
        // From the step after a cut on, a number means one of the new slices.
        let cut = making.cut.clone();
        making.asks = step::asks(&making, step);
        let done = step::step(&mut making, step, by);
        acts.extend(done.map_err(|no| in_step(n, all, no))?);
        let asks = making.asks.take();
        if let Some(wanted) = asks.and_then(|asks| asks.measures(n)) {
            return Ok(Put::Wants(Wanted::Fits(wanted)));
        }
        let used = making.known.take_numbers().into_iter();
        numbers.extend(used.filter(|one| !cut.contains(&one.sample)));
        let draft = &making.draft;
        // A copy of a track sounds as the first does, so it isn't one that was made to be heard.
        let is_copy = step.get("copy").is_some();
        for made in &draft.steps()[of.len()..] {
            if let Step::Make { id, .. } = made
                && id.kind() == Kind::Track
                && !is_copy
            {
                let name = draft.records().name(*id).unwrap_or_default();
                tracks.push((*id, name.into(), n));
            }
        }
        let bars_cut = making.bars_cut.take();
        for one in &making.draft.steps()[of.len()..] {
            if let Step::Set { id, field, .. } = one {
                let of_bars = bars_cut.as_ref().is_some_and(|cut| !cut.contains(id));
                let into = if of_bars { &mut moves } else { &mut changes };
                into.insert((*id, field.to_string()));
            }
        }
        of.resize(making.draft.steps().len(), n);
    }
    moves.retain(|one| !changes.contains(one));
    // Whoever makes a track wants to hear it, so each has to sound once the whole edit is done. One with only effects may
    // wait for what's sent to it later.
    let refused_fix: Vec<String> = {
        let reading = making.reading();
        let records = reading.song;
        let no_clip = |id| about::inside(records, id, Kind::Clip).next().is_none();
        tracks.retain(|(id, ..)| !(reading.waits_for_sound(*id) && no_clip(*id)));
        let fix = |(id, name, _): &(Id, String, usize)| {
            let to = crate::places::plain(name);
            let source = format!(
                "add a source, such as {{\"add\": \"node\", \"is\": \"notes\", \"to\": \"{to}\", \"inside\": \
                 [{{\"is\": \"saw\"}}]}}"
            );
            let is_bare = no_clip(*id)
                && about::inside(records, *id, Kind::Node).all(|node| {
                    records
                        .get(node)
                        .is_some_and(|node| node.get("own").is_some())
                });
            let others = records.of(Kind::Track);
            let mut others = others.map(|(other, _)| other);
            if !is_bare || !others.any(|other| other != *id && other != Id::MAIN) {
                return format!("In the same edit, {source}, or connect another track to it");
            }
            // One with a sound is named, if there is one.
            let such_as = now::a_track_to_send(&reading, *id).map_or(String::new(), |other| {
                format!(
                    ", such as {{\"connect\": \"{other}\", \"to\": \"{to}\", \"by\": \"-12 dB\"}}"
                )
            });
            format!("In the same edit, connect another track to it{such_as}, or {source}")
        };
        tracks.iter().map(fix).collect()
    };
    let (mut steps, mut outcome, cut, reads) = making.done();
    connect::keep_a_triggers_cable(song.records(), &mut steps, &mut of, &mut outcome);
    let mut silent = tracks.iter().zip(refused_fix);
    let silent = silent.find(|((id, ..), _)| outcome.silent.contains(id));
    if let Some(((_, name, n), fix)) = silent {
        let no = Refusal::new(format!("Nothing would come out of {name}"), fix);
        return Err(in_step(*n, all, no));
    }
    Ok(Put::Whole(Whole {
        acts,
        steps,
        of,
        outcome,
        numbers,
        cut,
        moves,
        reads,
    }))
}

/// How a reply to an undo goes on, if it changed any nodes or cables: as one to an edit would.
/// What `edit` says to `{"set": {"song.aim": text}}`, if it can't take it.
pub(crate) fn aim_refused(records: &Records, text: &str) -> Option<Refusal> {
    let reading = Reading::of(records);
    let thing = Thing {
        id: Id::SONG,
        part: Some(Of::Field("aim")),
    };
    values::read(&reading, thing, &Json::String(text.into())).err()
}

pub(crate) fn after_undoing(call: &Call, facts: &[Fact]) -> Option<Vec<String>> {
    with_reading(call, |reading| now::after_undoing(reading, facts))
}

/// Work on the song itself, for as long as it leaves it as it was.
fn in_song<T>(call: &mut Call, work: impl FnOnce(&mut Song) -> T) -> T {
    let (mut work, mut done) = (Some(work), None);
    call.dawai.draft(&mut |song| {
        if let Some(work) = work.take() {
            done = Some(work(song));
        }
    });
    done.expect("a draft is made at once")
}

/// What an edit can put in the song that isn't in it.
#[derive(Default)]
pub(crate) struct Shelf {
    /// The sounds that come with dawai.
    ready: Arc<[Ready]>,
    racks: SavedRacks,
}

impl Shelf {
    fn of(call: &Call) -> Shelf {
        Shelf {
            ready: call.dawai.stage().ready_sounds().clone(),
            racks: call.dawai.saved_racks(),
        }
    }
}

/// A song that's being put together, and what's known of its names. Those take longest in a long song, and most steps change
/// none of them.
pub(crate) struct Making<'a> {
    draft: SongDraft<'a>,
    known: Known,
    /// Which of the agent's steps is being done.
    step: usize,
    /// What was worked out for them.
    found: &'a [Found],
    shelf: &'a Shelf,
    /// Nothing will be done: `hear` only wants to know what the song would be.
    is_tried: bool,
    /// This step is done to find out how loud the sound it brings has to be.
    asks: Option<swap::Asks>,
    /// The samples that the steps so far have cut.
    cut: HashSet<Id>,
    /// The entries of lists that the steps so far have set one value of.
    entries_set: HashSet<Id>,
    /// Those that they took out by setting their list whole, and what that's called.
    replaced: HashMap<Id, String>,
    /// Set by a step that put bars in or took them out: the clips it cut.
    bars_cut: Option<HashSet<Id>>,
    /// How many notes the note tools have been given so far.
    shaped: usize,
    /// See [`Whole::reads`].
    reads: Vec<unseen::Read>,
}

impl<'a> Making<'a> {
    fn new(song: &'a mut Song, found: &'a [Found], shelf: &'a Shelf) -> Making<'a> {
        Making {
            draft: song.draft(),
            known: Known::default(),
            step: 0,
            is_tried: false,
            asks: None,
            found,
            shelf,
            cut: HashSet::new(),
            entries_set: HashSet::new(),
            replaced: HashMap::new(),
            bars_cut: None,
            shaped: 0,
            reads: vec![],
        }
    }

    fn records(&self) -> &Records {
        self.draft.records()
    }

    /// The song is as it was after this. What each step came to, all of it together, and what [`Whole`] calls `cut` and `reads`.
    fn done(self) -> (Vec<Step>, Outcome, HashSet<Id>, Vec<unseen::Read>) {
        let (steps, outcome) = self.draft.done();
        (steps, outcome, self.cut, self.reads)
    }

    /// The song as the steps so far leave it.
    fn reading(&self) -> Reading<'_> {
        let reading = Reading::knowing(self.records(), &self.known);
        #[cfg(test)]
        assert!(reading.names.are_right(), "{:?}", self.draft.steps());
        reading
    }
}

/// Whether a step leaves every name as it is, and where each bar is. Only for what's sure to: anything else has them worked out
/// again, so what's missing here is slow and not wrong.
fn keeps_names_and_bars(step: &Step) -> bool {
    match step {
        Step::Set { id, field, .. } if id.kind() == Kind::Node => field.starts_with("set."),
        step => [Kind::Note, Kind::Curve, Kind::Point].contains(&about(step).kind()),
    }
}

/// One action of the song's own, or several plain steps. The names of the song it leaves are there for saying why it's
/// refused, unless the steps before that left one that can't be counted.
fn from_draft<T>(
    making: &mut Making,
    act: impl FnOnce(&mut SongDraft) -> Result<T, song::Refusal>,
) -> Result<T, Refusal> {
    let before = making.draft.steps().len();
    let done = act(&mut making.draft);
    let new = &making.draft.steps()[before..];
    if done.is_err() || !new.iter().all(keeps_names_and_bars) {
        making.known = making.known.renewed();
        can_be_counted(making.records())?;
    }
    done.map_err(|no| act::why(&making.reading(), &no))
}

/// Counted before anything is read, so that even a very large edit is refused at once.
fn not_too_much(steps: &[Json]) -> Result<(), Refusal> {
    // In a new clip `notes` are its notes, and otherwise it's the name of the clip.
    let texts = steps.iter().filter_map(Json::as_object).flat_map(|step| {
        let notes = step.get("notes").filter(|_| step.contains_key("add"));
        let others = ["are", "also", "without"].map(|name| step.get(name));
        others.into_iter().flatten().chain(notes)
    });
    let notes: usize = texts
        .filter_map(Json::as_str)
        .map(|text| text.lines().count())
        .sum();
    if notes > MOST_NOTES {
        let mut all = steps.iter().filter_map(Json::as_object);
        let and_points = match all.any(|step| step.contains_key("curve")) {
            true => " and points",
            false => "",
        };
        let wrong = format!("That's {notes} lines of notes{and_points} in one edit");
        let fix = format!("Send {MOST_NOTES} at most, and the rest in another edit");
        return Err(Refusal::new(wrong, fix));
    }
    let fields = steps.iter().filter_map(Json::as_object).flatten();
    let values: usize = fields.map(|(_, value)| values_in(value)).sum();
    if values > MOST_VALUES {
        let wrong = format!("That's {values} values in one edit");
        let fix = format!("Send {MOST_VALUES} at most, and the rest in another edit");
        return Err(Refusal::new(wrong, fix));
    }
    Ok(())
}

/// Everything in a `set`, a list or an `inside`, however deep.
fn values_in(value: &Json) -> usize {
    match value {
        Json::Object(all) => all.values().map(|one| 1 + values_in(one)).sum(),
        Json::Array(all) => all.iter().map(|one| 1 + values_in(one)).sum(),
        _ => 0,
    }
}

/// The next step counts bars in the song as this one leaves it. The song's own rules only look once all steps are done.
fn can_be_counted(draft: &Records) -> Result<(), Refusal> {
    stage::try_time_map(draft).map(|_| ()).map_err(|_| {
        let wrong = "After this the song can't be counted in bars";
        let fix = "Keep a tempo and a signature at 1|1, and never two of either in one place";
        Refusal::new(wrong, fix)
    })
}

fn in_short(no: Refusal) -> Refusal {
    Refusal {
        wrong: without_middle(&no.wrong, LONGEST_WRONG),
        fix: without_middle(&no.fix, LONGEST_FIX),
    }
}

/// The start of a text and its end, because what's wrong can come after a long quote.
fn without_middle(text: &str, most: usize) -> String {
    let length = text.chars().count();
    if length <= most {
        return text.into();
    }
    let half = most / 2;
    let start = text.chars().take(half);
    let end = text.chars().skip(length - half);
    start.chain(['…']).chain(end).collect()
}

/// Everything about the song as it is, for a moment.
fn with_reading<T>(call: &Call, work: impl FnOnce(&Reading) -> T) -> T {
    let playback = call.dawai.playback();
    let room = Room {
        cant_save: None,
        busy: None,
        tries: None,
        versions: None,
        stage: call.dawai.stage(),
        is_playing: playback.is_playing,
        volume: None,
        at: playback.at,
        heard_up_to: call.dawai.heard_up_to(),
        unheard: &[],
        while_playing: heard::WHILE_PLAYING,
        // A reply to an edit is only about the edit.
        failed: &[],
        not_loaded: &[],
        chosen: None,
        here: call.here,
        name_of: &|who| call.name_of(who),
    };
    work(&Reading::new(&room))
}

/// What a plain step is about.
fn about(step: &Step) -> Id {
    match step {
        Step::Make { id, .. } | Step::Set { id, .. } | Step::Remove(id) => *id,
    }
}

/// The song's own reason, where there's nothing better to say.
fn from_song(no: &song::Refusal) -> Refusal {
    Refusal::new(&no.wrong, &no.fix)
}

/// After how many lines there was no room for.
const MORE: &str = "more, which `look` shows";

/// As many lines as fit.
pub(crate) fn short(text: String, lines: &[String]) -> String {
    short_of(text, lines, LONGEST, MORE)
}

fn short_of(mut text: String, lines: &[String], most: usize, more: &str) -> String {
    let mut length = text.chars().count();
    for (n, line) in lines.iter().enumerate() {
        length += line.chars().count() + 1;
        if length > most {
            let left = lines.len() - n;
            text.push_str(&format!("\nand {left} {more}"));
            break;
        }
        text.push('\n');
        text.push_str(line);
    }
    text
}
