//! What must be true of every node. Nothing here names one. Each rule stops with what's wrong, in words that stand
//! alone.
use kit::describe::{Def, Gives, Input, Moves, Runs, Setting, Unit, nodes};
use kit::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

mod in_use;
mod rates;

use in_use::{Tried, has, matters, matters_in_use};

pub type Rule = fn(&Def);

/// Every rule, with a name that says what it asks.
pub const RULES: &[(&str, Rule)] = &[
    ("its_description_is_right", its_description_is_right),
    ("every_setting_matters", every_setting_matters),
    (
        "everything_in_its_list_matters",
        everything_in_its_list_matters,
    ),
    (
        "every_entry_in_its_list_matters",
        every_entry_in_its_list_matters,
    ),
    ("what_can_be_moved_moves", what_can_be_moved_moves),
    ("every_input_matters", every_input_matters),
    ("what_it_shows_changes", what_it_shows_changes),
    ("it_is_the_same_every_time", it_is_the_same_every_time),
    ("it_is_as_late_as_it_says", it_is_as_late_as_it_says),
    (
        "a_reused_voice_is_like_a_new_one",
        a_reused_voice_is_like_a_new_one,
    ),
    (
        "one_note_never_changes_another",
        one_note_never_changes_another,
    ),
    (
        "one_voice_sounds_like_one_of_eight",
        one_voice_sounds_like_one_of_eight,
    ),
    (
        "a_control_that_moves_by_itself_has_a_depth",
        a_control_that_moves_by_itself_has_a_depth,
    ),
    (
        "it_sounds_the_same_at_another_rate",
        rates::it_sounds_the_same_at_another_rate,
    ),
];

/// What a rule says about one node, if it's broken. The engine does the Notes box's work, so here only its description
/// can be looked at.
pub fn broken(rule: Rule, def: &Def) -> Option<String> {
    let rule = if def.holds_nodes {
        its_description_is_right
    } else {
        rule
    };
    let wrong = catch_unwind(AssertUnwindSafe(|| rule(def))).err()?;
    let text = wrong
        .downcast_ref::<String>()
        .cloned()
        .or(wrong.downcast_ref::<&str>().map(|s| s.to_string()));
    Some(text.unwrap_or_else(|| "it stopped without saying why".into()))
}

/// A low and a high tone, different on each side. It gets louder and quieter, because a steady sound would hide what a
/// compressor's release does. The quiet part is quiet enough for a gate to shut.
fn music(t: f64) -> [f32; 2] {
    let tone = |hz: f64| (t * hz * std::f64::consts::TAU).sin() as f32;
    let loud = if t % 0.4 < 0.15 { 1.0 } else { 0.01 };
    let (low, high) = (tone(130.0), tone(2900.0));
    [
        (low * 0.4 + high * 0.1) * loud,
        (low * 0.3 + high * 0.15) * loud,
    ]
}

/// As its `test_with` says, with music coming in, and a note half as long as the test.
fn base(def: &Def) -> Try {
    let mut base = Try::node(def.id);
    if def.takes(Input::Sound) {
        base = base.stereo(music);
    }
    if def.takes(Input::Notes) {
        base.note(57.0, 1.0)
    } else {
        base
    }
}

/// Plays it, and checks that what comes out is something a person could listen to.
fn play(base: &Try, beats: f64) -> Heard {
    let heard = base.play(beats);
    for x in heard
        .sound
        .iter()
        .chain(&heard.right)
        .chain(&heard.control)
        .chain(heard.all_shown.iter().flatten())
    {
        assert!(x.is_finite(), "something that isn't a number came out");
    }
    let loudest = heard
        .sound
        .iter()
        .chain(&heard.right)
        .fold(0f32, |most, x| most.max(x.abs()));
    assert!(
        loudest < 16.0,
        "it got as loud as {loudest}. 1 is full level, and nothing should go near 16"
    );
    let furthest = heard.control.iter().fold(0f32, |most, x| most.max(x.abs()));
    assert!(
        furthest <= 1.001,
        "it gave {furthest}. A control stays from -1 to 1"
    );
    heard
}

