use kit::*;

node! {
    id: "grains", name: "Grains",
    about: "Plays tiny overlapping pieces of a recording, around one place in it. That's granular synthesis.",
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

/// Two pieces at a time for each voice, half a piece apart. One fades in as the other fades out, and together they stay
/// as strong.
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
        let long = audio.sound.len().max(1) as f64;
        for i in 0..BLOCK {
            let up = io.note.pitch.at(i) - audio.root;
            let speed = (up / 12.0).pow2() * (audio.rate / self.rate.0);
            let each = 1000.0 / (set.size.at(i) * self.rate.0);
            let (place, scatter, level) = (set.place.at(i), set.scatter.at(i), set.level.at(i));
            for v in 0..V {
                let (mut sum, speed) = ([0.0; 2], speed.0[v]);
                let mut each = each.0[v];
                for piece in &mut self.pieces[v] {
                    if piece.through >= 1.0 {
                        piece.through = piece.through.fract();
                        piece.at = None;
                    }
                    let at = *piece.at.get_or_insert_with(|| {
                        // This voice's own random number, so other notes never change this one.
                        let near = place.0[v] + io.random_for(v) * scatter.0[v];
                        // All of it inside the recording, or it would end in silence.
                        let last = (long - (speed / each) as f64).max(0.0);
                        (long * near as f64 / 100.0).clamp(0.0, last)
                    });
                    // Up for the first half and down for the second. The squares of the two always add up to 1, because
                    // two different sounds are together as strong as the sum of their squares.
                    let up = 1.0 - (piece.through * 2.0 - 1.0).abs();
                    let loud = up * (3.0 - 2.0 * up).sqrt();
                    let [left, right] = self.reader.read(audio, at, speed);
                    sum = [sum[0] + left * loud, sum[1] + right * loud];
                    piece.at = Some(at + speed as f64);
                    // One that's longer than the recording doesn't fit before the end, nor may this one once `size` or the
                    // pitch goes up. Then they both hurry.
                    let left = (long - at).max(1.0) as f32;
                    each = each.max(speed * (1.0 - piece.through) / left);
                }
                for piece in &mut self.pieces[v] {
                    piece.through += each;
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

/// A recording where each sample on the left says how far in it is, and the right is always 1.
#[cfg(test)]
fn ramp() -> Audio {
    Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops: None,
        sound: (0..48_000).map(|i| [i as f32 / 48_000.0, 1.0]).collect(),
    }
}

/// How far into the ramp it is at every moment: between its two pieces, nearer to the louder one.
#[cfg(test)]
fn places(heard: &Heard) -> Vec<f32> {
    let both = heard.sound.iter().zip(&heard.right);
    both.map(|(left, right)| left / right).collect()
}

#[test]
fn comes_from_its_place_right_from_the_start() {
    let grains = Try::node("grains").recording(ramp()).set("level", 0.0);
    let grains = grains.set("size", 5.0);
    // 5 ms is half a percent.
    for place in [0.0, 25.0, 90.0] {
        let heard = grains.set("place", place).set("scatter", 0.0).play(1.0);
        assert!(
            places(&heard)
                .iter()
                .all(|x| (x - place / 100.0).abs() < 0.006),
            "at {place} %"
        );
    }
    let heard = places(&grains.set("place", 50.0).set("scatter", 20.0).play(8.0));
    let [low, high] = [f32::min, f32::max].map(|f| heard.iter().copied().fold(0.5, f));
    assert!(
        (0.29..0.35).contains(&low) && (0.65..0.71).contains(&high),
        "{low} to {high}"
    );
    // And everywhere in between: a fifth of the way at a time, at the moments when one piece is alone.
    let mut fifths = [0; 5];
    for place in heard.iter().step_by(120) {
        fifths[((place - 0.3) / 0.08).clamp(0.0, 4.0) as usize] += 1;
    }
    assert!(fifths.iter().all(|n| *n > 200), "{fifths:?} of 1,600");
}

#[test]
fn plays_at_the_pitch_of_the_note() {
    // Each sample on the left goes on by as much as the speed, also between two samples of the recording. This one is a C4,
    // and it plays up to where the first piece ends.
    let mut other = ramp();
    other.root = 60.0;
    let slow = Try::node("grains").recording(other).set("scatter", 0.0);
    let slow = slow.set("size", 500.0).note(43.7, 4.0).play(0.5);
    let places = places(&slow);
    // By now the second piece is alone, from the same place, a quarter of a second in.
    let went = (places[11_999] - places[0]) * 48_000.0 / 11_999.0;
    assert_near(went, 2f32.powf((43.7 - 60.0) / 12.0));
    let uneven = places.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs());
    let uneven = uneven.fold(0.0, f32::max) * 48_000.0;
    assert!(
        uneven < 0.1,
        "a step differs from the one before by {uneven} samples"
    );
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
    let short = Audio {
        sound: steady.sound[..4_800].into(),
        ..steady.clone()
    };
    let grains = Try::node("grains").recording(steady).set("level", 0.0);
    // Pieces that become longer, by their size or by a glide, and a recording that's shorter than a piece.
    let end = grains.set("place", 100.0);
    let grows = end.set("size", 5.0).then(1.0, "size", 500.0);
    let short = end.recording(short).set("size", 500.0);
    for grains in [
        grows.set("scatter", 0.0),
        end.set("size", 300.0).glides_from(33.0),
        short.note(57.0, 4.0),
        short.note(81.0, 4.0),
    ] {
        // The first few samples still reach back to the silence before the recording.
        let heard = &grains.play(4.0).sound[12..];
        let least = heard.iter().copied().fold(1.0, f32::min);
        assert!(least > 0.45, "{least}");
        let step = |w: &[f32]| (w[1] - w[0]).abs();
        assert!(heard.windows(2).map(step).fold(0.0, f32::max) < 0.05);
    }
    for (place, scatter) in [(0.0, 50.0), (100.0, 0.0), (100.0, 50.0)] {
        let grains = grains.set("place", place).set("scatter", scatter);
        for key in [57.0, 64.0] {
            let heard = grains.note(key, 4.0).play(4.0);
            for (left, right) in heard.sound.iter().zip(&heard.right) {
                // Two that are the same add up to more, by the root of 2 at most. At the very ends of a recording it's a
                // little out, because beyond them there's silence.
                assert!(
                    (0.45..0.76).contains(left) && (left + 2.0 * right).abs() < 1e-3,
                    "at {place} %, scattered by {scatter}: {left} and {right}"
                );
            }
        }
    }
}

#[test]
fn size_is_how_long_each_piece_is() {
    // The right of this recording is always 1, so it says how much there is of the two pieces together.
    let grains = Try::node("grains").recording(ramp()).set("level", 0.0);
    let heard = grains.set("size", 100.0).play(4.0).right;
    // A piece is 4,800 samples, and another is alone at its loudest every 2,400. Halfway between they're equally loud.
    for n in 1..19 {
        assert_near(heard[n * 2_400], 1.0);
        assert_near(heard[n * 2_400 + 1_200], 2f32.sqrt());
    }
}

#[test]
fn is_as_strong_between_two_pieces_as_in_one() {
    // Noise, so two pieces are never alike.
    let noise = |i: u32| kit::engine::mix(5, i) as f32 / u32::MAX as f32 * 2.0 - 1.0;
    let noise = Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops: None,
        sound: (0..96_000).map(|i| [noise(i); 2]).collect(),
    };
    let grains = Try::node("grains").recording(noise).set("scatter", 30.0);
    let heard = grains.set("place", 50.0).note(57.0, 40.0).play(40.0).sound;
    // A piece is 3,840 samples, and another is at its loudest every 1,920.
    let mut strong = [0f32; 8];
    for half in heard.chunks_exact(1_920) {
        for (strong, part) in strong.iter_mut().zip(half.chunks_exact(240)) {
            *strong += part.iter().map(|x| x * x).sum::<f32>();
        }
    }
    let [least, most] = [f32::min, f32::max].map(|f| strong.into_iter().reduce(f).unwrap());
    assert!(most / least < 1.12, "{strong:?}"); // half a dB; it was 3 when the shares themselves added up to 1
}
