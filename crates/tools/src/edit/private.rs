//! Private tries: edits an agent puts on top of the song that nobody else sees or hears, until it puts them in as one change
//! or throws them away.
//!
//! An edit is kept as the plain steps it became, with the ids they were given, so it means the same later, whatever anyone
//! has renamed. The try is worked out again on the song as it is at every call: see [`Song::on_top`]. The stage never hears
//! of one before it's applied, so it can't change what plays.
//!
//! **A sound that comes in with an edit is kept in the try,** with the hold on its file: see [`BroughtIn`]. So it goes with the last
//! edit that has it, unless the song got it meanwhile, and `apply` hands it over.
//!
//! **Nothing that's said about a try counts as seen,** because it shows things as they are in the try. What others changed is
//! looked at when it's applied, as for any edit. `reads` is `hear` and `look` with one.
use super::unseen::Read;
use super::{
    Act, Found, Moves, Put, Shelf, Wanted, Whole, act, begins, from_song, in_song, now, players,
};
use super::{not_done, put_together, short, steps_of, unseen, why_in};
use crate::about::{counted, dawais_title, listed, plain_spaces, shortened};
use crate::again::{self, Leaves};
use crate::look::values::Reading;
use crate::look::written;
use crate::names::Numbered;
use crate::slow::Turn;
use crate::{BroughtIn, Call, Holds, Recording, Refusal, TriesFull, heard, undo};
use serde_json::{Value as Json, json};
use song::{
    Change, Fact, Fit, Id, Kind, LeftOut, MadeFor, MovedBars, OneEdit, Records, Replaced, Song,
    Step,
};
use stage::Refused;
use std::collections::HashSet;
use std::sync::Arc;

pub(crate) mod reads;
#[cfg(test)]
mod tests;

/// The most tries one agent has at a time.
const MOST_TRIES: usize = 8;
/// The most plain steps in one, such as notes. Everybody's changes wait while it's worked out.
const MOST_STEPS: usize = 5_000;
/// The most characters of a name.
const LONGEST_NAME: usize = 40;
/// The most characters of what an edit did, in a list of them.
const ONE_EDIT: usize = 100;
/// The most edits that don't fit a reply lists.
const MOST_LISTED: usize = 5;

/// One agent's private tries, the oldest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tries(Vec<Try>);

#[derive(Clone, Debug, PartialEq)]
struct Try {
    name: String,
    edits: Vec<Edit>,
}

#[derive(Clone, Debug, PartialEq)]
struct Edit {
    /// What the agent said it does, or else the first thing it did.
    does: String,
    steps: Vec<Step>,
    /// The recordings that came in for it.
    brought: Vec<BroughtIn>,
    /// They went when its song was closed, so it can't be made any more.
    sounds_went: bool,
    /// The connections round those it takes away or makes. Once somebody has changed one, it doesn't fit a try that does both.
    replaced: Replaced,
    /// The slices it named by a number.
    numbers: Vec<Numbered>,
    /// See [`song::Outcome::cut`].
    cut: Vec<(Id, Id)>,
    /// What it only moves along.
    moves: Moves,
    /// See [`Whole::reads`].
    reads: Vec<Read>,
    /// See [`song::Outcome::moved_bars`].
    moved_bars: Vec<MovedBars>,
    /// The newest change there was when this was added: its places are as they were counted then.
    as_of: u64,
}

impl Try {
    /// What its edits only move along, and none of them changes besides.
    fn moves(&self) -> Moves {
        let all = self.edits.iter().flat_map(|edit| edit.moves.clone());
        let mut moves: Moves = all.collect();
        for edit in &self.edits {
            for step in &edit.steps {
                if let Step::Set { id, field, .. } = step {
                    let one = (*id, field.to_string());
                    if !edit.moves.contains(&one) {
                        moves.remove(&one);
                    }
                }
            }
        }
        moves
    }