/// Whether anyone could tell them apart.
fn differ(a: &Heard, b: &Heard) -> bool {
    let far = |a: &[f32], b: &[f32]| a.iter().zip(b).any(|(a, b)| (a - b).abs() > 1e-3);
    far(&a.sound, &b.sound) || far(&a.right, &b.right) || far(&a.control, &b.control)
}

/// Whether they're the same to the last digit, with what they show and when they end.
fn same(a: &Heard, b: &Heard) -> bool {
    let sound = a.sound == b.sound && a.right == b.right && a.control == b.control;
    sound && a.all_shown == b.all_shown && a.finished == b.finished
}

fn its_description_is_right(def: &Def) {
    let module = def
        .module
        .rsplit("::")
        .next()
        .unwrap_or("")
        .trim_start_matches("r#");
    assert!(
        module == def.id,
        "its id is \"{}\", so its file should be {}.rs",
        def.id,
        def.id
    );
    assert!(
        nodes().iter().filter(|other| other.id == def.id).count() == 1,
        "another node has the same id"
    );
    let listed = def.list.iter().flat_map(|list| {
        list.each
            .iter()
            .map(|s| (s.id, s.help))
            .chain([(list.id, list.help)])
    });
    let settings = def.settings.iter().map(|s| (s.id, s.help));
    let shows = def.shows.iter().map(|s| (s.id, s.help));
    for (what, words) in settings
        .chain(listed)
        .chain(shows)
        .chain([("name", def.name), ("about", def.about)])
    {
        assert!(
            !words.trim().is_empty() && !words.contains('\n'),
            "{what} needs one line of words"
        );
    }
    for (what, words) in [("about", def.about)]
        .into_iter()
        .chain(def.settings.iter().map(|s| (s.id, s.help)))
    {
        assert!(
            words.ends_with('.'),
            "{what}: \"{words}\" should be a sentence, ending with a full stop"
        );
    }
    let passes_sound = def.takes(Input::Sound) && def.gives == Gives::Sound;
    assert!(
        passes_sound || !def.only_sends,
        "`only_sends` is for a node that takes sound and gives it"
    );
    assert!(
        (passes_sound && def.delays == 0.0) || !def.late_on_purpose,
        "`late_on_purpose` is for a node that takes sound and gives it, and it can't have `delays` too"
    );
    assert!(
        !def.holds_nodes || def.module == "kit::notes",
        "`holds_nodes` is only for the Notes box, which the engine runs. The other rules don't look at such a node"
    );
}

fn every_setting_matters(def: &Def) {
    for s in def.settings {
        let tried = Tried::Setting(s);
        let nothing = format!("{} does nothing", s.id);
        if s.unit == Unit::Sample {
            let does = |base: &Try| differ(&play(base, 2.0), &play(&base.no_sample(s.id), 2.0));
            matters(def, tried, does, &nothing);
        } else if s.choices.is_empty() {
            // Not quite the highest, because all the way round a cycle is the same as not at all.
            let high = s.lowest + (s.highest - s.lowest) * 0.93;
            let high = if s.check(high).is_ok() {
                high
            } else {
                high.round()
            };
            let does = |base: &Try| {
                let [low, high] = [s.lowest, high].map(|x| play(&base.set(s.id, x), 2.0));
                differ(&low, &high)
            };
            matters(def, tried, does, &nothing);
            play(&base(def).set(s.id, s.highest), 2.0);
        } else {
            let each: Vec<_> = (0..s.choices.len())
                .map(|i| play(&base(def).set(s.id, i as f32), 2.0))
                .collect();
            for (a, b) in (0..each.len()).flat_map(|b| (0..b).map(move |a| (a, b))) {
                if differ(&each[a], &each[b]) {
                    continue;
                }
                let does = |base: &Try| {
                    let [a, b] = [a, b].map(|i| play(&base.set(s.id, i as f32), 2.0));
                    differ(&a, &b)
                };
                let [a, b] = [s.choices[a], s.choices[b]];
                let same = format!("{}: {a} and {b} sound the same", s.id);
                matters_in_use(def, tried, does, &same);
            }
        }
    }
}

