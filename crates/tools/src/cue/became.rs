//! What an agent is told of its own edits and cues that landed or were heard before their moment, moved to another bar, were
//! cancelled by someone else, or lost the clip they'd launch. One line for each cause, with every number it's about.
use crate::Call;
use crate::about::shown_text;
use crate::heard::{bar_words, while_looping};
use crate::look::landings::has_landed;
use crate::performed::together;
use song::{Fact, Id, Song, Who};
use stage::{Told, Waiting, When};
use time::BarBeat;

/// How many causes of one kind have a line of their own. What the others did is one line together.
const MOST_CAUSES: usize = 3;

/// The numbers that each cause is about, the first cause first.
struct Causes<K>(Vec<(K, Vec<String>)>);

impl<K: PartialEq> Causes<K> {
    fn add(&mut self, cause: K, number: String) {
        match self.0.iter_mut().find(|(one, _)| *one == cause) {
            Some((_, numbers)) if numbers.contains(&number) => {}
            Some((_, numbers)) => numbers.push(number),
            None => self.0.push((cause, vec![number])),
        }
    }

    /// `line` has the numbers and the cause, and `rest` the numbers of all causes that have no line of their own.
    fn say(
        &self,
        line: impl Fn(&K, &[String]) -> String,
        rest: impl Fn(&[String]) -> String,
    ) -> Vec<String> {
        let (first, others) = self.0.split_at(self.0.len().min(MOST_CAUSES));
        let mut said: Vec<String> = first.iter().map(|(k, all)| line(k, all)).collect();
        if !others.is_empty() {
            let all: Vec<String> = others.iter().flat_map(|(_, all)| all.clone()).collect();
            said.push(rest(&all));
        }
        said
    }
}

/// A clip that's gone from the song: what it was called, and the change that removed it with who made that.
type Gone = (String, Option<(u64, Who)>);

/// What became of a change that moved.
#[derive(PartialEq)]
enum Now {
    Lands,
    Landed,
    /// The song goes round, and never gets there.
    Never,
}

/// The bar that the agent knew, if there was one, what became of it, and the bar where that is.
type Move = (Option<String>, Now, String);