    fn edits(&self) -> Vec<OneEdit<'_>> {
        let edits = self.edits.iter().map(|edit| OneEdit {
            steps: &edit.steps,
            replaced: Some(&edit.replaced),
            made_for: Some(MadeFor {
                change: edit.as_of,
                moves_bars: !edit.moved_bars.is_empty(),
                cut: &edit.cut,
            }),
        });
        edits.collect()
    }

    fn how_many(&self) -> String {
        counted(self.edits.len(), "edit")
    }

    /// What to do about one that doesn't fit.
    fn ways_out(&self) -> String {
        format!(
            "undo {} takes back its last edit, and edit {} throws it away",
            json!({"try": self.name}),
            json!({"drop": self.name})
        )
    }
}

/// Upper and lower case are the same, as in every name.
fn is_called(one: &Try, name: &str) -> bool {
    one.name.to_lowercase() == name.trim().to_lowercase()
}

impl Tries {
    /// The recordings that these would bring into the song, each by its file and with what it's called. Those that have gone aren't
    /// in it: nobody has them any more, so nobody may be told that one is missing.
    pub fn recordings(&self) -> Vec<(String, String)> {
        let edits = self.0.iter().flat_map(|one| &one.edits);
        let edits = edits.filter(|edit| !edit.sounds_went);
        let brings = |step: &Step| {
            let Step::Make { id, fields } = step else {
                return None;
            };
            let text = |name: &str| {
                let (_, value) = fields.iter().find(|(field, _)| field == name)?;
                Some(value.text()?.to_string())
            };
            let file = text("file").filter(|_| id.kind() == Kind::Sample)?;
            let name = text("name").unwrap_or_else(|| file.clone());
            Some((file, name))
        };
        edits
            .flat_map(|edit| &edit.steps)
            .filter_map(brings)
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn brought(&self) -> impl Iterator<Item = &BroughtIn> {
        let edits = self.0.iter().flat_map(|one| &one.edits);
        edits.flat_map(|edit| &edit.brought)
    }

    /// The sound of one that came in for these, by its file.
    pub fn sound(&self, file: &str) -> Option<&Recording> {
        let one = self.brought().find(|one| one.file == file);
        one.map(|one| &one.recording)
    }

    /// The file of a sample that one of these makes. In the song there's none with its id until that's applied.
    pub fn file_of(&self, sample: Id) -> Option<&str> {
        let edits = self.0.iter().flat_map(|one| &one.edits);
        let mut steps = edits.flat_map(|edit| &edit.steps);
        steps.find_map(|step| match step {
            Step::Make { id, fields } if *id == sample => {
                let (_, file) = fields.iter().find(|(field, _)| field == "file")?;
                file.text()
            }
            _ => None,
        })
    }

    /// What keeps the recordings that came in for these. As long as somebody has it, none of them goes.
    pub fn holds(&self) -> Vec<Arc<dyn Holds>> {
        self.brought().map(|one| one.held.clone()).collect()
    }

    /// Their song is closed, and what only these had in its folder goes with it. So every edit that brought in a recording is left out
    /// from now on, with whatever hangs on it. Gives all that they had, for whoever lets go of it.
    pub fn lose_their_sounds(&mut self) -> Vec<BroughtIn> {
        let mut went = vec![];
        for edit in self.0.iter_mut().flat_map(|one| &mut one.edits) {
            if edit.brought.is_empty() {
                continue;
            }
            went.append(&mut edit.brought);
            edit.sounds_went = true;
            // What isn't made yet can't be set, so the song refuses all of this edit, and knows what hangs on it.
            let makes = edit.steps.iter().find_map(|step| match step {
                Step::Make { id, .. } if id.kind() == Kind::Sample => Some(*id),
                _ => None,
            });
            let too_soon = makes.map(|id| Step::Set {
                id,
                field: "name".into(),
                to: None,
            });
            edit.steps.splice(0..0, too_soon);
        }
        went
    }

    /// Whether one of them was made on the song as it was after that change. If that's the song's newest, an older copy of it has
    /// been put back since.
    pub fn is_after(&self, newest: u64) -> bool {
        let mut edits = self.0.iter().flat_map(|one| &one.edits);
        edits.any(|edit| edit.as_of > newest)
    }

    /// What these would make, by the ids they have for it.
    pub fn makes(&self) -> impl Iterator<Item = Id> {
        let edits = self.0.iter().flat_map(|one| &one.edits);
        edits
            .flat_map(|edit| &edit.steps)
            .filter_map(|step| match step {
                Step::Make { id, .. } => Some(*id),
                _ => None,
            })
    }

    pub fn names(&self) -> Vec<String> {
        self.0.iter().map(|one| one.name.clone()).collect()
    }

    /// Whether this try has an edit that was added before that change.
    pub(crate) fn is_older(&self, name: &str, number: u64) -> bool {
        let one = self.0.iter().find(|one| is_called(one, name));
        one.is_some_and(|one| one.edits.iter().any(|edit| edit.as_of < number))
    }

    fn find(&self, name: &str) -> Result<usize, Refusal> {
        let place = self.0.iter().position(|one| is_called(one, name));
        place.ok_or_else(|| {
            let name = shortened(name, LONGEST_NAME);
            let fix = match self.in_short() {
                Some(all) => format!("Yours: {all}"),
                None => "`edit` with `try` and `steps` makes one".into(),
            };
            Refusal::new(format!("You have no try called {}", json!(name)), fix)
        })
    }

    /// `"answer" (3 edits) and "fill" (1 edit)`. It works none of them out.
    pub(crate) fn in_short(&self) -> Option<String> {
        let all = self.0.iter();
        let all = all.map(|one| format!("{} ({})", json!(one.name), one.how_many()));
        let all: Vec<String> = all.collect();
        (!all.is_empty()).then(|| listed(&all))
    }
}

/// What an agent is told of tries that couldn't be given back to it, by their names.
pub(crate) fn lost(names: &[String]) -> Option<String> {
    let all: Vec<String> = names.iter().map(|name| json!(name).to_string()).collect();
    let (tries, are) = match all.len() {
        0 => return None,
        1 => ("try", "is"),
        _ => ("tries", "are"),
    };
    Some(format!(
        "Your private {tries} {} {are} gone: an older copy of this song has been put in its place since.",
        listed(&all)
    ))
}

/// Works on the agent's tries, which are back with the song afterwards.
fn with_tries<T>(call: &mut Call, work: impl FnOnce(&mut Call, &mut Tries) -> T) -> T {
    let mut tries = call.dawai.take_tries(call.by);
    let done = work(call, &mut tries);
    call.dawai.keep_tries(call.by, tries);
    done
}

fn text<'a>(call: &Call<'a>, field: &str) -> Option<&'a str> {
    call.fields.get(field).and_then(Json::as_str)
}

