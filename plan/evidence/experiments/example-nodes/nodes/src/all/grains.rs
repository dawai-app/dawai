use kit::*;

node! {
    id: "grains", name: "Grains",
    about: "Plays tiny overlapping pieces of a recording, around one place in it.",
    takes: [notes],
    gives: Sound,
    settings: {
        sample:  Sample = (), "The recording.";
        place:   Percent(0.0..100.0) = 20.0, "Where in the recording the pieces come from.";
        scatter: Percent(0.0..100.0) = 10.0, "How far from there they may be.";
        size:    Ms(5.0..500.0) = 80.0, "How long each piece is.";
        level:   Level(-60.0..6.0) = -6.0, "How loud it is.";
    }
}

/// Two pieces at a time for each voice, half a piece apart.
pub struct State<const V: usize> {
    rate: SampleRate,
    /// How far through its piece each one is, from 0 to 1, and where in the recording it began.
    through: [[f32; 2]; V],
    from: [[Option<f64>; 2]; V],
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State { rate, through: [[1.0, 0.5]; V], from: [[None; 2]; V] }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        io.sound = [Stereo::SILENCE; BLOCK];
        let Some(audio) = set.sample else { return };
        for v in 0..V {
            let samples = set.size.end().0[v] * self.rate.0 / 1000.0;
            for i in 0..BLOCK {
                let speed = ((io.note.pitch.at(i).0[v] - audio.root) / 12.0).exp2() * audio.rate / self.rate.0;
                for g in 0..2 {
                    self.through[v][g] += 1.0 / samples;
                    if self.through[v][g] >= 1.0 {
                        self.through[v][g] -= 1.0;
                        // This voice's own random number, so other notes never change this one.
                        let near = set.place.at(i).0[v] + io.random_for(v) * set.scatter.at(i).0[v];
                        self.from[v][g] = Some(audio.sound.len() as f64 * near.clamp(0.0, 100.0) as f64 / 100.0);
                    }
                    // The second piece waits for its turn when a note begins.
                    let Some(from) = self.from[v][g] else { continue };
                    let through = self.through[v][g];
                    let [left, right] = audio.read(from + (through * samples * speed) as f64);
                    let fade = (through * PI).sin().powi(2) * set.level.at(i).0[v];
                    io.sound[i].left.0[v] += left * fade;
                    io.sound[i].right.0[v] += right * fade;
                }
            }
        }
    }

    fn clear(&mut self, which: Which<V>) {
        for v in (0..V).filter(|v| which.0[*v]) {
            self.through[v] = [1.0, 0.5];
            self.from[v] = [None; 2];
        }
    }
}

#[test]
fn is_silent_without_a_recording_and_plays_with_one() {
    let g = Try::node("grains");
    assert!(g.play(2.0).loud(0.5, 2.0) > 0.05);
    assert_near(g.no_sample("sample").play(2.0).loud(0.0, 2.0), 0.0);
}

#[test]
fn comes_from_its_place_right_from_the_start() {
    // The test recording fades out, so near its end everything is quiet.
    let end = Try::node("grains").set("place", 90.0).set("scatter", 0.0).set("size", 500.0);
    assert!(end.play(2.0).loud(0.0, 0.2) < 0.05);
}
