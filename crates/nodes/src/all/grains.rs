use kit::*;

node! {
    id: "grains", name: "Grains",
    about: "Plays tiny overlapping pieces of a recording, around one place in it.",
    takes: [notes],
    gives: Sound,
    settings: {
        sample:  Sample = (), "The recording.";
        place:   Percent(0.0..100.0) = 20.0, "Where in the recording the pieces come from.";
        scatter: Percent(0.0..100.0) = 10.0, "How far from there they may be, to either side.";
        size:    Ms(5.0..500.0) = 80.0, "How long each piece is.";
        level:   Level(-60.0..6.0) = -6.0, "How loud it is.";
    }
}

/// One piece of the recording.
#[derive(Clone, Copy)]
struct Piece {
    /// How far through it is, from 0 to 1.
    through: f32,
    /// Where in the recording it is now, in the recording's own samples. Nothing until it has been chosen.
    at: Option<f64>,
}

/// As a note begins: one piece is at its loudest and the other comes in, so the note is there at once.
const NEW: [Piece; 2] = [
    Piece {
        through: 0.5,
        at: None,
    },
    Piece {
        through: 0.0,
        at: None,
    },
];

/// Two pieces at a time for each voice, half a piece apart. As one fades out the other fades in by as much.
pub struct State<const V: usize> {
    rate: SampleRate,
    reader: Reader,
    pieces: [[Piece; 2]; V],
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            reader: Reader::new(),
            pieces: [NEW; V],
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let Some(audio) = set.sample else { return };
        let long = audio.sound.len() as f64;
        for i in 0..BLOCK {
            let up = io.note.pitch.at(i) - audio.root;
            let speed = (up / 12.0).pow2() * (audio.rate / self.rate.0);
            let each = 1000.0 / (set.size.at(i) * self.rate.0);
            let (place, scatter, level) = (set.place.at(i), set.scatter.at(i), set.level.at(i));
            for v in 0..V {
                let mut sum = [0.0; 2];
                for piece in &mut self.pieces[v] {
                    if piece.through >= 1.0 {
                        piece.through -= 1.0;
                        piece.at = None;
                    }
                    let at = *piece.at.get_or_insert_with(|| {
                        // This voice's own random number, so other notes never change this one.
                        let near = place.0[v] + io.random_for(v) * scatter.0[v];
                        // All of it inside the recording, or it would end in silence.
                        let last = (long - (speed.0[v] / each.0[v]) as f64).max(0.0);
                        (long * near as f64 / 100.0).clamp(0.0, last)
                    });
                    // Up for the first half and down for the second. The two always add up to 1.
                    let up = 1.0 - (piece.through * 2.0 - 1.0).abs();
                    let loud = up * up * (3.0 - 2.0 * up);
                    let [left, right] = self.reader.read(audio, at, speed.0[v]);
                    sum = [sum[0] + left * loud, sum[1] + right * loud];
                    piece.at = Some(at + speed.0[v] as f64);
                    piece.through += each.0[v];
                }
                io.sound[i].left.0[v] = sum[0] * level.0[v];
                io.sound[i].right.0[v] = sum[1] * level.0[v];
            }
        }
    }

    fn clear(&mut self, which: Which<V>) {
        for v in (0..V).filter(|v| which.0[*v]) {
            self.pieces[v] = NEW;
        }
    }
}

#[test]
fn is_silent_without_a_recording_and_plays_with_one() {
    let grains = Try::node("grains");
    assert!(grains.play(2.0).loud(0.0, 2.0) > 0.1);
    let without = grains.no_sample("sample").play(2.0);
    assert!(without.sound.iter().all(|x| *x == 0.0));
}