/// Whether an `edit` is about a try.
pub(super) fn is_asked(call: &Call) -> bool {
    let mut words = ["try", "apply", "drop"].into_iter();
    words.any(|word| text(call, word).is_some())
}

/// Does what an `edit` asks of a try, with what was found for its steps so far.
pub(super) fn edit(call: &mut Call, found: Vec<Found>) -> Result<Turn, Refusal> {
    let (tried, apply, drop) = (text(call, "try"), text(call, "apply"), text(call, "drop"));
    let has = |field| call.fields.contains_key(field);
    let (has_steps, has_when) = (has("steps"), has("when"));
    let done = |says: String| Turn::Done(plain_spaces(&says));
    match (tried, apply, drop) {
        (Some(_), None, None) if has_when => Err(Refusal::new(
            "Nothing in a try lands, so there's no `when`",
            "Leave it out here, and pass it with `apply`",
        )),
        (Some(name), None, None) => add(call, name, found),
        (None, Some(name), None) if !has_steps => {
            with_tries(call, |call, tries| apply_it(call, tries, name)).map(done)
        }
        (None, None, Some(name)) if !has_steps => {
            with_tries(call, |call, tries| drop_it(call, tries, name)).map(done)
        }
        _ => Err(Refusal::new(
            "`edit` takes `steps`, with or without `try`, or `apply`, or `drop`, and only one of these at a time",
            "Send a call for each",
        )),
    }
}

/// Why an edit can't go on top of a try.
struct Unfit {
    no: Refusal,
    /// If the others can be sent without the steps it's about.
    leaves: Option<Leaves>,
}

