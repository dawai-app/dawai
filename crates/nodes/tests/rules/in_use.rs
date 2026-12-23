//! Some settings only count in use: with a certain choice, with a sound on the trigger, while something moves another setting,
//! or in a Notes box. So what does nothing at first is tried in more ways before it's called wrong.
use super::{amount, base, music};
use kit::Try;
use kit::describe::{Def, Input, Runs, Setting, Unit};

/// What's being tried. It's left alone in every way a node is set up.
#[derive(Clone, Copy)]
pub enum Tried<'a> {
    Setting(&'a Setting),
    Input(Input),
}

/// Stops with `nothing` if `does` says no however the node is set up. The first is as the other rules play it.
pub fn matters(def: &Def, tried: Tried, does: impl Fn(&Try) -> bool, nothing: &str) {
    if !does(&base(def)) {
        matters_in_use(def, tried, does, nothing);
    }
}

/// The same, for what has already done nothing in the first. A setting that needs a certain choice or a Notes box has to
/// have that in its help, or nobody would find out.
pub fn matters_in_use(def: &Def, tried: Tried, does: impl Fn(&Try) -> bool, nothing: &str) {
    // A node that takes notes is in a box every time.
    let goes_in_a_box = def.runs == Runs::Either && !def.takes(Input::Notes);
    for in_a_box in [false, true] {
        if in_a_box && !goes_in_a_box {
            continue;
        }
        let ways = with_each_choice(def, tried, in_use(def, tried, in_a_box));
        let Tried::Setting(s) = tried else {
            if ways.iter().any(|(_, base)| does(base)) {
                return;
            }
            continue;
        };
        let works: Vec<_> = ways.iter().filter(|(_, base)| does(base)).collect();
        let Some((first, _)) = works.first() else {
            continue;
        };
        let needs_no_choice = works.len() == ways.len();
        let says_which = needs_no_choice || works.iter().any(|(choice, _)| has(s.help, choice));
        let says_box = !in_a_box || s.help.to_lowercase().contains("in a notes box");
        let when = match (says_box, says_which) {
            (true, true) => return,
            (true, false) => format!("with {first}"),
            (false, true) => "in a Notes box".into(),
            (false, false) => format!("in a Notes box with {first}"),
        };
        panic!(
            "{} only does something {when}, and its help doesn't say so",
            s.id
        );
    }
    panic!("{nothing}");
}

/// Music on its trigger, and every other `fast` setting moved by a slow wave.
fn in_use(def: &Def, tried: Tried, in_a_box: bool) -> Try {
    let mut new = base(def);
    if in_a_box {
        new = new.note(57.0, 1.0);
    }
    if def.takes(Input::Trigger) && !matches!(tried, Tried::Input(Input::Trigger)) {
        new = new.trigger_wave(|t| music(t)[0]);
    }
    let others = def.settings.iter().filter(|s| s.fast && !is(tried, s));
    for s in others {
        if let Some(amount) = amount(s) {
            new = new.moves(s.id, amount, |t| {
                (t * 3.0 * std::f64::consts::TAU).sin() as f32
            });
        }
    }
    new
}

/// Once with each choice that the node has, and that choice's name. Without any it's as it was, with no name.
fn with_each_choice<'a>(def: &'a Def, tried: Tried, base: Try) -> Vec<(&'a str, Try)> {
    let choices = def.settings.iter();
    let choices = choices.filter(|s| s.unit == Unit::Choice && !is(tried, s));
    let ways: Vec<_> = choices
        .flat_map(|s| (0..).zip(s.choices).map(move |(i, name)| (s, i, *name)))
        .map(|(s, i, name)| (name, base.set(s.id, i as f32)))
        .collect();
    if ways.is_empty() {
        vec![("", base)]
    } else {
        ways
    }
}

fn is(tried: Tried, s: &Setting) -> bool {
    matches!(tried, Tried::Setting(tried) if tried.id == s.id)
}

/// Whether this name is in the help, as a word of its own. With its capital, so that "one" isn't One.
fn has(help: &str, name: &str) -> bool {
    help.match_indices(name).any(|(at, _)| {
        let before = help[..at].chars().next_back();
        let after = help[at + name.len()..].chars().next();
        ![before, after]
            .into_iter()
            .flatten()
            .any(char::is_alphanumeric)
    })
}
