//! The shared rules, tried on small nodes that live only here: one that uses everything in the kit and keeps every
//! rule, and one that breaks each.
mod rules;
use kit::describe::{find, nodes};
use rules::{RULES, broken};

/// A node with the usual parts, so that each one below shows only what's special about it.
macro_rules! test_node {
    ($module:ident: { $($described:tt)* } |$me:ident, $set:ident, $io:ident| $run:block) => {
        test_node!($module: { $($described)* } |$me, $set, $io| $run, clear |which| { $me.kept.clear(which) });
    };
    ($module:ident: { $($described:tt)* } |$me:ident, $set:ident, $io:ident| $run:block, clear |$which:ident| $clear:block) => {
        mod $module {
            use kit::*;
            #[allow(unused_imports)]
            use super::*;
            node! { $($described)* }

            #[allow(dead_code)]
            pub struct State<const V: usize> {
                rate: SampleRate,
                kept: Wide<V>,
                line: Vec<Stereo<V>>,
                at: usize,
            }

            impl<const V: usize> Node<V> for State<V> {
                type Settings<'a> = Settings<'a, V>;

                fn new(rate: SampleRate) -> Self {
                    State { rate, kept: Wide::ZERO, line: vec![Stereo::SILENCE; rate.samples(1.0)], at: 0 }
                }

                #[allow(unused_variables)]
                fn run(&mut self, $set: &Settings<V>, $io: &mut Io<V>) {
                    let $me = self;
                    $run
                }

                #[allow(unused_variables)]
                fn clear(&mut self, $which: Which<V>) {
                    let $me = self;
                    $clear
                }
            }
        }
    };
}

kit::choices!(Tone: Dark, Bright);

test_node!(everything: {
    id: "everything", name: "Everything", about: "Uses all that a node can.",
    takes: [sound, trigger, notes],
    gives: Sound,
    delays: 1.0 ms,
    settings: {
        pitch: Hz(20.0..2000.0) fast = 220.0, "The pitch of its own tone.";
        level: Level(-60.0..6.0) fast = -6.0, "How loud it is.";
        rough: Percent(0.0..100.0) = 10.0, "How much noise is in it.";
        times: Count(1.0..8.0) = 2.0, "How many tones there are.";
        tone:  Choice(Tone) = Tone::Dark, "How bright the tone is.";
        half:  Switch = false, "Whether it's half as loud.";
        key:   Pitch(0.0..127.0) = 60.0, "Notes above this are louder.";
        tape:  Sample = (), "A recording to play along.";
    }
    list drums: "What plays for which notes." {
        name:   Text = "", "What it's called.";
        sample: Sample = (), "The recording.";
        lowest: Pitch(0.0..127.0) = 0.0, "The lowest note that plays it.";
        trim:   Db(-24.0..24.0) = 0.0, "Turns it up or down.";
        level:  Level(-60.0..6.0) = 0.0, "How loud it is.";
        tone:   Choice(Tone) = Tone::Dark, "How bright it is.";
        muted:  Switch = false, "Whether it's silent.";
    }
    shows: {
        phase: Percent(0.0..100.0), "How far through a cycle it is.";
    }
    test_with: { rough: 20.0, tone: Tone::Bright, half: true }
} |me, set, io| {
    for i in 0..BLOCK {
        me.kept = (me.kept + set.pitch.at(i) / me.rate.0).fract();
        let edge = match set.tone.at(i) { Tone::Dark => 1.0, Tone::Bright => 3.0 };
        let mut own = (me.kept * TAU * edge).sin() * set.times.at(i) + io.random() * set.rough.at(i) / 100.0;
        own = own * io.note.velocity * io.note.held.pick(1.0, 0.5) * io.note.number.above(set.key.at(i)).pick(2.0, 1.0);
        if let Some(tape) = set.tape {
            own += tape.sound[i][0] * 4.0;
        }
        for drum in set.drums.iter().filter(|drum| !drum.muted && drum.name == "Test") {
            let bright = if drum.tone == Tone::Bright { 2.0 } else { 1.0 };
            let loud = drum.sample.map_or(0.0, |a| a.sound[i][0]) * drum.level * (1.0 + drum.trim / 48.0) * bright;
            own += io.note.number.above(drum.lowest).pick(loud, 0.0) * 4.0;
        }
        let came_in = io.sound[i] * io.trigger.map_or(Wide::ONE, |t| t[i].loudest() * 0.5);
        let level = set.level.at(i) * if set.half.at(i) { 0.5 } else { 1.0 };
        io.sound[i] = (std::mem::replace(&mut me.line[me.at], came_in) + Stereo::both(own * 0.05)) * level;
        me.at = (me.at + 1) % me.line.len();
    }
    io.show(Shows::phase, me.kept * 100.0);
}, clear |which| {
    me.kept.clear(which);
    for x in &mut me.line {
        x.left.clear(which);
        x.right.clear(which);
    }
});