impl From<Refusal> for Unfit {
    fn from(no: Refusal) -> Unfit {
        Unfit { no, leaves: None }
    }
}

/// How far an edit got that goes on top of a try.
enum Went<T> {
    Done(T),
    /// One of its steps first needs something slow.
    Wants(Wanted),
}

fn add(call: &mut Call, name: &str, found: Vec<Found>) -> Result<Turn, Refusal> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > LONGEST_NAME || name.contains(char::is_control) {
        let fix = format!("Give it a short name on one line, {LONGEST_NAME} characters at most");
        return Err(Refusal::new("A try can't have that name", fix));
    }
    let steps = steps_of(call)?;
    let ask = heard::ask(call, text(call, "say"))?;
    let brought = brought(call, &found)?;
    let said = ask.by.title.clone();
    match with_tries(call, |call, tries| {
        add_to(call, tries, name, &steps, (&found, brought), said)
    }) {
        Ok(Went::Done(says)) => Ok(Turn::Done(plain_spaces(&says))),
        Ok(Went::Wants(wanted)) => begins(call, found, wanted, &steps, &ask).map(Turn::Waits),
        Err(Unfit { no, leaves: None }) => Err(no),
        Err(Unfit {
            no,
            leaves: Some(leaves),
        }) => Ok(Turn::Leaves(not_done(no, &[]), leaves)),
    }
}

fn newest_change(call: &Call) -> u64 {
    let newest = call.dawai.stage().song().since(0).next_back();
    newest.map_or(0, |change| change.number)
}

/// What came of an edit that goes on top of a try.
struct Added {
    whole: Whole,
    before: now::Before,
}

fn add_to(
    call: &mut Call,
    tries: &mut Tries,
    name: &str,
    steps: &[Json],
    (found, brought): (&[Found], Vec<BroughtIn>),
    said: Option<String>,
) -> Result<Went<String>, Unfit> {
    let place = tries.0.iter().position(|one| is_called(one, name));
    if place.is_none() && tries.0.len() >= MOST_TRIES {
        let wrong = format!("You have {MOST_TRIES} tries already, and that's the most");
        let yours = tries.in_short().unwrap_or_default();
        let fix = format!("Apply or drop one first. Yours: {yours}");
        return Err(Refusal::new(wrong, fix).into());
    }
    let new = || Try {
        name: name.into(),
        edits: vec![],
    };
    let mut one = place.map_or_else(new, |n| tries.0[n].clone());
    let by = call.name.to_string();
    let shelf = Shelf::of(call);
    let (fit, put) = in_song(call, |song| {
        song.on_top(&one.edits(), |song| {
            put_on_top(song, steps, found, &shelf, &by)
        })
    });
    let Some(put) = put else {
        return Err(not_together(call, &one, &fit).into());
    };
    let Added { whole, before } = match put? {
        Went::Done(added) => added,
        Went::Wants(wanted) => return Ok(Went::Wants(wanted)),
    };
    let there: usize = one.edits.iter().map(|edit| edit.steps.len()).sum();
    let all = there + whole.steps.len();
    if all > MOST_STEPS {
        let wrong = format!("With this the try would make {all} single changes, such as notes");
        let fix = format!("{MOST_STEPS} is the most. Apply it first, and go on in another");
        return Err(Refusal::new(wrong, fix).into());
    }

    // What the reply says is from the song as it's applied, and not as this edit alone would leave it.
    let (lines, _) = as_one(call, &one, &fit, &whole, steps.len(), |song| {
        let reading = Reading::of(song);
        let mut told = act::Told::default();
        let acts = whole.acts.iter();
        let mut lines: Vec<String> = acts
            .flat_map(|act| act.lines(&reading, &whole.outcome, &mut told))
            .collect();
        lines.extend(told.more());
        let now = now::lines(&reading, &before, &whole.steps, &whole.outcome);
        lines.extend(now);
        lines
    })?;
    let is_nothing = in_song(call, |song| {
        let alone = |song: &mut Song| song.on_top(&[whole.steps[..].into()], |_| ()).0.is_nothing;
        song.on_top(&one.edits(), alone).1.unwrap_or(false)
    });
    let mut missing = left_out(call, &one, &fit.left_out);
    let first = if is_nothing {
        "It was all like that already, so nothing was added.".to_string()
    } else {
        let does = said.or_else(|| lines.first().cloned()).unwrap_or_default();
        let replaced = in_song(call, |song| song.replaced_by(&one.edits(), &whole.steps));
        one.edits.push(Edit {
            does: shortened(&does, ONE_EDIT),
            steps: whole.steps,
            brought,
            sounds_went: false,
            replaced,
            numbers: whole.numbers,
            cut: whole.outcome.cut,
            moves: whole.moves,
            reads: whole.reads,
            moved_bars: whole.outcome.moved_bars,
            as_of: newest_change(call),
        });
        // This one can make a connection where an earlier one took away what somebody has changed since.
        let fit = in_song(call, |song| song.on_top(&one.edits(), |_| ()).0);
        missing = left_out(call, &one, &fit.left_out);
        let says = format!(
            "Your try {} has {} now. Nobody else sees or hears it, and the song is as it was. `hear` and `look` take `try` too. edit {} puts it in.",
            json!(one.name),
            one.how_many(),
            json!({"apply": one.name}),
        );
        match place {
            Some(n) => tries.0[n] = one,
            None => tries.0.push(one),
        }
        says
    };
    Ok(Went::Done(short(first, &[missing, lines].concat())))
}