fn everything_in_its_list_matters(def: &Def) {
    let Some(list) = &def.list else { return };
    let base = base(def).no_entries().note(60.0, 1.0);
    let does = |s: &Setting, with: &[(&str, f32)]| {
        let [low, high] = [s.lowest, s.highest].map(|x| {
            let entry = [with, &[(s.id, x)]].concat();
            play(&base.entry(&entry), 2.0)
        });
        differ(&low, &high)
    };
    for s in list.each {
        let matters = match s.unit {
            Unit::Text => continue, // it's only for people
            Unit::Sample => differ(
                &play(&base.entry(&[]), 2.0),
                &play(&base.entry(&[]).no_sample(s.id), 2.0),
            ),
            _ => {
                does(s, &[]) || {
                    // It may only count with one of the list's choices. Then its help has to say which.
                    let choices = list.each.iter();
                    let choices =
                        choices.filter(|other| other.unit == Unit::Choice && other.id != s.id);
                    let each = choices.flat_map(|other| {
                        let names = (0..).zip(other.choices);
                        names.map(move |(i, name)| (other.id, i as f32, *name))
                    });
                    let works: Vec<_> = each.filter(|(id, i, _)| does(s, &[(id, *i)])).collect();
                    if let Some((_, _, name)) = works.first() {
                        assert!(
                            works.iter().any(|(_, _, name)| has(s.help, name)),
                            "{} in {} only does something with {name}, and its help doesn't say so",
                            s.id,
                            list.id
                        );
                    }
                    !works.is_empty()
                }
            }
        };
        assert!(matters, "{} in {} does nothing", s.id, list.id);
    }
    assert!(
        differ(&play(&base, 2.0), &play(&base.entry(&[]), 2.0)),
        "{} does nothing",
        list.id
    );
}

/// Takes each of three entries away in turn, to hear whether it's missed. Which entries sound may depend on what's in
/// them, as when each is for some of the notes. So the two that stay are as different from it as they can be, in one
/// value at a time, until it's missed.
fn every_entry_in_its_list_matters(def: &Def) {
    let Some(list) = &def.list else { return };
    let empty = base(def).no_entries().note(60.0, 1.0);
    let mut others = vec![];
    for s in list.each {
        if !matches!(s.unit, Unit::Text | Unit::Sample) {
            others.extend([[(s.id, s.lowest)], [(s.id, s.highest)]]);
        }
    }
    for (place, name) in ["first", "second", "third"].into_iter().enumerate() {
        let missed = |other: &[(&str, f32)]| {
            let mut with = empty.clone();
            for i in 0..3 {
                with = with.entry(if i == place { &[] } else { other });
            }
            let without = empty.entry(other).entry(other);
            differ(&play(&with, 2.0), &play(&without, 2.0))
        };
        assert!(
            missed(&[]) || others.iter().any(|other| missed(other)),
            "with three entries in {}, the {name} does nothing",
            list.id
        );
    }
}

/// How far something moves it here. Nothing if it can only be set.
fn amount(s: &Setting) -> Option<f32> {
    match s.unit.moves() {
        Moves::Never => None,
        Moves::ByTimes => Some(4.0),
        Moves::BySemitones | Moves::Evenly => Some((s.highest - s.lowest).min(24.0) / 2.0),
    }
}