pub fn told(call: &Call, all: &[(u64, Told)]) -> Vec<String> {
    let mut cancelled = Causes::<Who>(vec![]);
    let mut opened = Causes::<(Who, u64)>(vec![]);
    let (mut forward, mut early) = (Causes::<u64>(vec![]), Causes::<u64>(vec![]));
    let mut again = Causes::<u64>(vec![]);
    let mut gone: Vec<(u64, Vec<Gone>)> = vec![];
    // The whole list can be long, so it's only made for what needs it.
    let needs_list = |what: &Told| {
        matches!(
            what,
            Told::Moved { .. } | Told::HeardEarly { .. } | Told::WaitsAgain { .. }
        )
    };
    let mut waiting = match all.iter().any(|(_, what)| needs_list(what)) {
        true => call.dawai.stage().waiting(),
        false => vec![],
    };
    let (mut moves, mut moved) = (Causes::<Move>(vec![]), vec![]);
    for (number, what) in all {
        match what {
            Told::Cancelled { by } => cancelled.add(by.clone(), format!("#{number}")),
            Told::VersionOpened { by, kept_in } => {
                opened.add((by.clone(), *kept_in), format!("#{number}"));
            }
            Told::CameForward { because } => match undone_by(call, *number, *because) {
                // It landed only to be undone at once, so nobody heard it.
                Some(by) if by != *call.by => cancelled.add(by, format!("#{number}")),
                Some(_) => {}
                None => forward.add(*because, named(call, *number)),
            },
            Told::HeardEarly { because } => early.add(*because, named(call, *number)),
            Told::WaitsAgain { because } => again.add(*because, named(call, *number)),
            Told::Moved { was, is, .. } => {
                if let Some(one) = moved_to(call, &waiting, *number, *was, *is) {
                    moves.add(one, format!("#{number}"));
                    moved.push(*number);
                }
            }
            Told::ClipIsGone { clip } => {
                let one = removed(call.dawai.stage().song(), *number, *clip);
                match gone.iter_mut().find(|(cue, _)| cue == number) {
                    Some((_, clips)) => clips.push(one),
                    None => gone.push((*number, vec![one])),
                }
            }
            _ => {}
        }
    }
    let mut lost = Causes::<Vec<Gone>>(vec![]);
    for (number, clips) in gone {
        lost.add(clips, format!("#{number}"));
    }

    let mut said = cancelled.say(
        |by, all| {
            let (by, them) = (called(call, by), it(all));
            format!(
                "{} won't happen: {by} cancelled {them}. Don't build on {them}, and ask before you do {them} again.",
                together(all)
            )
        },
        |all| format!("{} won't happen either: others cancelled {}.", together(all), it(all)),
    );
    said.extend(opened.say(
        |(by, version), all| {
            let (by, them) = (called(call, by), it(all));
            format!(
                "{} won't happen: {by} opened another version of the song, and Version {version} has {them}. The song is another one now, so look at it again before you go on.",
                together(all)
            )
        },
        |all| format!("{} won't happen either: versions were opened.", together(all)),
    ));
    said.extend(forward.say(
        |because, all| {
            let by = by(call, *because);
            let is_own = by.as_ref() == Some(call.by);
            let whose = by.map_or("someone's".into(), |by| whose(call, &by));
            let (all, them) = (together(all), it(all));
            // Early can sound like a fault, if it's not by its own doing.
            let fine = match is_own {
                true => String::new(),
                false => format!(" Nothing is wrong with {them}."),
            };
            format!("{all} landed early, because {whose} #{because} needed {them}.{fine}")
        },
        |all| {
            format!(
                "{} landed early too, because later changes needed {}.",
                together(all),
                it(all)
            )
        },
    ));
    said.extend(again.say(
        |because, all| {
            let who = by(call, *because).map_or("someone".into(), |by| called(call, &by));
            let (all, is_one) = (together(all), all.len() == 1);
            let (waits, them) = if is_one {
                ("waits", "it")
            } else {
                ("wait", "them")
            };
            // What was cancelled is out of the list. What brings it back is there in its place.
            let listed = match waiting.iter().any(|one| one.number == *because) {
                true => format!(" as #{because}"),
                false => String::new(),
            };
            let song = call.dawai.stage().song();
            let undone = undone_in(song, *because);
            let is_undo = |number: &u64| song.change(*number).is_some_and(|c| !c.undoes.is_empty());
            if !undone.is_empty() && !undone.iter().any(is_undo) {
                // That had set the same.
                let undone: Vec<String> =
                    undone.iter().map(|number| format!("#{number}")).collect();
                return format!(
                    "{all} {waits} to land again, because {who} undid {}.",
                    together(&undone)
                );
            }
            format!("{all} {waits} to land again{listed}, because {who} brought {them} back.")
        },
        |all| {
            let waits = if all.len() == 1 { "waits" } else { "wait" };
            format!("{} {waits} to land again too.", together(all))
        },
    ));
    // One that moved has a line of its own on where it lands.
    waiting.retain(|one| !moved.contains(&one.number));
    said.extend(early.say(
        |because, all| {
            let who = by(call, *because).map_or("someone".into(), |by| called(call, &by));
            let undone = undone_in(call.dawai.stage().song(), *because);
            let undone: Vec<String> = undone.iter().map(|number| format!("#{number}")).collect();
            // Or the agent may do it again. By now it can have landed.
            let waits = |one: &String| {
                waiting
                    .iter()
                    .filter(|waits| !call.dawai.stage().is_settled(waits.number))
                    .any(|waits| one.ends_with(&format!("#{}", waits.number)))
            };
            let still = match all.iter().all(waits) {
                true if all.len() == 1 => " It still lands as planned.",
                true => " They still land as planned.",
                false => "",
            };
            let did = match undone.is_empty() {
                true => format!("set the same in #{because}"),
                false => format!("undid {}", together(&undone)),
            };
            format!(
                "{} {} heard already, at least in part, because {who} {did}.{still}",
                together(all),
                is(all)
            )
        },
        |all| {
            format!(
                "{} {} heard already too, at least in part, because of other changes.",
                together(all),
                is(all)
            )
        },
    ));
    said.extend(moves.say(
        |one, all| in_words(call, one, all),
        |all| format!("{} moved to other bars too.", together(all)),
    ));
    said.extend(lost.say(
        |clips, all| {
            let names: Vec<String> = clips.iter().map(|(name, _)| name.clone()).collect();
            let (names, them) = (together(&names), it(clips));
            let first = clips.first().and_then(|(_, by)| by.as_ref());
            let is_one = clips.iter().all(|(_, by)| by.as_ref() == first);
            let why = match first.filter(|_| is_one) {
                Some((number, by)) => format!("{} removed {them} in #{number}", called(call, by)),
                None if clips.len() == 1 => "it isn't in the song any more".into(),
                None => "they aren't in the song any more".into(),
            };
            format!("{} didn't launch {names}: {why}.", together(all))
        },
        |all| {
            format!(
                "{} didn't launch clips that aren't in the song any more.",
                together(all)
            )
        },
    ));
    said
}