/// The recordings that came in with these, if there's room for them in the tries. One that's in memory already isn't kept there twice.
fn brought(call: &Call, found: &[Found]) -> Result<Vec<BroughtIn>, Refusal> {
    let mut all: Vec<BroughtIn> = found.iter().flat_map(Found::new).cloned().collect();
    if all.is_empty() {
        return Ok(all);
    }
    let room = call.dawai.has_room_for_tries(&all);
    room.map_err(|TriesFull { needs, room, limit }| {
        const MB: u64 = 1_000_000;
        let wrong = format!(
            "The sounds of this edit need {} MB, and there's room for {} MB more in private tries. All tries together can have {} MB",
            needs.div_ceil(MB),
            room / MB,
            limit / MB
        );
        Refusal::new(wrong, "Drop or apply a try of yours that has sounds in it, or send this without `try`")
    })?;
    for one in &mut all {
        if let Ok(there) = call.dawai.recording(&one.file) {
            one.recording = there;
        }
    }
    Ok(all)
}

/// What's still in the try and this edit, all of it as one change, because that's how it's applied. Refused in the words of the
/// edit's own steps.
fn as_one<T>(
    call: &mut Call,
    one: &Try,
    fit: &Fit,
    whole: &Whole,
    steps: usize,
    work: impl FnOnce(&Records) -> T,
) -> Result<(T, Fit), Refusal> {
    let all = [&fit.steps[..], &whole.steps].concat();
    let (mut both, done) = in_song(call, |song| {
        song.on_top(&[all[..].into()], |song| work(song.records()))
    });
    let left_out = std::mem::take(&mut both.left_out).into_iter();
    let refused = left_out
        .map(|out| out.why)
        .chain(both.not_together.take())
        .next();
    match (refused, done) {
        (None, Some(done)) => Ok((done, both)),
        (why, _) => {
            let why = why.expect("something was refused");
            let no = in_song(call, |song| {
                let said = |song: &mut Song| why_in(song, whole, steps, &why);
                song.on_top(&one.edits(), said).1
            });
            Err(no.unwrap_or_else(|| from_song(&why)))
        }
    }
}

/// Whether the step itself shows that it can't be in a try: `render` or `keep`.
fn is_outside(step: &Json) -> bool {
    let has = |field| step.get(field).is_some_and(|value| !value.is_null());
    let is_sample = step.get("add").is_some_and(|what| what == "sample");
    has("keep") || (is_sample && has("render"))
}