fn what_can_be_moved_moves(def: &Def) {
    let still = play(&base(def), 2.0);
    for s in def.settings {
        let Some(amount) = amount(s) else { continue };
        let tried = Tried::Setting(s);
        let in_use;
        let moved = |base: &Try| {
            let moved = base.moves(s.id, amount, |t| if t < 0.3 { 0.9 } else { -0.9 });
            play(&moved, 2.0)
        };
        let usual = base(def);
        let (setup, still) = if differ(&moved(&usual), &still) {
            (usual, &still)
        } else {
            let does = |base: &Try| differ(&moved(base), &play(base, 2.0));
            let nothing = format!("{} does nothing when something moves it", s.id);
            let setup = matters_in_use(def, tried, does, &nothing);
            in_use = play(&setup, 2.0);
            (setup, &in_use)
        };
        // A sound that moves it only in the first half of each block, or only in the second. The last sample is left
        // alone, so a node that asks once for each block hears nothing of one or the other.
        // Only where moving it slowly was heard, or a choice that reads it once a block would be let off by another.
        for half in [0..15, 16..31].iter().filter(|_| s.fast) {
            let within = |t: f64| (t * 48_000.0).round() as i64 % BLOCK as i64;
            let half = half.clone();
            let wobble = move |t| if half.contains(&within(t)) { 0.9 } else { 0.0 };
            assert!(
                differ(&play(&setup.moves(s.id, amount, wobble), 2.0), still),
                "{id} is `fast`, but isn't used at every sample. Read it with `set.{id}.at(i)`",
                id = s.id
            );
        }
    }
}

fn every_input_matters(def: &Def) {
    let usual = play(&base(def), 2.0);
    for input in def.takes {
        // Whether it does something, set up like this and heard like that.
        let does = |base: &Try, heard: &Heard| match input {
            Input::Sound => differ(heard, &play(&base.sound(0.0), 2.0)),
            Input::Trigger => differ(heard, &play(&base.trigger_wave(|t| music(t)[0]), 2.0)),
            Input::Notes => {
                let [short, higher] =
                    [(57.0, 0.5), (64.0, 1.0)].map(|(key, long)| base.note(key, long));
                // A drum takes no notice of either, only of when its note begins. That's tried outside a Notes box,
                // where a node that ignores its notes is the same both times. Inside one, every node starts with its
                // note.
                let [at_once, later] = [0.0, 0.5].map(|beat| play(&base.note_begins(beat), 2.0));
                differ(heard, &play(&short, 2.0))
                    || differ(heard, &play(&higher, 2.0))
                    || differ(&at_once, &later)
            }
        };
        let first = match input {
            Input::Trigger => differ(&usual, &play(&base(def).trigger(1.0), 2.0)),
            _ => does(&base(def), &usual),
        };
        if !first {
            let nothing = format!("it takes {input:?}, and that does nothing");
            let does = |base: &Try| does(base, &play(base, 2.0));
            matters_in_use(def, Tried::Input(*input), does, &nothing);
        }
    }
}

fn what_it_shows_changes(def: &Def) {
    let heard = play(&base(def), 2.0);
    for (i, show) in def.shows.iter().enumerate() {
        let first = heard.all_shown[0][i];
        assert!(
            heard
                .all_shown
                .iter()
                .any(|shown| (shown[i] - first).abs() > 1e-3),
            "{} never changes",
            show.id
        );
    }
}

fn it_is_the_same_every_time(def: &Def) {
    assert!(
        same(&play(&base(def), 2.0), &play(&base(def), 2.0)),
        "it wasn't the same twice"
    );
}

fn it_is_as_late_as_it_says(def: &Def) {
    if !def.takes(Input::Sound) || def.gives != Gives::Sound {
        return;
    }
    if def.late_on_purpose {
        return nothing_leaves_within_1_ms(def);
    }
    // Compared with silence coming in, because it may also make a sound of its own.
    // As loud as the loud part of the music, so a gate that lets that through opens for this too. Less than a 200th of
    // it is only a trace, not the sound.
    let silent = play(&base(def).sound(0.0), 1.0);
    let heard = play(&base(def).wave(|t| if t > 0.1 { 0.5 } else { 0.0 }), 1.0);
    let Some(came) = heard
        .sound
        .iter()
        .zip(&silent.sound)
        .position(|(a, b)| (a - b).abs() > 2.5e-3)
    else {
        panic!(
            "nothing came through, so there's no telling how late it is. Open it up in `test_with`"
        );
    };
    let (late, says) = ((came as f32 - 4801.0) / 48.0, def.delays);
    assert!(
        (late - says).abs() < 0.07,
        "its sound comes out {late:.2} ms late, and `delays` says {says} ms"
    );
}

