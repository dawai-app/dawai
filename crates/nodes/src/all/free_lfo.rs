use kit::*;

choices!(Shape: Sine, Triangle, Saw, Square);

node! {
    id: "free_lfo", name: "Free LFO",
    about: "Moves a setting at a speed of its own, for vibrato, tremolo and drifting. To move in time with the song, use lfo.",
    takes: [],
    gives: Control,
    settings: {
        shape: Choice(Shape) = Shape::Sine, "The shape of each cycle.";
        speed: Hz(0.01..50.0) = 5.0, "How many cycles a second, whatever the song's tempo.";
        start: Percent(0.0..100.0) = 0.0, "How far into the cycle it begins.";
        depth: Percent(0.0..100.0) = 100.0, "How much of the movement comes through.";
    }
}

pub struct State<const V: usize> {
    /// How long a block lasts, in seconds.
    block: f64,
    /// How far through its cycle each voice is. It adds up seconds, not beats: there's no beat for it to drift from. In
    /// 64 bits it's still in its place after days.
    at: [f64; V],
    /// Whether it's inside a Notes box: only there is `clear` called.
    in_box: bool,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            block: BLOCK as f64 / f64::from(rate.0),
            at: [0.0; V],
            in_box: false,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        // From the top again when the song starts or jumps, so playing from a place always gives the same.
        if io.jumped {
            self.at = [0.0; V];
        }
        let speed = set.speed.end();
        let mut turn = Wide::ZERO;
        for v in 0..V {
            // A note the song starts partway through is where it would be by then, as `lfo` is.
            if self.in_box && io.started.0[v] {
                self.at[v] = f64::from(speed.0[v]) * io.note.since[v];
            }
            // A control says where it is at the end of its block, as `lfo` does.
            let at = self.at[v] + f64::from(speed.0[v]) * self.block;
            self.at[v] = at - at.floor();
            turn.0[v] = self.at[v] as f32;
        }
        let x = (turn + set.start.end() / 100.0).fract();
        let shape = match set.shape.end() {
            Shape::Sine => (x * TAU).sin(),
            Shape::Triangle => 1.0 - ((x + 0.25).fract() - 0.5).abs() * 4.0,
            Shape::Saw => x * 2.0 - 1.0,
            Shape::Square => x.below(0.5).pick(Wide::ONE, -Wide::ONE),
        };
        io.control = shape * set.depth.end() / 100.0;
    }

    /// A new note begins on a voice that played another one.
    fn clear(&mut self, which: Which<V>) {
        self.in_box = true;
        for v in 0..V {
            if which.0[v] {
                self.at[v] = 0.0;
            }
        }
    }
}

#[test]
fn speed_is_in_seconds_whatever_the_tempo_and_the_rate() {
    for (bpm, rate) in [(60.0, 48_000.0), (180.0, 48_000.0), (120.0, 96_000.0)] {
        let lfo = Try::node("free_lfo").bpm(bpm).rate(rate).set("speed", 7.0);
        // One second of it.
        let heard = lfo.play(bpm / 60.0).control;
        for (i, x) in heard.iter().enumerate() {
            let end = ((i / BLOCK + 1) * BLOCK) as f64 / rate;
            let want = (end * 7.0 * f64::from(TAU)).sin() as f32;
            assert!(
                (x - want).abs() < 1e-3,
                "{x}, not {want}, at sample {i}, {bpm} bpm and {rate}"
            );
        }
    }
}

/// Plays 5 Hz for so many seconds, all the way through, and looks where it has got to.
#[cfg(test)]
fn keeps_its_place_for(seconds: f64) {
    let lfo = Try::node("free_lfo").set("speed", 5.0);
    let heard = lfo.play(seconds * 2.0).control;
    // A whole number of cycles, so it's back at the start: where it's steepest, and a slip shows most. 0.01 is under a
    // five-hundredth of a cycle.
    assert_near(*heard.last().unwrap(), 0.0);
}

#[test]
fn keeps_its_place() {
    keeps_its_place_for(4.0);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn keeps_its_place_in_full() {
    keeps_its_place_for(600.0);
}

#[test]
fn shape_start_and_depth_mean_what_they_do_on_lfo() {
    for shape in 0..4 {
        // At 120 beats a minute, 4 beats are 2 seconds: half a cycle a second.
        let set = |id: &str| {
            let node = Try::node(id).set("shape", shape as f32);
            node.set("start", 30.1).set("depth", 60.0)
        };
        let free = set("free_lfo").set("speed", 0.5).play(4.5).control;
        let in_time = set("lfo").set("cycle", 4.0).play(4.5).control;
        let apart = free.iter().zip(&in_time).map(|(a, b)| (a - b).abs());
        let most = apart.fold(0f32, f32::max);
        assert!(most < 1e-3, "shape {shape}: {most} apart");
    }
}

#[test]
fn changing_speed_does_not_make_it_jump() {
    let lfo = Try::node("free_lfo").set("speed", 2.0);
    let heard = lfo.then(1.3, "speed", 7.0).play(4.0).control;
    // A whole block at 7 Hz moves a sine 0.03 at most.
    assert!(heard.windows(2).all(|w| (w[1] - w[0]).abs() < 0.035));
}

/// `Try` starts every node fresh, so this runs it as the engine would outside a Notes box: a new note comes, and later
/// the song jumps.
#[test]
fn outside_a_notes_box_a_jump_starts_it_again_and_a_note_does_not() {
    use kit::engine::Given;
    let def = kit::describe::find("free_lfo").unwrap();
    let mut lfo = (def.one)(SampleRate(48_000.0));
    let given: Vec<Given<1>> = def
        .settings
        .iter()
        .map(|s| Given::still(s.gets(Wide::all(s.start))))
        .collect();
    let mut all = vec![];
    for block in 0..80 {
        let mut io = Io::quiet();
        io.jumped = block == 0 || block == 50;
        if block == 20 {
            (io.started, io.note.since) = (Which::ALL, [1.03]);
        }
        lfo.play(&given, &[], &mut io);
        all.push(io.control.0[0]);
    }
    // A block at 5 Hz moves a sine 0.021 at most.
    assert!((all[20] - all[19]).abs() < 0.025, "the note moved it");
    assert!((all[49] - all[0]).abs() > 0.5, "it wasn't anywhere else");
    assert_eq!(all[50..80], all[0..30], "not from the top again");
}

/// Runs it as the engine does in a Notes box, where every voice is cleared before its note.
#[test]
fn partway_through_a_note_it_is_where_it_would_be() {
    use kit::engine::Given;
    let def = kit::describe::find("free_lfo").unwrap();
    let given: Vec<Given<1>> = def
        .settings
        .iter()
        .map(|s| Given::still(s.gets(Wide::all(s.start))))
        .collect();
    let first = |since: f64| {
        let mut lfo = (def.one)(SampleRate(48_000.0));
        lfo.clear_voices(Which::ALL);
        let mut io = Io::quiet();
        (io.started, io.note.since) = (Which::ALL, [since]);
        lfo.play(&given, &[], &mut io);
        io.control.0[0]
    };
    // 1.03 s at 5 Hz is 5.15 cycles, and the block at the end of it goes on from there.
    let want = ((5.15 + 5.0 * BLOCK as f64 / 48_000.0) * f64::from(TAU)).sin() as f32;
    assert_near(first(1.03), want);
    assert!((first(0.0) - want).abs() > 0.5, "since made no difference");
}