/// The refusal of an edit of `all` steps, for those at these places, which can't be in a try. `one` is what's wrong if
/// there's only one of them, and `first` says how it goes in.
fn outside(places: Vec<usize>, all: usize, one: &str, first: &str, after_apply: bool) -> Unfit {
    let is_one = places.len() == 1;
    let wrong = match (all, is_one) {
        (1, _) => one.to_string(),
        (_, true) => format!("Step {}: {one}", places[0] + 1),
        _ => {
            let ranges = again::ranges(&places).join(", ");
            format!(
                "Steps {ranges} can't be in a try yet, because they take work of their own first"
            )
        }
    };
    let has_others = places.len() < all;
    let fix = match has_others {
        true => format!("{first}, then send the others in the try"),
        false => format!("{first}, and use it in the try"),
    };
    let leaves = has_others.then_some(Leaves {
        steps: places,
        after_apply,
    });
    Unfit {
        no: Refusal::new(wrong, fix),
        leaves,
    }
}

/// The agent's steps put together on a try. What can't be in one is refused.
fn put_on_top(
    song: &mut Song,
    steps: &[Json],
    found: &[Found],
    shelf: &Shelf,
    by: &str,
) -> Result<Went<Added>, Unfit> {
    let all = steps.len();
    // All that can be told from the steps themselves are named at once.
    let places = steps.iter().enumerate();
    let places: Vec<usize> = places
        .filter_map(|(n, step)| is_outside(step).then_some(n))
        .collect();
    let keeps = places.iter().filter(|n| steps[**n].get("keep").is_some());
    let keeps = keeps.count();
    if !places.is_empty() {
        let (one, first) = if keeps > 0 && keeps == places.len() {
            (
                "What was heard can't be kept in a try",
                "Send `keep` in an edit of its own, without `try`",
            )
        } else {
            let first = match (places.len(), keeps) {
                (1, _) => "Make it with a plain `edit` first, without `try`",
                (_, 0) => "Make them with a plain `edit` first, without `try`",
                _ => {
                    "Make them first, without `try`, each `keep` in an edit of its own and the rest in a plain `edit`"
                }
            };
            let one = "That can't be in a try yet, because it takes work of its own first";
            (one, first)
        };
        return Err(outside(places, all, one, first, false));
    }
    let whole = match put_together(song, steps, found, shelf, (by, true))? {
        Put::Whole(whole) => whole,
        Put::Wants(wanted) if wanted.can_be_in_a_try() => return Ok(Went::Wants(wanted)),
        Put::Wants(wanted) => {
            let one = "That can't be in a try yet, because it takes work of its own first";
            let first = "Make it with a plain `edit` first, without `try`";
            return Err(outside(vec![wanted.step()], all, one, first, false));
        }
    };
    if whole.acts.iter().any(|act: &Act| act.to_launch().is_some()) {
        let wrong = "Nothing in a try plays, so no clip in it can be launched";
        let fix = "Leave `launch` out, and launch it with `cue` once the try is applied";
        return Err(Refusal::new(wrong, fix).into());
    }
    if let Some((_, n)) = players::with_new_code(&whole).first() {
        let wrong = "The code of a player can't be in a try yet, because it has to be run first";
        let first = "Add it with a plain `edit` once the try is applied";
        let mut unfit = outside(vec![*n], all, wrong, first, true);
        // Its words say already when it goes in.
        unfit.no.fix = first.into();
        return Err(unfit);
    }
    let before = now::Before::new(&Reading::of(song.records()), &whole.steps);
    Ok(Went::Done(Added { whole, before }))
}