/// Nothing if the agent needn't know: it was taken back, or lands in the bar it knew or asked for after all.
fn moved_to(
    call: &Call,
    waiting: &[Waiting],
    number: u64,
    was: Option<BarBeat>,
    is: Option<BarBeat>,
) -> Option<Move> {
    let stage = call.dawai.stage();
    if stage.song().undone_by(number).is_some() {
        return None;
    }
    let (now, at) = match waiting.iter().find(|one| one.number == number) {
        // Its moment has come, and the list says what it still needs.
        Some(one) if one.held => return None,
        Some(one) => match one.lands {
            Some(place) => {
                let at = stage.time_map().bar_beat(place.song);
                // Such as once a loop is off that never got there.
                if was.is_none() && one.asked == When::AtBar(at.bar) {
                    return None;
                }
                (Now::Lands, Some(at))
            }
            None => (Now::Never, None),
        },
        // A `look` that waits says where each one landed.
        None if call.fields.contains_key("wait") => return None,
        None if has_landed(stage, number) => (Now::Landed, is),
        None => return None,
    };
    if was.map(|at| at.bar) == at.map(|at| at.bar) {
        return None;
    }
    let at = at.map_or(String::new(), bar_words);
    Some((was.map(bar_words), now, at))
}

fn in_words(call: &Call, (was, now, at): &Move, all: &[String]) -> String {
    let (which, is_one) = (together(all), all.len() == 1);
    let instead = was.as_ref().map(|was| format!(" instead of {was}"));
    let instead = instead.unwrap_or_default();
    match now {
        Now::Lands => {
            let lands = if is_one { "lands" } else { "land" };
            format!("{which} now {lands} at {at}{instead}.")
        }
        Now::Landed => format!("{which} landed at {at}{instead}."),
        Now::Never => {
            let (were, waits) = match is_one {
                true => ("was", "It still waits"),
                false => ("were", "They still wait"),
            };
            let was = was.as_deref().unwrap_or("a bar");
            let looping = while_looping(call.dawai.stage());
            let looping = looping.map_or(String::new(), |bars| format!(" {bars}"));
            format!(
                "{which} {were} to land at {was}, but the song doesn't get there{looping}. {waits}."
            )
        }
    }
}

/// Whoever asked for this edit or cue. Nobody if it's too long ago for the log.
fn by(call: &Call, number: u64) -> Option<Who> {
    let mut entries = call.dawai.stage().log_since(number.saturating_sub(1));
    let entry = entries.next().filter(|entry| entry.number == number)?;
    entry.by().map(|by| by.who.clone())
}

/// Who undid the first of these with the second, if that's what the second did.
fn undone_by(call: &Call, number: u64, because: u64) -> Option<Who> {
    let change = call.dawai.stage().song().change(because)?;
    let undoes = change.undoes.contains(&number);
    undoes.then(|| change.by.who.clone())
}

/// What it undid, if it's an undo.
fn undone_in(song: &Song, number: u64) -> Vec<u64> {
    song.change(number)
        .map_or(vec![], |change| change.undoes.clone())
}

/// `#210`, or `Marlow's #210` if it's someone else's: whoever brought it forward is told too.
fn named(call: &Call, number: u64) -> String {
    match by(call, number).filter(|by| by != call.by) {
        Some(by) => format!("{} #{number}", whose(call, &by)),
        None => format!("#{number}"),
    }
}

fn called(call: &Call, who: &Who) -> String {
    match who == call.by {
        true => "you".into(),
        false => call.name_of(who),
    }
}

fn whose(call: &Call, who: &Who) -> String {
    match who == call.by {
        true => "your".into(),
        false => format!("{}'s", call.name_of(who)),
    }
}

/// The clip as it was when it was removed, since this cue was asked for.
fn removed(song: &Song, cue: u64, clip: Id) -> Gone {
    let gone = song.since(cue).rev().find_map(|change| {
        let mut facts = change.facts.iter();
        let was = facts.find_map(|fact| match fact {
            Fact::Gone(id, was) if *id == clip => Some(was),
            _ => None,
        })?;
        Some((was, (change.number, change.by.who.clone())))
    });
    let name = gone
        .as_ref()
        .and_then(|(was, _)| was.get("name"))
        .and_then(|name| name.text());
    (
        shown_text(name.unwrap_or_default(), clip),
        gone.map(|(_, by)| by),
    )
}

fn it<T>(all: &[T]) -> &'static str {
    if all.len() == 1 { "it" } else { "them" }
}

fn is<T>(all: &[T]) -> &'static str {
    if all.len() == 1 { "is" } else { "are" }
}