/// What a node promises with `late_on_purpose`. A sound that goes round in a loop relies on it. It's tried as it starts, with
/// each number at either end, and with all of them there. Outside a Notes box, because following a note may make it shorter
/// there.
fn nothing_leaves_within_1_ms(def: &Def) {
    let numbers = def.settings.iter().filter(|s| amount(s).is_some());
    let numbers: Vec<_> = numbers.collect();
    let mut setups = vec![(String::new(), base(def))];
    for end in ["lowest", "highest"] {
        let at = |s: &Setting| if end == "lowest" { s.lowest } else { s.highest };
        let mut all = base(def);
        for s in &numbers {
            all = all.set(s.id, at(s));
            let by_itself = base(def).set(s.id, at(s));
            setups.push((format!(" with {} at its {end}", s.id), by_itself));
        }
        setups.push((format!(" with every number at its {end}"), all));
    }
    for (which, (with, setup)) in setups.iter().enumerate() {
        let silent = play(&setup.sound(0.0), 1.0);
        let heard = play(&setup.wave(|t| if t > 0.1 { 0.5 } else { 0.0 }), 1.0);
        let sides = [(&heard.sound, &silent.sound), (&heard.right, &silent.right)];
        let came = sides.map(|(a, b)| a.iter().zip(b).position(|(a, b)| (a - b).abs() > 1e-6));
        let Some(came) = came.into_iter().flatten().min() else {
            assert!(
                which > 0,
                "nothing came through, so there's no telling how late it is. Open it up in `test_with`"
            );
            continue;
        };
        let late = (came as f32 - 4801.0) / 48.0;
        assert!(
            late >= 1.0,
            "`late_on_purpose` promises that no sound leaves within 1 ms, and some leaves after {late:.2} ms{with}"
        );
    }
}

fn a_reused_voice_is_like_a_new_one(def: &Def) {
    if def.runs == Runs::Once {
        return;
    }
    for note in [base(def).note(57.0, 1.0), base(def).note(57.0, 4.0)] {
        let new = play(&note, 1.0);
        // Cut off in the middle, and after a whole test recording has played to its end.
        for before in [0.5, 2.5] {
            assert!(
                same(&new, &play(&note.reused(before), 1.0)),
                "a note sounds, shows or ends differently when its voice has played another. Forget that one in `clear`"
            );
        }
    }
}

fn one_note_never_changes_another(def: &Def) {
    if def.runs == Runs::Once {
        return;
    }
    let note = base(def).note(57.0, 4.0);
    let by_itself = play(&note.others_start(1e9), 2.0);
    // Together, partway through, and before it, so that the others also end first.
    for when in [0.0, 0.7, -0.7] {
        let beside_others = play(&note.others_start(when), 2.0);
        assert!(
            same(&by_itself, &beside_others),
            "one note changes how another sounds, what it shows or when it ends: each voice may only use its own numbers"
        );
    }
}

fn one_voice_sounds_like_one_of_eight(def: &Def) {
    if def.runs == Runs::Either {
        let (one, eight) = (play(&base(def).alone(), 2.0), play(&base(def), 2.0));
        assert!(
            same(&one, &eight),
            "one voice by itself doesn't sound the same as one of eight"
        );
    }
}

fn a_control_that_moves_by_itself_has_a_depth(def: &Def) {
    let heard = play(&base(def), 2.0);
    let moves = heard
        .control
        .iter()
        .any(|x| (x - heard.control[0]).abs() > 1e-3);
    assert!(
        !moves || def.setting("depth").is_some(),
        "it moves by itself, so it needs a `depth` for others to move"
    );
}