fn apply_it(call: &mut Call, tries: &mut Tries, name: &str) -> Result<String, Refusal> {
    let mut ask = heard::ask(call, text(call, "say"))?;
    let place = tries.find(name)?;
    unseen::has_looked(call)?;
    let one = &tries.0[place];
    let cuts = one.edits.iter().flat_map(|edit| edit.cut.clone());
    let mut cut: Vec<(Id, Id)> = cuts.collect();
    let brought = one.edits.iter().flat_map(|edit| edit.brought.clone());
    let mut brought: Vec<BroughtIn> = brought.collect();
    let (fit, there) = in_song(call, |song| {
        // A later edit can have taken one of these away again.
        song.on_top(&one.edits(), |song| {
            cut.retain(|(_, part)| song.records().get(*part).is_some());
            let samples = song.records().of(Kind::Sample);
            let files = samples.filter_map(|(_, sample)| sample.get("file")?.text());
            let files: HashSet<&str> = files.collect();
            brought.retain(|one| files.contains(&*one.file));
        })
    });
    if there.is_none() {
        return Err(not_together(call, one, &fit));
    }
    if !fit.left_out.is_empty() {
        let lines = left_out(call, one, &fit.left_out);
        return Err(Refusal::new(lines.join("\n"), one.ways_out()));
    }
    let numbers = one.edits.iter().flat_map(|edit| edit.numbers.clone());
    let numbers: Vec<Numbered> = numbers.collect();
    let reads = one.edits.iter().flat_map(|edit| edit.reads.clone());
    let reads: Vec<Read> = reads.collect();
    unseen::check(call, &fit.steps, &numbers, &one.moves(), &reads)?;
    let moved = one.edits.iter().flat_map(|edit| edit.moved_bars.clone());
    ask.moved_bars = moved.collect();
    let ask = ask.cutting(&cut);
    let asked = match &brought.iter().collect::<Vec<_>>()[..] {
        [] => call.dawai.edit(fit.steps, ask),
        new => call.dawai.edit_with(fit.steps, ask, new),
    };
    let asked = asked.map_err(|no| match no {
        Refused::Stage { wrong, fix } => Refusal { wrong, fix },
        Refused::Song(no) => from_song(&no),
        no @ Refused::PersonsLoop { .. } => super::only_a_loop(&no),
    })?;
    let one = tries.0.remove(place);
    let gone = format!("Your try {} is in the song now.", json!(one.name));
    lets_go(call, one.edits);
    let Some(asked) = asked else {
        let first = "It was all like that already, so nothing was changed.";
        return Ok(short(first.into(), &[gone]));
    };
    written::has_written(call, asked.number);
    let first = heard::first_line(call.dawai, &asked);
    let lines = undo::what_it_did(call, asked.number, vec![gone]);
    Ok(short(first, &lines))
}

fn drop_it(call: &mut Call, tries: &mut Tries, name: &str) -> Result<String, Refusal> {
    let place = tries.find(name)?;
    let one = tries.0.remove(place);
    let says = format!(
        "Your try {} is gone, with {} in it. The song is as it was.",
        json!(one.name),
        one.how_many()
    );
    lets_go(call, one.edits);
    Ok(says)
}

/// Nobody needs these edits any more. A long recording takes a while to go from memory, so it does that away from the song.
fn lets_go(call: &mut Call, edits: Vec<Edit>) {
    let brought: Vec<BroughtIn> = edits.into_iter().flat_map(|edit| edit.brought).collect();
    if !brought.is_empty() {
        // If nobody takes it, it goes right here.
        let _ = call.dawai.works(Box::new(move || drop(brought)));
    }
}

/// `undo` with `try`.
pub(crate) fn takes_back(call: &mut Call, name: &str) -> Result<String, Refusal> {
    let has = |field| call.fields.contains_key(field);
    if has("change") || has("when") {
        let wrong = "With `try`, `undo` takes back the last edit of that try";
        return Err(Refusal::new(wrong, "Pass no `change` and no `when`"));
    }
    with_tries(call, |call, tries| {
        let place = tries.find(name)?;
        let one = &mut tries.0[place];
        let last = one.edits.pop();
        let did = last.as_ref().map(|edit| edit.does.clone());
        let did = did.unwrap_or_default();
        lets_go(call, last.into_iter().collect());
        let (name, left) = (json!(one.name), one.how_many());
        if one.edits.is_empty() {
            tries.0.remove(place);
            return Ok(format!(
                "Taken back: {did}\nThat was all there was in your try {name}, so it's gone."
            ));
        }
        Ok(format!(
            "Taken back: {did}\nYour try {name} has {left} now."
        ))
    })
}

