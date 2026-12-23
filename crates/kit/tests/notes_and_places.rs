//! `clear`, `io.started`, `io.jumped`, `Turning` and random numbers mean what plan/node-files.md says.
#![allow(clippy::needless_range_loop)] // how a node is written
use kit::*;

/// Says what it's told, once for each block.
mod listener {
    use kit::*;

    node! {
        id: "listener", name: "Listener", about: "Shows what it was told.", takes: [notes], gives: Sound,
        settings: { hold: Switch = false, "Something to change."; level: Percent(0.0..100.0) = 0.0, "The same."; }
        shows: {
            started: Count(0.0..1.0), "A note began."; jumped: Count(0.0..1.0), "The place jumped."; cleared: Count(0.0..1.0), "Times cleared.";
            age: Beats(0.1..64.0), "How long since the note began."; song: Beats(0.1..64.0), "Where the song is."; held: Count(0.0..1.0), "Still down.";
        }
    }

    pub struct State<const V: usize> {
        cleared: Wide<V>,
    }

    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;

        fn new(_: SampleRate) -> Self {
            State {
                cleared: Wide::ZERO,
            }
        }

        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                let hold = if set.hold.at(i) { 1.0 } else { 0.0 };
                io.sound[i] = Stereo {
                    left: Wide::all(hold),
                    right: set.level.at(i),
                };
            }
            io.show(Shows::started, io.started.pick(1.0, 0.0));
            io.show(Shows::jumped, Wide::all(io.jumped as u8 as f32));
            io.show(Shows::cleared, self.cleared);
            io.show(Shows::age, Wide(io.age.beat.map(|x| x as f32)));
            io.show(Shows::song, Wide(io.song.beat.map(|x| x as f32)));
            io.show(Shows::held, io.note.held.pick(1.0, 0.0));
        }

        fn clear(&mut self, which: Which<V>) {
            self.cleared = which.pick(self.cleared + 1.0, self.cleared);
        }
    }
}

/// Gives its first random number that belongs to a count.
mod counted {
    use kit::*;

    node! {
        id: "counted", name: "Counted", about: "Gives a random number.", takes: [], gives: Control, settings: {}
    }

    pub struct State<const V: usize>;

    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;

        fn new(_: SampleRate) -> Self {
            State
        }

        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.control = Wide(std::array::from_fn(|v| io.random_at(v, 0)));
        }
    }
}

/// Otherwise a node that begins with one would always begin at its lowest in a test.
#[test]
fn the_first_random_number_in_a_try_is_not_at_an_end() {
    let first = Try::node("counted").play(0.1).control[0];
    assert!(first.abs() < 0.999, "{first}");
}

#[test]
fn a_note_in_a_box_has_its_own_age_and_never_jumps() {
    let heard = Try::node("listener")
        .jump_to(100.0)
        .note(60.0, 1.0)
        .play(2.0)
        .all_shown;
    assert_eq!(heard[0], [1.0, 0.0, 0.0, 0.0, 100.0, 1.0, 0.0, 0.0]);
    assert!(
        heard[1..]
            .iter()
            .all(|shown| shown[0] == 0.0 && shown[1] == 0.0),
        "it only starts once"
    );
    assert_eq!(
        (heard[749][5], heard[750][5]),
        (1.0, 0.0),
        "let go after one beat, which is 750 blocks"
    );
    // A voice used again was cleared once, before the new note.
    assert_eq!(
        Try::node("listener")
            .note(60.0, 1.0)
            .reused(0.5)
            .play(0.1)
            .shown[2],
        1.0
    );
}

#[test]
fn switches_are_exact_outside_a_box_and_change_with_the_block_inside() {
    // Beat 1.001 is sample 24,024, which is 24 into its block.
    let steps = Try::node("listener")
        .then(1.001, "hold", true)
        .then(1.001, "level", 100.0);
    let inside = steps.play(2.0);
    assert_eq!((inside.sound[23_999], inside.sound[24_000]), (0.0, 1.0));
    // A number slides from there for 5 ms, so it doesn't click: 240 samples, less what the block had already gone.
    let at = |i: usize| inside.right[i];
    assert_eq!((at(23_999), at(24_000 + 288)), (0.0, 100.0));
    assert_near(at(24_063), 100.0 * 40.0 / 240.0); // block by block, so it's right at the end of each
    let furthest =
        (1..inside.right.len()).fold(0f32, |most, i| most.max((at(i) - at(i - 1)).abs()));
    assert!(
        (0.4..0.43).contains(&furthest),
        "it went {furthest} at once"
    );
}

mod outside {
    use kit::*;

