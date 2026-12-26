//! What an agent is told of its own edits and cues that landed or were heard before their moment, were cancelled by someone
//! else, or lost the clip they'd launch. One line for each cause, with every number it's about.
use crate::Call;
use crate::about::shown_text;
use crate::performed::together;
use song::{Fact, Id, Song, Who};
use stage::Told;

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

pub fn told(call: &Call, all: &[(u64, Told)]) -> Vec<String> {
    let mut cancelled = Causes::<Who>(vec![]);
    let (mut forward, mut early) = (Causes::<u64>(vec![]), Causes::<u64>(vec![]));
    let mut gone: Vec<(u64, Vec<Gone>)> = vec![];
    for (number, what) in all {
        match what {
            Told::Cancelled { by } => cancelled.add(by.clone(), format!("#{number}")),
            Told::CameForward { because } => match undone_by(call, *number, *because) {
                // It landed only to be undone at once, so nobody heard it.
                Some(by) if by != *call.by => cancelled.add(by, format!("#{number}")),
                Some(_) => {}
                None => forward.add(*because, named(call, *number)),
            },
            Told::HeardEarly { because } => early.add(*because, named(call, *number)),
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
    let waiting: Vec<u64> = match early.0.is_empty() {
        true => vec![],
        false => { call.dawai.stage().waiting().into_iter() }
            .map(|one| one.number)
            .collect(),
    };
    said.extend(early.say(
        |because, all| {
            let who = by(call, *because).map_or("someone".into(), |by| called(call, &by));
            let change = call.dawai.stage().song().change(*because);
            let undone = change.into_iter().flat_map(|change| &change.undoes);
            let undone: Vec<String> = undone.map(|number| format!("#{number}")).collect();
            // Or the agent may do it again. By now it can have landed.
            let waits = |one: &String| {
                waiting
                    .iter()
                    .any(|number| one.ends_with(&format!("#{number}")))
            };
            let still = match all.iter().all(waits) {
                true if all.len() == 1 => " It still lands as planned.",
                true => " They still land as planned.",
                false => "",
            };
            format!(
                "{} {} heard already, at least in part, because {who} undid {}.{still}",
                together(all),
                is(all),
                together(&undone)
            )
        },
        |all| {
            format!(
                "{} {} heard already too, at least in part, because of other undos.",
                together(all),
                is(all)
            )
        },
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