fn not_together(call: &mut Call, one: &Try, fit: &Fit) -> Refusal {
    let why = in_song(call, |song| {
        let reading = Reading::of(song.records());
        fit.not_together.as_ref().map(|no| act::why(&reading, no))
    });
    let why = why.map_or(String::new(), |no| format!(": {}", no.wrong));
    let name = json!(one.name);
    let wrong = format!("The edits in your try {name} don't go into the song together now{why}");
    Refusal::new(wrong, one.ways_out())
}

/// A line for each edit that doesn't fit the song as it is now, and why.
fn left_out(call: &mut Call, one: &Try, out: &[LeftOut]) -> Vec<String> {
    if out.is_empty() {
        return vec![];
    }
    let whys: Vec<String> = in_song(call, |song| {
        let reading = Reading::of(song.records());
        let whys = out.iter().map(|out| act::why(&reading, &out.why).wrong);
        whys.collect()
    });
    let mut lines = vec![];
    for (out, why) in out.iter().zip(whys).take(MOST_LISTED) {
        let edit = &one.edits[out.edit];
        let because = match out.hangs_on {
            _ if edit.sounds_went => {
                "the sound that came in with it went when another song was opened, so bring it in again"
                    .into()
            }
            Some(first) => format!("it needs something that edit {} makes", first + 1),
            None if !out.rewired.is_empty() => who_rewired(call, out),
            None if out.changed.is_some() => who_changed(call, why, out.changed),
            None => who_removed(call, &edit.steps).unwrap_or(why),
        };
        lines.push(format!(
            "Edit {} of {} ({}) doesn't fit the song now: {because}",
            out.edit + 1,
            json!(one.name),
            edit.does,
        ));
    }
    if out.len() > MOST_LISTED {
        lines.push(format!("and {} more don't fit", out.len() - MOST_LISTED));
    }
    lines
}

/// The change that took away something these steps are about, if there's one: `#41 Robin: Removed Answer from Bass`.
fn who_removed(call: &Call, steps: &[Step]) -> Option<String> {
    let song = call.dawai.stage().song();
    let is_made = |id: Id| {
        let mut makes = steps.iter();
        makes.any(|step| matches!(step, Step::Make { id: made, .. } if *made == id))
    };
    // Taking away what's gone already fits.
    let steps = steps.iter().filter(|step| !matches!(step, Step::Remove(_)));
    let named = steps.flat_map(Step::names);
    let is_gone = |id: &Id| id.kind() != Kind::Song && song.records().get(*id).is_none();
    // What an earlier edit of the try makes isn't in the song either, but nobody removed that.
    let gone: HashSet<Id> = named.filter(|id| is_gone(id) && !is_made(*id)).collect();
    if gone.is_empty() {
        return None;
    }
    newest(
        call,
        |fact| matches!(fact, Fact::Gone(id, _) if gone.contains(id)),
    )
}

/// Why an edit that rewires doesn't fit, with the change that got there first if it's known.
fn who_rewired(call: &Call, out: &LeftOut) -> String {
    let change = newest(call, |fact| {
        fact.rewires() && out.rewired.contains(&fact.id())
    });
    let change = change.map_or(String::new(), |change| format!(", in {change}"));
    format!("the connections around it have changed since{change}")
}

/// Why an edit no longer fits, and which change is in its way.
fn who_changed(call: &Call, why: String, number: Option<u64>) -> String {
    let song = call.dawai.stage().song();
    match number.and_then(|number| song.change(number)) {
        Some(change) => format!("{why}, in {}", in_short(call, change)),
        None => why,
    }
}

/// The newest change that did this, as `in_short` says it.
fn newest(call: &Call, did: impl Fn(&Fact) -> bool) -> Option<String> {
    let mut changes = call.dawai.stage().song().since(0).rev();
    let change = changes.find(|change| change.facts.iter().any(&did))?;
    Some(in_short(call, change))
}

/// `#41 Robin: Removed Answer from Bass`
fn in_short(call: &Call, change: &Change) -> String {
    let song = call.dawai.stage().song();
    let name = call.name_of(&change.by.who);
    let title = dawais_title(song, change);
    format!("#{} {name}: {title}", change.number)
}