#[test]
fn a_node_that_uses_everything_keeps_every_rule() {
    let def = find("everything").unwrap();
    let wrong: Vec<_> = RULES
        .iter()
        .filter_map(|(name, rule)| Some((name, broken(*rule, def)?)))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Does nothing, or gives a tone, so that a rule has something to notice.
macro_rules! faulty {
    ($($rule:ident: $id:literal says $words:literal;)*) => { $(
        #[test]
        fn $rule() {
            let rule = RULES.iter().find(|rule| rule.0 == stringify!($rule)).unwrap().1;
            let said = broken(rule, find($id).unwrap()).expect("the rule didn't notice");
            assert!(said.contains($words), "it said: {said}");
        }
    )*

    #[test]
    fn every_rule_has_been_seen_to_notice() {
        let tried = [$(stringify!($rule)),*];
        let missing: Vec<_> = RULES.iter().map(|rule| rule.0).filter(|name| !tried.contains(name)).collect();
        assert!(missing.is_empty(), "nothing here breaks {missing:?}");
    } };
}
faulty! {
    its_description_is_right: "another_name" says "its file should be another_name.rs";
    every_setting_matters: "twins" says "kind: One and Two sound the same";
    everything_in_its_list_matters: "dull_list" says "trim in parts does nothing";
    what_can_be_moved_moves: "stuck" says "far does nothing when something moves it";
    every_input_matters: "deaf" says "it takes Notes, and that does nothing";
    what_it_shows_changes: "still_picture" says "level never changes";
    it_is_the_same_every_time: "moody" says "it wasn't the same twice";
    it_is_as_late_as_it_says: "late" says "1.00 ms late, and `delays` says 0 ms";
    a_reused_voice_is_like_a_new_one: "haunted" says "Forget that one in `clear`";
    one_note_never_changes_another: "crowd" says "one note changes how another sounds";
    one_voice_sounds_like_one_of_eight: "lonely" says "one voice by itself";
    a_control_that_moves_by_itself_has_a_depth: "restless" says "needs a `depth`";
}

kit::choices!(Kind: One, Two);

test_node!(misnamed: {
    id: "another_name", name: "Name", about: "Its file has another name.", takes: [], gives: Sound, settings: {}
} |me, set, io| {});

test_node!(twins: {
    id: "twins", name: "Twins", about: "Has two choices that are the same.", takes: [], gives: Sound,
    settings: { kind: Choice(Kind) = Kind::One, "Which."; }
} |me, set, io| { let _ = set.kind.end(); });

test_node!(dull_list: {
    id: "dull_list", name: "List", about: "Never looks at one of its values.", takes: [], gives: Sound, settings: {},
    list parts: "Its parts." { trim: Db(-24.0..24.0) = 0.0, "Never read."; }
} |me, set, io| { let _ = set.parts.iter().map(|part| part.trim); });

test_node!(stuck: {
    id: "stuck", name: "Stuck", about: "Only acts at the far end.", takes: [], gives: Sound,
    settings: { far: Percent(0.0..100.0) = 0.0, "Does something from 90."; }
} |me, set, io| { io.sound = [Stereo::both(set.far.end().above(90.0).pick(0.5, 0.0)); BLOCK]; });

test_node!(deaf: {
    id: "deaf", name: "Deaf", about: "Takes notes and ignores them.", takes: [notes], gives: Sound, settings: {}
} |me, set, io| {});

test_node!(still_picture: {
    id: "still_picture", name: "Still", about: "Never sends its number.", takes: [], gives: Sound, settings: {},
    shows: { level: Db(-60.0..0.0), "Never sent."; }
} |me, set, io| { let _ = Shows::level; });

static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
test_node!(moody: {
    id: "moody", name: "Moody", about: "Depends on something outside.", takes: [], gives: Sound, settings: {}
} |me, set, io| {
    let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    io.sound[0] = Stereo::both(Wide::all(count as f32 * 1e-6));
});

test_node!(late: {
    id: "late", name: "Late", about: "Is late and doesn't say so.", takes: [sound], gives: Sound, settings: {}
} |me, set, io| {
    for x in &mut io.sound {
        std::mem::swap(&mut me.line[me.at], x);
        me.at = (me.at + 1) % me.line.len();
    }
});

test_node!(late_with_a_trace: {
    id: "late_with_a_trace", name: "Trace", about: "Is late, but for a trace of its sound.", takes: [sound], gives: Sound, settings: {}
} |me, set, io| {
    for x in &mut io.sound {
        let dry = *x;
        std::mem::swap(&mut me.line[me.at], x);
        me.at = (me.at + 1) % me.line.len();
        *x = Stereo { left: x.left + dry.left * 0.001, right: x.right + dry.right * 0.001 };
    }
});

test_node!(haunted: {
    id: "haunted", name: "Haunted", about: "Remembers the last note.", takes: [notes], gives: Sound, settings: {}
} |me, set, io| {
    me.kept = me.kept.max(io.note.number / 127.0);
    io.sound = [Stereo::both(me.kept); BLOCK];
}, clear |which| {});

test_node!(crowd: {
    id: "crowd", name: "Crowd", about: "Uses the first note for all.", takes: [notes], gives: Sound, settings: {}
} |me, set, io| { io.sound = [Stereo::both(io.note.held.pick(0.5, 0.0) * io.note.held.0[0] as u8 as f32); BLOCK]; });

// Caught only if another note is loud while the one that's heard is quiet.
test_node!(one_gate: {
    id: "one_gate", name: "One gate", about: "Any loud note lets every note through.", takes: [sound, notes], gives: Sound, settings: {}
} |me, set, io| {
    for x in &mut io.sound {
        *x = *x * if x.loudest().above(0.02).any() { 1.0 } else { 0.0 };
    }
});

test_node!(lonely: {
    id: "lonely", name: "Lonely", about: "Counts its voices.", takes: [], gives: Sound, settings: {}
} |me, set, io| { io.sound = [Stereo::both(Wide::all(0.1 * V as f32)); BLOCK]; });

test_node!(restless: {
    id: "restless", name: "Restless", about: "Moves with no depth.", takes: [], gives: Control, settings: {}
} |me, set, io| { io.control = io.song.turn(Wide::ONE); });

// More ways to break some of the same rules.
test_node!(ends_all: {
    id: "ends_all", name: "Ends all", about: "One note's end ends every note.", takes: [notes], gives: Sound, settings: {}
} |me, set, io| {
    me.kept += 1.0;
    if me.kept.above(300.0).any() { io.finished = Which::ALL; }
});

test_node!(over_already: {
    id: "over_already", name: "Over", about: "Remembers that the last note ended.", takes: [notes], gives: Sound, settings: {}
} |me, set, io| {
    me.kept += 1.0;
    me.line[0].left = me.kept.above(1480.0).pick(1.0, me.line[0].left); // just under a second
    io.finished = me.line[0].left.above(0.0);
});

test_node!(first_meter: {
    id: "first_meter", name: "Meter", about: "Always shows the first note.", takes: [notes], gives: Sound, settings: {},
    shows: { key: Pitch(0.0..127.0), "Which note it is."; }
} |me, set, io| { io.show(Shows::key, Wide::all(io.note.number.0[0])); });

test_node!(not_fast: {
    id: "not_fast", name: "Not fast", about: "Reads a fast setting once.", takes: [], gives: Sound,
    settings: { push: Percent(0.0..100.0) fast = 0.0, "How far."; }
} |me, set, io| { io.sound = [Stereo::both(set.push.end() / 100.0); BLOCK]; });

test_node!(not_fast_either: {
    id: "not_fast_either", name: "Not fast", about: "Reads a fast setting once, first.", takes: [], gives: Sound,
    settings: { push: Percent(0.0..100.0) fast = 0.0, "How far."; }
} |me, set, io| { io.sound = [Stereo::both(set.push.at(0) / 100.0); BLOCK]; });

test_node!(second_box: {
    id: "second_box", name: "Box", about: "Says it holds nodes, so the other rules pass it by.", takes: [], gives: Sound,
    holds_nodes: true,
    settings: { idle: Switch = false, "Does nothing."; }
} |me, set, io| {});

#[test]
fn other_ways_to_break_a_rule_are_noticed_too() {
    for (rule, id, words) in [
        (
            "every_setting_matters",
            "second_box",
            "`holds_nodes` is only for the Notes box",
        ),
        ("one_note_never_changes_another", "ends_all", "when it ends"),
        (
            "it_is_as_late_as_it_says",
            "late_with_a_trace",
            "1.00 ms late, and `delays` says 0 ms",
        ),
        (
            "one_note_never_changes_another",
            "one_gate",
            "how another sounds",
        ),
        (
            "a_reused_voice_is_like_a_new_one",
            "over_already",
            "ends differently",
        ),
        (
            "one_note_never_changes_another",
            "first_meter",
            "what it shows",
        ),
        (
            "what_can_be_moved_moves",
            "not_fast",
            "push is `fast`, but isn't used at every sample",
        ),
        (
            "what_can_be_moved_moves",
            "not_fast_either",
            "push is `fast`, but isn't used at every sample",
        ),
    ] {
        let rule = RULES.iter().find(|known| known.0 == rule).unwrap().1;
        let said = broken(rule, find(id).unwrap()).unwrap_or_default();
        assert!(said.contains(words), "{id}: {said}");
    }
}

// What `Try` itself stops, whichever rule is being tried.
test_node!(hoarder: {
    id: "hoarder", name: "Hoarder", about: "Reserves memory while it runs.", takes: [], gives: Sound, settings: {}
} |me, set, io| { me.line.reserve(100_000); });

test_node!(broken_number: {
    id: "broken_number", name: "Broken", about: "Divides by nothing.", takes: [], gives: Sound, settings: {}
} |me, set, io| { io.sound[3] = Stereo::both(Wide::ZERO / 0.0); });

test_node!(deafening: {
    id: "deafening", name: "Deafening", about: "Is far too loud.", takes: [], gives: Sound, settings: {}
} |me, set, io| { io.sound[3].right = Wide::all(20.0); });

test_node!(astray: {
    id: "astray", name: "Astray", about: "Sets the wrong thing.", takes: [], gives: Control(fast), settings: {}
} |me, set, io| { io.control = Wide::ONE; });

#[test]
fn what_no_node_may_do_is_noticed_by_any_rule() {
    let same = RULES
        .iter()
        .find(|rule| rule.0 == "it_is_the_same_every_time")
        .unwrap()
        .1;
    for (id, words) in [
        ("hoarder", "reserves or frees memory"),
        ("broken_number", "isn't a number"),
        ("deafening", "as loud as 20"),
        ("astray", "it sets `io.controls`, not `io.control`"),
    ] {
        let said = broken(same, find(id).unwrap()).unwrap_or_default();
        assert!(said.contains(words), "{id}: {said}");
    }
    assert!(nodes().len() > 10);
}