    node! {
        id: "outside", name: "Outside", about: "Never in a box.", takes: [notes], gives: Sound, runs: Once,
        settings: { hold: Switch = false, "Something to change."; }
        shows: { started: Count(0.0..1.0), "A note began."; jumped: Count(0.0..1.0), "The place jumped."; age: Beats(0.1..64.0), "The song's place."; }
    }

    pub struct State<const V: usize>;

    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;

        fn new(_: SampleRate) -> Self {
            State
        }

        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            for i in 0..BLOCK {
                io.sound[i] = Stereo::both(Wide::all(if set.hold.at(i) { 1.0 } else { 0.0 }));
            }
            io.show(Shows::started, io.started.pick(1.0, 0.0));
            io.show(Shows::jumped, Wide::all(io.jumped as u8 as f32));
            io.show(Shows::age, Wide(io.age.beat.map(|x| x as f32)));
        }
    }
}

#[test]
fn outside_a_box_the_age_is_the_songs_place_and_the_start_is_a_jump() {
    let heard = Try::node("outside")
        .jump_to(100.0)
        .then(101.001, "hold", true)
        .play(2.0);
    assert_eq!(heard.all_shown[0][..3], [1.0, 1.0, 100.0]);
    assert_eq!(heard.all_shown[1][..2], [0.0, 0.0]);
    assert_eq!((heard.sound[24_023], heard.sound[24_024]), (0.0, 1.0));
}

/// A block at this beat of the song. Each block is a quarter of a beat long, so the sums are easy.
fn at(beat: f64, jumped: bool) -> Io<'static, 1> {
    let mut io = Io::quiet();
    io.age = Clock {
        beat: [beat],
        each: 0.25 / BLOCK as f64,
    };
    io.jumped = jumped;
    io
}

#[test]
fn turning_stays_on_the_beat_and_lines_up_again_after_a_jump() {
    let mut turning = Turning::new();
    let mut turn = |beat, jumped, cycle| turning.turn(&at(beat, jumped), Wide([cycle])).0[0];
    assert_eq!(turn(0.0, true, 4.0), 0.0625);
    assert_eq!(turn(0.25, false, 4.0), 0.125);
    // Twice as fast from here, going on from where it was.
    assert_eq!(turn(0.5, false, 2.0), 0.25);
    assert_eq!(turn(0.75, false, 2.0), 0.375);
    // The song jumps to beat 9, which is halfway through a cycle of 2.
    assert_eq!(turn(9.0, true, 2.0), 0.625);
    // As exact after a million beats.
    assert_eq!(turn(1_000_001.0, true, 2.0), 0.625);
}

#[test]
fn a_turn_is_never_1() {
    let just_before = Clock {
        beat: [4.0 - 1e-12 - 0.25],
        each: 0.25 / BLOCK as f64,
    };
    assert_eq!(just_before.turn(Wide([4.0])), Wide([0.0]));
    assert_eq!(Wide([-1e-9f32, -0.25, 2.5]).fract(), Wide([0.0, 0.75, 0.5]));
}

#[test]
fn random_numbers_are_each_voices_own() {
    let mut io = Io::<3>::quiet();
    io.seed([7; 3], [1, 2, 3], SampleRate(48_000.0));
    let first = [io.random(), io.random()];
    io.seed([7; 3], [9, 2, 8], SampleRate(48_000.0));
    for _ in 0..5 {
        io.random_for(0);
    } // another voice takes some
    assert_eq!([io.random_for(1), io.random_for(1)], first.map(|x| x.0[1]));
    assert!(first[0].0.iter().all(|x| (-1.0..=1.0).contains(x)) && first[0] != first[1]);
}

#[test]
fn a_random_number_can_belong_to_a_count() {
    let mut io = Io::<3>::quiet();
    io.seed([5, 6, 7], [1, 2, 3], SampleRate(48_000.0));
    let first = [io.random(), io.random()];
    let far = [0, 1, -1, i64::MIN, 1 << 32, (1 << 32) + 1, i64::MAX];
    let given = far.map(|count| io.random_at(1, count));
    for (i, x) in given.iter().enumerate() {
        assert!(
            (-1.0..=1.0).contains(x) && !given[..i].contains(x),
            "{given:?}"
        );
    }
    // In another block it's the same, however many were asked for before. Asking takes nothing from the others.
    io.seed([5, 6, 7], [1, 2, 3], SampleRate(96_000.0));
    let mut taken = [Wide::ZERO; 2];
    for taken in &mut taken {
        assert_eq!(far.map(|count| io.random_at(1, count)), given);
        *taken = io.random();
    }
    assert_eq!(taken, first);
    io.seed([5, 6, 7], [8, 9, 10], SampleRate(48_000.0));
    assert_eq!(far.map(|count| io.random_at(1, count)), given);
    // Another node or note has its own.
    assert!((0..100).all(|count| io.random_at(0, count) != io.random_at(2, count)));

    let all: Vec<f64> = (0..10_001)
        .map(|count| io.random_at(0, count).into())
        .collect();
    let average = all.iter().sum::<f64>() / all.len() as f64;
    assert!(average.abs() < 0.03, "{average}");
    // How much one says about the next, and of two asked for at the same count, about the other. It would be a third if they
    // were the same.
    let next = all.windows(2).map(|two| two[0] * two[1]).sum::<f64>() / 10_000.0;
    let pairs = (0..5_000).map(|n| all[2 * n] * all[2 * n + 1]).sum::<f64>() / 5_000.0;
    assert!(next.abs() < 0.02 && pairs.abs() < 0.03, "{next}, {pairs}");
    let high = all.iter().filter(|x| **x > 0.9).count();
    assert!((400..600).contains(&high), "{high} of 10,001 are over 0.9");
}

