//! The shared rules, tried on small nodes that live only here: one that uses everything in the kit and keeps every
//! rule, and one that breaks each.
mod rules;
use kit::describe::{find, nodes};
use rules::{RULES, broken};

/// So that `Try` notices a node that reserves memory while it runs.
#[global_allocator]
static MEMORY: kit::CountMemory = kit::CountMemory;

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
                room: Vec<Stereo<V>>,
                at: usize,
            }

            impl<const V: usize> Node<V> for State<V> {
                type Settings<'a> = Settings<'a, V>;

                fn new(rate: SampleRate) -> Self {
                    State { rate, kept: Wide::ZERO, line: vec![Stereo::SILENCE; rate.samples(1.0)], room: vec![Stereo::SILENCE; rate.samples(50.0) * 4], at: 0 }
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
        let mut own = (me.kept * TAU * edge).sin() * set.times.at(i) + io.noise() * set.rough.at(i) / 100.0;
        own = own * io.note.velocity * io.note.held.pick(1.0, 0.5) * io.note.number.above(set.key.at(i)).pick(2.0, 1.0);
        if let Some(tape) = set.tape {
            own += self::tape(io, i, tape, me.rate.0) * 4.0;
        }
        for drum in set.drums.iter().filter(|drum| !drum.muted && drum.name == "Test") {
            let bright = if drum.tone == Tone::Bright { 2.0 } else { 1.0 };
            let loud = drum.sample.map_or(Wide::ZERO, |sample| self::tape(io, i, sample, me.rate.0)) * drum.level * (1.0 + drum.trim / 48.0) * bright;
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
    every_entry_in_its_list_matters: "first_only" says "with three entries in parts, the second does nothing";
    it_sounds_the_same_at_another_rate: "filters_at_48k" says "it sounds different at another sample rate";
}

kit::choices!(Kind: One, Two);
kit::choices!(Side: Low, High);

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

// Unlike `deaf` it can be heard. Whenever its note starts, it starts: so only hearing it outside a Notes box, where it's
// running before the note, shows that it takes no notice.
test_node!(drone: {
    id: "drone", name: "Drone", about: "Sounds all the time and ignores its notes.", takes: [notes], gives: Sound, settings: {}
} |me, set, io| {
    for x in &mut io.sound {
        me.kept = (me.kept + 220.0 / me.rate.0).fract();
        *x = Stereo::both((me.kept * TAU).sin() * 0.5);
    }
});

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

test_node!(first_only: {
    id: "first_only", name: "First", about: "Looks only at the first entry.", takes: [], gives: Sound, settings: {},
    list parts: "Its parts." { level: Percent(0.0..100.0) = 50.0, "How loud it is."; }
} |me, set, io| { io.sound = [Stereo::both(Wide::all(set.parts.iter().next().map_or(0.0, |part| part.level / 100.0))); BLOCK]; });

/// The same node twice: one that works everything out from the rate it's given, and one with 48,000 written into it.
macro_rules! right_and_wrong {
    ($right:ident $right_id:literal, $wrong:ident $wrong_id:literal: { $($rest:tt)* } |$me:ident, $set:ident, $io:ident, $rate:ident| $run:block) => {
        test_node!($right: { id: $right_id, name: "Right", about: "Goes by the rate it's given.", $($rest)* } |$me, $set, $io| {
            let $rate = $me.rate;
            $run
        });
        test_node!($wrong: { id: $wrong_id, name: "Wrong", about: "Has a rate written into it.", $($rest)* } |$me, $set, $io| {
            let $rate = SampleRate(48_000.0);
            $run
        });
    };
}

test_node!(last_only: {
    id: "last_only", name: "Last", about: "Looks only at the last entry.", takes: [], gives: Sound, settings: {},
    list parts: "Its parts." { level: Percent(0.0..100.0) = 50.0, "How loud it is."; }
} |me, set, io| { io.sound = [Stereo::both(Wide::all(set.parts.iter().last().map_or(0.0, |part| part.level / 100.0))); BLOCK]; });

right_and_wrong!(filters "filters", filters_at_48k "filters_at_48k": {
    takes: [sound], gives: Sound,
    settings: { cutoff: Hz(20.0..20000.0) = 1000.0, "What's higher than this is taken away."; }
} |me, set, io, rate| {
    for i in 0..BLOCK {
        let g = (set.cutoff.at(i) / rate.0).min(0.49).map(|x| (x * PI).tan());
        let [a, b] = [me.line[0], me.line[1]];
        io.sound[i] = io.sound[i].each(|side, x| {
            let [a, b] = [[a.left, a.right][side], [b.left, b.right][side]];
            let high = (x - (g + 1.4) * a - b) * (1.0 / (g * (g + 1.4) + 1.0));
            let band = g * high + a;
            let low = g * band + b;
            let keep = |line: &mut Stereo<V>, x| if side == 0 { line.left = x } else { line.right = x };
            keep(&mut me.line[0], g * high + band);
            keep(&mut me.line[1], g * band + low);
            low
        });
    }
});

right_and_wrong!(counts_time "counts_time", counts_time_at_48k "counts_time_at_48k": {
    takes: [sound], gives: Sound,
    settings: { long: Ms(5.0..2000.0) = 100.0, "How long it lets the sound through."; }
} |me, set, io, rate| {
    for x in &mut io.sound {
        me.kept += 1.0;
        *x = *x * me.kept.below(set.long.end() * rate.0 / 1000.0).pick(1.0, 0.0);
    }
});

right_and_wrong!(sings "sings", sings_at_48k "sings_at_48k": {
    takes: [notes], gives: Sound, settings: {}
} |me, set, io, rate| {
    for i in 0..BLOCK {
        me.kept = (me.kept + io.note.pitch.at(i).map(|key| 440.0 * ((key - 69.0) / 12.0).exp2()) / rate.0).fract();
        io.sound[i] = Stereo::both((me.kept * 2.0 - 1.0) * io.note.held.pick(0.3, 0.0));
    }
});

right_and_wrong!(hisses "hisses", hisses_at_48k "hisses_at_48k": {
    takes: [notes], gives: Sound,
    settings: { fall: Ms(5.0..2000.0) = 100.0, "How quickly the noise dies away."; }
} |me, set, io, rate| {
    let fall = rate.glide(set.fall.end());
    me.kept = io.started.pick(1.0, me.kept);
    for i in 0..BLOCK {
        me.kept = me.kept - me.kept * fall;
        io.sound[i] = Stereo::both(io.noise() * me.kept);
    }
});

right_and_wrong!(rises "rises", rises_at_48k "rises_at_48k": {
    takes: [notes], gives: Control(fast),
    settings: { rise: Ms(5.0..2000.0) = 100.0, "How long it takes to rise."; }
} |me, set, io, rate| {
    for x in &mut io.controls {
        me.kept = (me.kept + 1000.0 / (set.rise.end() * rate.0)).min(1.0);
        *x = me.kept;
    }
});

right_and_wrong!(watches "watches", watches_at_48k "watches_at_48k": {
    takes: [sound], gives: Sound, settings: {},
    shows: { heard: Percent(0.0..100.0), "How loud it's been."; }
} |me, set, io, rate| {
    let speed = rate.glide(Wide::all(150.0));
    for x in &io.sound {
        me.kept = me.kept + (x.loudest() * 200.0 - me.kept) * speed;
    }
    io.show(Shows::heard, me.kept);
});

right_and_wrong!(gives_up "gives_up", gives_up_at_48k "gives_up_at_48k": {
    takes: [notes], gives: Sound, settings: {}
} |me, set, io, rate| {
    me.kept += BLOCK as f32;
    io.finished = me.kept.above(rate.0 * 0.3);
});

right_and_wrong!(rings "rings", rings_at_48k "rings_at_48k": {
    takes: [sound], gives: Sound, settings: {}
} |me, set, io, rate| {
    // Four echoes that feed each other, as in a small room.
    let long = [29.7, 37.1, 41.1, 43.7].map(|ms| rate.samples(ms));
    for x in &mut io.sound {
        let mut all = Stereo::SILENCE;
        for (i, long) in long.into_iter().enumerate() {
            let from = me.at * 4 + i;
            let late = me.room[(from + me.room.len() - long * 4) % me.room.len()];
            me.room[from] = *x * 0.25 + late * 0.8;
            all = all + late;
        }
        me.at = (me.at + 1) % (me.room.len() / 4);
        *x = *x * 0.5 + all * 0.25;
    }
});

/// Plays the recording from the start of the note.
fn tape<const V: usize>(io: &kit::Io<V>, i: usize, tape: &kit::Audio, rate: f32) -> kit::Wide<V> {
    kit::Wide(io.age.beat.map(|beat| {
        let sample = (beat / io.age.each).round() + i as f64;
        let place = sample * (tape.rate / rate) as f64;
        tape.sound.get(place as usize).map_or(0.0, |x| x[0])
    }))
}

right_and_wrong!(plays "plays", plays_at_48k "plays_at_48k": {
    takes: [notes], gives: Sound, settings: { sound: Sample = (), "What it plays."; }
} |me, set, io, rate| {
    let Some(sound) = set.sound else { return };
    for i in 0..BLOCK {
        io.sound[i] = Stereo::both(tape(io, i, sound, rate.0));
    }
    // It ends just when the test does.
    let samples = io.age.beat.map(|beat| (beat / io.age.each) as f32 + BLOCK as f32);
    io.finished = Wide(samples).above(rate.0 * sound.sound.len() as f32 / sound.rate - 1.0);
});

test_node!(plays_a_48k_recording: {
    id: "plays_a_48k_recording", name: "Tape", about: "Takes every recording to be at 48,000.", takes: [notes], gives: Sound,
    settings: { sound: Sample = (), "What it plays."; }
} |me, set, io| {
    let Some(sound) = set.sound else { return };
    for i in 0..BLOCK {
        io.sound[i] = Stereo::both(tape(io, i, sound, me.rate.0 * sound.rate / 48_000.0));
    }
});

test_node!(fades_by_the_sample: {
    id: "fades_by_the_sample", name: "Fade", about: "A little less at every sample, whatever the rate.", takes: [sound], gives: Sound,
    settings: { shut: Switch = false, "Whether it's silent."; }
} |me, set, io| {
    for i in 0..BLOCK {
        let to = if set.shut.at(i) { 1.0 } else { 0.0 };
        me.kept = me.kept + (to - me.kept) * 0.004; // 5 ms at 48,000
        io.sound[i] = io.sound[i] * (1.0 - me.kept);
    }
});

right_and_wrong!(turns_down "turns_down", turns_down_at_48k "turns_down_at_48k": {
    takes: [sound], gives: Sound, settings: {}
} |me, set, io, rate| {
    // A compressor's attack: loud sound comes through for 10 ms, and is then turned down to half.
    let speed = rate.glide(Wide::all(10.0));
    for x in &mut io.sound {
        me.kept = me.kept + (x.loudest().above(0.02).pick(0.5, 0.0) - me.kept) * speed;
        *x = *x * (1.0 - me.kept);
    }
});

right_and_wrong!(crushes "crushes", crushes_at_48k "crushes_at_48k": {
    takes: [sound], gives: Sound,
    settings: { rate: Hz(200.0..20000.0) = 4000.0, "How often it listens."; }
} |me, set, io, rate| {
    for i in 0..BLOCK {
        me.kept += set.rate.at(i) / rate.0;
        let due = me.kept.above(0.9999999);
        me.kept = me.kept.fract();
        let held = me.line[0];
        me.line[0] = Stereo { left: due.pick(io.sound[i].left, held.left), right: due.pick(io.sound[i].right, held.right) };
        io.sound[i] = me.line[0];
    }
});

/// A hi-hat: noise with its highest part taken away, which dies away. `kept` is the last of the noise, and `loud` how
/// loud it is now.
fn hat<const V: usize>(
    [kept, loud]: [&mut kit::Wide<V>; 2],
    io: &mut kit::Io<V>,
    [cutoff, fall]: [kit::Wide<V>; 2],
    rate: kit::SampleRate,
    noise: fn(&mut kit::Io<V>) -> kit::Wide<V>,
) {
    let through = rate.glide(cutoff.map(|hz| 1000.0 / (kit::TAU * hz)));
    let fall = rate.glide(fall);
    *loud = io.started.pick(1.0, *loud);
    for i in 0..kit::BLOCK {
        *kept = *kept + (noise(io) - *kept) * through;
        *loud = *loud - *loud * fall;
        io.sound[i] = kit::Stereo::both(*kept * *loud);
    }
}

right_and_wrong!(long_hat "long_hat", long_hat_at_48k "long_hat_at_48k": {
    takes: [notes], gives: Sound,
    settings: {
        cutoff: Hz(200.0..16000.0) = 3000.0, "What's higher than this is taken away.";
        fall: Ms(5.0..500.0) = 80.0, "How quickly it dies away.";
    }
} |me, set, io, rate| {
    hat([&mut me.kept, &mut me.line[0].left], io, [set.cutoff.end(), set.fall.end()], rate, |io| io.noise());
});

right_and_wrong!(short_hat "short_hat", short_hat_at_48k "short_hat_at_48k": {
    takes: [notes], gives: Sound,
    settings: {
        cutoff: Hz(200.0..16000.0) = 6000.0, "What's higher than this is taken away.";
        fall: Ms(5.0..500.0) = 40.0, "How quickly it dies away.";
    }
} |me, set, io, rate| {
    hat([&mut me.kept, &mut me.line[0].left], io, [set.cutoff.end(), set.fall.end()], rate, |io| io.noise());
});

test_node!(quieter_hat: {
    id: "quieter_hat", name: "Hat", about: "Makes its noise with `io.random()`, so it's quieter at a higher rate.", takes: [notes], gives: Sound,
    settings: {
        cutoff: Hz(200.0..16000.0) = 6000.0, "What's higher than this is taken away.";
        fall: Ms(5.0..500.0) = 40.0, "How quickly it dies away.";
    }
} |me, set, io| {
    hat([&mut me.kept, &mut me.line[0].left], io, [set.cutoff.end(), set.fall.end()], me.rate, |io| io.random());
});

// A tone and noise together, so only part of it is noise.
right_and_wrong!(snare "snare", snare_at_48k "snare_at_48k": {
    takes: [notes], gives: Sound,
    settings: { fall: Ms(5.0..500.0) = 80.0, "How quickly it dies away."; }
} |me, set, io, rate| {
    let fall = rate.glide(set.fall.end());
    let through = rate.glide(Wide::all(0.04));
    me.line[1].left = io.started.pick(1.0, me.line[1].left);
    for i in 0..BLOCK {
        me.kept = me.kept + (io.noise() - me.kept) * through;
        me.line[1].left = me.line[1].left - me.line[1].left * fall;
        me.line[2].left = (me.line[2].left + 190.0 / rate.0).fract();
        io.sound[i] = Stereo::both(((me.line[2].left * TAU).sin() * 0.3 + me.kept) * me.line[1].left);
    }
});

right_and_wrong!(glides "glides", glides_at_48k "glides_at_48k": {
    takes: [], gives: Control,
    settings: {
        to: Percent(0.0..100.0) = 50.0, "Where it goes.";
        slow: Ms(5.0..1000.0) = 100.0, "How slowly it gets there.";
    }
} |me, set, io, rate| {
    let block = SampleRate(rate.0 / BLOCK as f32);
    me.kept = me.kept + (set.to.end() / 100.0 - me.kept) * block.glide(set.slow.end());
    io.control = me.kept;
});

test_node!(fades_in_240_samples: {
    id: "fades_in_240_samples", name: "Fade", about: "Takes 240 samples to shut, whatever the rate.", takes: [sound], gives: Sound,
    settings: { shut: Switch = false, "Whether it's silent."; }
} |me, set, io| {
    for i in 0..BLOCK {
        let by = if set.shut.at(i) { 1.0 } else { -1.0 };
        me.kept = (me.kept + by / 240.0).max(0.0).min(1.0);
        io.sound[i] = io.sound[i] * (1.0 - me.kept);
    }
});

// Plays the first entry whose lowest note is under the one that's played, as a sampler does.
test_node!(picks: {
    id: "picks", name: "Picks", about: "Plays one entry, chosen by the note.", takes: [notes], gives: Sound, settings: {},
    list parts: "Its parts." {
        lowest: Pitch(0.0..127.0) = 0.0, "The lowest note that plays it.";
        level: Percent(0.0..100.0) = 50.0, "How loud it is.";
    }
} |me, set, io| {
    let level = io.note.number.map(|note| set.parts.iter().find(|part| part.lowest <= note).map_or(0.0, |part| part.level));
    io.sound = [Stereo::both(level / 100.0); BLOCK];
});

#[test]
fn a_node_that_goes_by_its_rate_is_left_alone() {
    let ids = [
        "filters",
        "counts_time",
        "sings",
        "hisses",
        "rises",
        "watches",
        "gives_up",
        "rings",
        "plays",
        "turns_down",
        "crushes",
        "long_hat",
        "short_hat",
        "snare",
        "glides",
    ];
    for (rule, id) in ids
        .map(|id| ("it_sounds_the_same_at_another_rate", id))
        .into_iter()
        .chain([("every_entry_in_its_list_matters", "picks")])
    {
        let rule = RULES.iter().find(|known| known.0 == rule).unwrap().1;
        assert_eq!(broken(rule, find(id).unwrap()), None, "{id}");
    }
}

#[test]
fn every_way_to_have_a_rate_written_in_is_noticed() {
    let rule = RULES
        .iter()
        .find(|rule| rule.0 == "it_sounds_the_same_at_another_rate")
        .unwrap()
        .1;
    for (id, words) in [
        ("counts_time_at_48k", "quieter"),
        ("sings_at_48k", "quieter around 125 Hz"),
        ("hisses_at_48k", "quieter"),
        ("rises_at_48k", "it gives"),
        ("watches_at_48k", "heard is"),
        ("gives_up_at_48k", "finished after 0.15 s, not after 0.30 s"),
        ("rings_at_48k", "Hz"),
        ("plays_at_48k", "finished after 0.50 s, not after 1.00 s"),
        ("plays_a_48k_recording", "Hz"),
        ("turns_down_at_48k", "quieter"),
        ("crushes_at_48k", "Hz"),
        ("long_hat_at_48k", "quieter"),
        ("short_hat_at_48k", "quieter"),
        ("quieter_hat", "For noise that's heard, use `io.noise()`"),
        ("snare_at_48k", "quieter"),
        ("glides_at_48k", "it gives"),
        ("fades_in_240_samples", "when shut goes from off to on"),
        ("fades_by_the_sample", "when shut goes from off to on"),
    ] {
        let said = broken(rule, find(id).unwrap()).unwrap_or_default();
        assert!(
            said.contains("it sounds different at another sample rate"),
            "{id}: {said}"
        );
        assert!(said.contains(words), "{id}: {said}");
    }
}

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
            "every_entry_in_its_list_matters",
            "last_only",
            "with three entries in parts, the first does nothing",
        ),
        (
            "every_setting_matters",
            "second_box",
            "`holds_nodes` is only for the Notes box",
        ),
        (
            "every_input_matters",
            "drone",
            "it takes Notes, and that does nothing",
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

#[test]
fn a_node_that_is_late_on_purpose_keeps_its_promise() {
    let known = RULES
        .iter()
        .find(|rule| rule.0 == "it_is_as_late_as_it_says");
    let said = |id| broken(known.unwrap().1, find(id).unwrap());
    assert_eq!(said("echoes"), None);
    let leaks = said("leaks").unwrap_or_default();
    assert!(leaks.contains("some leaves after 0.00 ms"), "{leaks}");
    let early = said("sometimes_early").unwrap_or_default();
    assert!(
        early.contains("some leaves after 0.50 ms with time at its lowest"),
        "{early}"
    );
}

test_node!(echoes: {
    id: "echoes", name: "Echoes", about: "Is late on purpose.", takes: [sound], gives: Sound, late_on_purpose: true, settings: {}
} |me, set, io| {
    for x in &mut io.sound {
        std::mem::swap(&mut me.line[me.at], x);
        me.at = (me.at + 1) % me.line.len();
    }
});

test_node!(leaks: {
    id: "leaks", name: "Leaks", about: "Lets a little through at once.", takes: [sound], gives: Sound, late_on_purpose: true, settings: {}
} |me, set, io| {
    for x in &mut io.sound {
        let dry = *x;
        std::mem::swap(&mut me.line[me.at], x);
        me.at = (me.at + 1) % me.line.len();
        *x = *x + dry * 0.001;
    }
});

test_node!(sometimes_early: {
    id: "sometimes_early", name: "Early", about: "Can be set to less than 1 ms.", takes: [sound], gives: Sound, late_on_purpose: true,
    settings: { time: Ms(0.5..20.0) = 5.0, "How much later the sound comes."; }
} |me, set, io| {
    let long = me.room.len();
    let ago = me.rate.samples(set.time.end().0[0]);
    for x in &mut io.sound {
        me.room[me.at] = *x;
        *x = me.room[(me.at + long - ago) % long];
        me.at = (me.at + 1) % long;
    }
});

/// The rules that try a node in use, when something does nothing without.
const IN_USE: [&str; 3] = [
    "every_setting_matters",
    "what_can_be_moved_moves",
    "every_input_matters",
];

#[test]
fn what_only_counts_in_use_is_left_alone() {
    for id in ["with_two", "listens", "smooths", "by_its_note"] {
        for (name, rule) in RULES.iter().filter(|rule| IN_USE.contains(&rule.0)) {
            assert_eq!(broken(*rule, find(id).unwrap()), None, "{id}, {name}");
        }
    }
}

#[test]
fn what_does_nothing_in_use_either_is_noticed() {
    let [settings, moved, inputs] = IN_USE;
    for (rule, id, words) in [
        (settings, "idle", "far does nothing"),
        (settings, "idle_switch", "half: off and on sound the same"),
        (
            settings,
            "with_two_unsaid",
            "many only does something with Two, and its help doesn't say so",
        ),
        (
            moved,
            "with_two_unsaid",
            "many only does something with Two, and its help doesn't say so",
        ),
        (
            settings,
            "by_its_note_unsaid",
            "follow only does something in a Notes box, and its help doesn't say so",
        ),
        (
            moved,
            "with_two_slowly",
            "many is `fast`, but isn't used at every sample",
        ),
        (
            moved,
            "with_one_slowly",
            "many is `fast`, but isn't used at every sample",
        ),
        (
            settings,
            "with_two_of_three",
            "many only does something with Two, and its help doesn't say so",
        ),
        (
            inputs,
            "deaf_to_its_trigger",
            "it takes Trigger, and that does nothing",
        ),
    ] {
        let rule = RULES.iter().find(|known| known.0 == rule).unwrap().1;
        let said = broken(rule, find(id).unwrap()).unwrap_or_default();
        assert!(said.contains(words), "{id}: {said}");
    }
}

#[test]
fn a_value_in_a_list_that_only_counts_with_a_choice_has_to_say_so() {
    let rule = RULES
        .iter()
        .find(|known| known.0 == "everything_in_its_list_matters");
    let said = |id| broken(rule.unwrap().1, find(id).unwrap());
    assert_eq!(said("list_with_two"), None);
    let words = "many in parts only does something with Two, and its help doesn't say so";
    assert_eq!(said("list_with_two_unsaid").as_deref(), Some(words));
}

macro_rules! list_with_two {
    ($module:ident $id:literal $help:literal) => {
        test_node!($module: {
            id: $id, name: "List", about: "One of its values only counts with a choice.", takes: [], gives: Sound, settings: {},
            list parts: "Its parts." {
                kind: Choice(Kind) = Kind::One, "Which.";
                many: Percent(0.0..100.0) = 50.0, $help;
            }
        } |me, set, io| {
            for part in set.parts.iter() {
                let loud = if part.kind == Kind::One { 0.2 } else { part.many / 100.0 };
                io.sound = [Stereo::both(Wide::all(loud)); BLOCK];
            }
        });
    };
}
list_with_two!(list_with_two "list_with_two" "With Two: how loud it is.");
list_with_two!(list_with_two_unsaid "list_with_two_unsaid" "How loud it is.");

/// The same node twice: one whose help says when its setting counts, and one whose help doesn't.
macro_rules! said_and_unsaid {
    ($said:ident $said_id:literal $help:literal, $unsaid:ident $unsaid_id:literal $no_help:literal: $takes:tt $setting:ident: [$($unit:tt)*] $kinds:tt |$me:ident, $set:ident, $io:ident| $run:block) => {
        said_and_unsaid!(@ $said $said_id $help: $takes $setting: [$($unit)*] $kinds |$me, $set, $io| $run);
        said_and_unsaid!(@ $unsaid $unsaid_id $no_help: $takes $setting: [$($unit)*] $kinds |$me, $set, $io| $run);
    };
    (@ $module:ident $id:literal $help:literal: $takes:tt $setting:ident: [$($unit:tt)*] { $($kinds:tt)* } |$me:ident, $set:ident, $io:ident| $run:block) => {
        test_node!($module: {
            id: $id, name: "In use", about: "Has a setting that only counts in use.", takes: $takes, gives: Sound,
            settings: { $($kinds)* $setting: $($unit)*, $help; }
        } |$me, $set, $io| $run);
    };
}

said_and_unsaid!(
    with_two "with_two" "With Two: how loud it is.",
    with_two_unsaid "with_two_unsaid" "How loud it is, from one to two times.":
    [] many: [Percent(0.0..100.0) = 50.0] { kind: Choice(Kind) = Kind::One, "Which."; } |me, set, io| {
        for i in 0..BLOCK {
            io.sound[i] = Stereo::both(match set.kind.at(i) {
                Kind::One => Wide::all(0.2),
                Kind::Two => set.many.at(i) / 100.0,
            });
        }
    }
);

said_and_unsaid!(
    by_its_note "by_its_note" "In a Notes box, high notes are louder.",
    by_its_note_unsaid "by_its_note_unsaid" "High notes are louder.":
    [sound] follow: [Switch = false] {} |me, set, io| {
        for i in 0..BLOCK {
            if set.follow.at(i) {
                io.sound[i] = io.sound[i] * (io.note.number / 60.0);
            }
        }
    }
);

test_node!(listens: {
    id: "listens", name: "Listens", about: "Gives how loud its trigger is.", takes: [trigger], gives: Control(fast),
    settings: { gain: Percent(0.0..100.0) = 50.0, "How much of it."; }
} |me, set, io| {
    for i in 0..BLOCK {
        io.controls[i] = io.trigger.map_or(Wide::ZERO, |t| t[i].loudest() * set.gain.at(i) / 100.0);
    }
});

// `lag` only counts while `level` moves.
test_node!(smooths: {
    id: "smooths", name: "Smooths", about: "Is as loud as its level, or was.", takes: [], gives: Sound,
    settings: {
        level: Percent(0.0..100.0) fast = 50.0, "How loud it is.";
        lag:   Percent(0.0..100.0) = 0.0, "How much it lags behind.";
    }
} |me, set, io| {
    if me.at == 0 {
        (me.at, me.kept) = (1, set.level.at(0));
    }
    let share = me.rate.glide(Wide::all(100.0));
    for i in 0..BLOCK {
        let level = set.level.at(i);
        me.kept = me.kept + (level - me.kept) * share;
        io.sound[i] = Stereo::both(level + (me.kept - level) * set.lag.at(i) / 100.0) * 0.01;
    }
});

test_node!(idle: {
    id: "idle", name: "Idle", about: "Never looks at one of its settings.", takes: [], gives: Sound,
    settings: {
        kind: Choice(Kind) = Kind::One, "Which.";
        far:  Percent(0.0..100.0) = 0.0, "With One or Two: nothing.";
    }
} |me, set, io| {
    let _ = set.far.end();
    io.sound = [Stereo::both(Wide::all(if set.kind.end() == Kind::One { 0.2 } else { 0.4 })); BLOCK];
});

test_node!(idle_switch: {
    id: "idle_switch", name: "Idle", about: "Never looks at its switch.", takes: [sound], gives: Sound,
    settings: { half: Switch = false, "In a Notes box, nothing."; }
} |me, set, io| { let _ = set.half.end(); });

// It works out what it is once in each block, which only its second choice lets anyone hear.
test_node!(with_two_slowly: {
    id: "with_two_slowly", name: "Slowly", about: "Looks at its setting once a block.", takes: [], gives: Sound,
    settings: {
        kind: Choice(Kind) = Kind::One, "Which.";
        many: Percent(0.0..100.0) fast = 50.0, "With Two: how loud it is.";
    }
} |me, set, io| {
    let many = if set.kind.end() == Kind::One { Wide::all(0.2) } else { set.many.at(0) / 100.0 };
    io.sound = [Stereo::both(many); BLOCK];
});

// Its first choice looks at it once a block, and the second at every sample.
test_node!(with_one_slowly: {
    id: "with_one_slowly", name: "Slowly", about: "Looks at its setting once a block, with one choice.", takes: [], gives: Sound,
    settings: {
        kind: Choice(Kind) = Kind::One, "Which.";
        many: Percent(0.0..100.0) fast = 50.0, "With Two: how loud it is.";
    }
} |me, set, io| {
    for i in 0..BLOCK {
        let at = if set.kind.at(i) == Kind::One { 0 } else { i };
        io.sound[i] = Stereo::both(set.many.at(at) / 100.0);
    }
});

// It has another choice, that has nothing to do with it. That one's name in the help is no use.
test_node!(with_two_of_three: {
    id: "with_two_of_three", name: "Two choices", about: "Has two settings that are a choice.", takes: [], gives: Sound,
    settings: {
        side: Choice(Side) = Side::Low, "Another.";
        kind: Choice(Kind) = Kind::One, "Which.";
        many: Percent(0.0..100.0) = 50.0, "How loud it is, Low or High.";
    }
} |me, set, io| {
    let side = if set.side.end() == Side::Low { 0.5 } else { 1.0 };
    let many = if set.kind.end() == Kind::One { Wide::all(0.2) } else { set.many.end() / 100.0 };
    io.sound = [Stereo::both(many * side); BLOCK];
});

test_node!(deaf_to_its_trigger: {
    id: "deaf_to_its_trigger", name: "Deaf", about: "Takes a trigger and ignores it.", takes: [trigger], gives: Sound,
    settings: { kind: Choice(Kind) = Kind::One, "Which."; }
} |me, set, io| {
    io.sound = [Stereo::both(Wide::all(if set.kind.end() == Kind::One { 0.2 } else { 0.4 })); BLOCK];
});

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