#[test]
fn comes_from_its_place_right_from_the_start() {
    // A recording where each sample says how far in it is.
    let ramp = Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops: None,
        sound: (0..48_000).map(|i| [i as f32 / 48_000.0; 2]).collect(),
    };
    let grains = Try::node("grains").recording(ramp).set("level", 0.0);
    let grains = grains.set("size", 5.0);
    // The two always add up to the whole, so it's at its place at every moment, and 5 ms is half a percent.
    for place in [0.0, 25.0, 90.0] {
        let heard = grains
            .set("place", place)
            .set("scatter", 0.0)
            .play(1.0)
            .sound;
        assert!(
            heard.iter().all(|x| (x - place / 100.0).abs() < 0.006),
            "at {place} %"
        );
    }
    let heard = grains
        .set("place", 50.0)
        .set("scatter", 20.0)
        .play(8.0)
        .sound;
    let [low, high] = [f32::min, f32::max].map(|f| heard.iter().copied().fold(0.5, f));
    assert!(
        (0.29..0.35).contains(&low) && (0.65..0.71).contains(&high),
        "{low} to {high}"
    );
}

#[test]
fn plays_at_the_pitch_of_the_note() {
    // One long piece after another from the same place, so between two places it's one tone.
    let grains = Try::node("grains").set("scatter", 0.0).set("size", 500.0);
    for (key, hz) in [(57.0, 220.0), (69.0, 440.0)] {
        assert_near(grains.note(key, 4.0).play(0.4).hz(0.0, 0.4) / hz, 1.0);
    }
}

#[test]
fn what_is_too_high_to_play_is_taken_out() {
    // An octave up, 15,000 Hz would be 30,000, and would come back as a wrong note.
    let high = Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops: None,
        sound: (0..48_000)
            .map(|i| [(i as f32 * 0.3125 * TAU).sin(); 2])
            .collect(),
    };
    let grains = Try::node("grains").recording(high).set("level", 0.0);
    let loud = |key| grains.note(key, 4.0).play(1.0).loud(0.0, 1.0);
    assert!(loud(57.0) > 0.4, "{}", loud(57.0));
    assert!(loud(69.0) < 0.05, "{}", loud(69.0));
}

#[test]
fn never_runs_off_the_recording() {
    // The same all through, and something else on the right.
    let steady = Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops: None,
        sound: vec![[0.5, -0.25]; 48_000].into(),
    };
    let grains = Try::node("grains").recording(steady).set("level", 0.0);
    for (place, scatter) in [(0.0, 50.0), (100.0, 0.0), (100.0, 50.0)] {
        let grains = grains.set("place", place).set("scatter", scatter);
        for key in [57.0, 64.0] {
            let heard = grains.note(key, 4.0).play(4.0);
            for (left, right) in heard.sound.iter().zip(&heard.right) {
                // At the very ends of a recording it's a little out, because beyond them there's silence.
                assert!(
                    (left - 0.5).abs() < 0.06 && (right + 0.25).abs() < 0.03,
                    "at {place} %, scattered by {scatter}: {left} and {right}"
                );
            }
        }
    }
}

#[test]
fn size_is_how_long_each_piece_is() {
    // Each sample says how far in it is, so while one piece is heard alone it goes up by one step a sample.
    let ramp = Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops: None,
        sound: (0..48_000).map(|i| [i as f32 / 48_000.0; 2]).collect(),
    };
    let grains = Try::node("grains").recording(ramp).set("level", 0.0);
    let grains = grains.set("place", 50.0).set("scatter", 40.0);
    let heard = grains.set("size", 100.0).play(4.0).sound;
    let step = |i: usize| ((heard[i + 10] - heard[i - 10]) * 48_000.0 / 20.0 - 1.0).abs();
    // A piece is 4,800 samples, and another is at its loudest every 2,400. Halfway between, one gives way to the next.
    let alone = (1..19).map(|n| step(n * 2_400)).fold(0.0, f32::max);
    let between = (1..19).map(|n| step(n * 2_400 + 1_200)).sum::<f32>() / 18.0;
    assert!(alone < 0.5 && between > 3.0, "{alone} and {between}");
}