#[test]
fn decibels_and_powers_are_close_enough() {
    assert_eq!(Wide([0.0f32]).from_db(), Wide([1.0]));
    for i in -240..240 {
        let x = i as f32 / 10.0;
        let cents = 1200.0 * (Wide([x]).pow2().0[0] as f64 / (x as f64).exp2()).log2();
        assert!(cents.abs() < 0.01, "2 to the {x} is {cents} cents out");
        assert!((Wide([x]).from_db().to_db().0[0] - x).abs() < 1e-3);
    }
}

/// Lets its trigger through.
mod follower {
    use kit::*;

    node! {
        id: "follower", name: "Follower", about: "Gives its trigger back.", takes: [trigger], gives: Sound, settings: {}
    }

    pub struct State<const V: usize>;

    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;

        fn new(_: SampleRate) -> Self {
            State
        }

        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            if let Some(trigger) = io.trigger {
                io.sound = *trigger;
            }
        }
    }
}

#[test]
fn a_trigger_can_have_a_rhythm() {
    let kick = |t: f64| if t % 0.5 < 0.1 { 0.8 } else { 0.0 };
    let heard = Try::node("follower").trigger_wave(kick).play(4.0).sound;
    for beat in 0..4 {
        let start = beat * 24_000; // half a second
        assert_eq!((heard[start + 100], heard[start + 12_000]), (0.8, 0.0));
    }
    let steady = Try::node("follower").trigger(0.5).play(1.0).sound;
    assert!(steady.iter().all(|x| *x == 0.5));
}

/// Gives its rate and its recording's, in thousands, and a random number.
mod rates {
    use kit::*;

    node! {
        id: "rates", name: "Rates", about: "Gives its rate back.", takes: [], gives: Sound,
        settings: { tape: Sample = (), "A recording."; }
        shows: { random: Percent(0.0..100.0), "A random number."; }
    }

    pub struct State<const V: usize>(SampleRate);

    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;

        fn new(rate: SampleRate) -> Self {
            State(rate)
        }

        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            let tape = set.tape.map_or(0.0, |tape| tape.rate);
            io.sound = [Stereo {
                left: Wide::all(self.0.0 / 1000.0),
                right: Wide::all(tape / 1000.0),
            }; BLOCK];
            let random = io.random();
            io.show(Shows::random, random);
        }
    }
}

#[test]
fn a_test_can_choose_the_sample_rate() {
    let usual = Try::node("rates").play(2.0); // one second
    assert_eq!((usual.sound[0], usual.right[0]), (48.0, 48.0));
    assert_eq!(usual.sound.len(), 48_000);
    let other = Try::node("rates").rate(96_000.0).play(2.0);
    assert_eq!((other.sound[0], other.right[0]), (96.0, 32.0)); // no two the same
    assert_eq!(other.sound.len(), 96_000);
}

#[test]
fn a_test_can_have_other_random_numbers() {
    let random = |node: &Try| node.play(1.0).all_shown;
    let node = Try::node("rates");
    assert_eq!(random(&node), random(&node));
    let other = node.random(1);
    assert_eq!(random(&other), random(&other));
    assert_ne!(random(&other), random(&node));
    assert_ne!(random(&other), random(&node.random(2)));
}

#[test]
fn noise_is_as_loud_at_every_pitch_whatever_the_rate() {
    let mut io = Io::<3>::quiet();
    let mut drawn = |rate, noise| {
        io.seed([7; 3], [1, 2, 3], SampleRate(rate));
        if noise { io.noise() } else { io.random() }
    };
    let usual = drawn(48_000.0, false);
    assert_eq!(drawn(48_000.0, true), usual); // the same number
    assert_eq!(drawn(96_000.0, false), usual); // `random` takes no notice
    // Spread over twice as many pitches, so twice the power.
    assert_eq!(drawn(96_000.0, true), usual * 2f32.sqrt());
}
