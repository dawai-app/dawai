use kit::*;

node! {
    id: "sampler", name: "Sampler",
    about: "Plays recordings at the pitch of the note.",
    takes: [notes],
    gives: Sound,
    settings: {
        tune:  Semitones(-48.0..48.0) fast = 0.0, "Moves the pitch away from the note.";
        start: Percent(0.0..100.0) = 0.0, "How far into the recording each note begins.";
        level: Level(-60.0..12.0) fast = 0.0, "How loud it is.";
    }
    list samples: "Which recording plays for which notes. The first that fits a note plays it." {
        sample:  Sample = (), "The recording.";
        lowest:  Pitch(0.0..127.0) = 0.0, "The lowest note that plays it.";
        highest: Pitch(0.0..127.0) = 127.0, "The highest note that plays it.";
        follow:  Switch = true, "Whether the note changes its pitch.";
        trim:    Db(-24.0..24.0) = 0.0, "Turns this recording up or down.";
    }
}

/// What one voice plays.
#[derive(Clone, Copy)]
struct Playing {
    /// Which entry of the list.
    entry: u32,
    /// How far into the recording, in its own samples.
    at: f64,
    /// It has been round the recording's loop.
    looped: bool,
}

pub struct State<const V: usize> {
    rate: f32,
    voices: [Option<Playing>; V],
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate: rate.0,
            voices: [None; V],
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        for v in 0..V {
            if io.started.0[v] {
                // By the key that was played, because `pitch` may still be gliding there. One that isn't loaded by now
                // stays silent for this note: coming in late would be worse.
                let key = io.note.number.0[v];
                let entry = (set.samples.iter()).find(|e| e.lowest <= key && key <= e.highest);
                self.voices[v] = entry.and_then(|entry| {
                    let long = entry.sample?.sound.len() as f64;
                    Some(Playing {
                        entry: entry.id,
                        at: long * set.start.at(0).0[v] as f64 / 100.0,
                        looped: false,
                    })
                });
            }
            let playing = self.voices[v].and_then(|playing| {
                let entry = set.samples.iter().find(|e| e.id == playing.entry)?;
                Some((playing, entry.sample?, entry))
            });
            let Some((mut now, audio, entry)) = playing else {
                self.voices[v] = None;
                io.finished.0[v] = true;
                continue;
            };
            let end = audio.sound.len();
            // It goes round its loop while the note is held, and then plays on to the end.
            let held = io.note.held.0[v];
            let round = (audio.loops).filter(|(from, to)| held && from < to && *to <= end);
            let follow = entry.follow as u8 as f32;
            let trim = Wide([entry.trim]).from_db().0[0];
            for i in 0..BLOCK {
                let up = (io.note.pitch.at(i).0[v] - audio.root) * follow + set.tune.at(i).0[v];
                let speed = Wide([up / 12.0]).pow2().0[0] * audio.rate / self.rate;
                let [left, right] = match round {
                    // The last two samples lead into the loop's start, and not on to what follows it.
                    Some((from, to))
                        if now.looped || (to as f64 - 2.0..to as f64).contains(&now.at) =>
                    {
                        audio.read_round(now.at, (from, to))
                    }
                    _ => audio.read(now.at),
                };
                let level = set.level.at(i).0[v] * trim;
                io.sound[i].left.0[v] = left * level;
                io.sound[i].right.0[v] = right * level;
                let next = now.at + speed as f64;
                now.at = match round {
                    // Only when it gets there: a note may also begin after the loop.
                    Some((from, to)) if now.at < to as f64 && next >= to as f64 => {
                        now.looped = true;
                        from as f64 + (next - to as f64) % (to - from) as f64
                    }
                    _ => next,
                };
            }
            now.looped &= round.is_some();
            io.finished.0[v] = now.at >= end as f64;
            self.voices[v] = Some(now);
        }
    }

    fn clear(&mut self, which: Which<V>) {
        for v in (0..V).filter(|v| which.0[*v]) {
            self.voices[v] = None;
        }
    }
}

/// A recording to try, called an A3. Each sample is what `f` gives for its place, and the opposite on the right.
#[cfg(test)]
fn made(long: usize, loops: Option<(usize, usize)>, f: impl Fn(usize) -> f32) -> Audio {
    Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops,
        sound: (0..long).map(|i| [f(i), -f(i)]).collect(),
    }
}

#[test]
fn plays_the_right_recording_at_the_right_pitch() {
    let sampler = Try::node("sampler"); // its test recording is an A3, 220 Hz, one second long
    let hz = |sampler: Try, beats| sampler.play(beats).hz(0.0, beats);
    assert_near(hz(sampler.note(57.0, 4.0), 1.0) / 220.0, 1.0);
    assert_near(hz(sampler.note(69.0, 4.0), 0.5) / 440.0, 1.0);
    assert_near(hz(sampler.note(57.0, 4.0).rate(96_000.0), 1.0) / 220.0, 1.0);
    let kick = [("lowest", 36.0), ("highest", 36.0), ("follow", 0.0)];
    let kit = sampler.no_entries().entry(&kick);
    assert_near(hz(kit.note(36.0, 4.0), 1.0) / 220.0, 1.0);
    assert!(
        kit.note(38.0, 4.0)
            .play(1.0)
            .sound
            .iter()
            .all(|x| *x == 0.0)
    );
    // A glide changes the pitch, and never which recording it is.
    let two = kit.entry(&[("lowest", 45.0)]).note(36.0, 4.0);
    assert_near(hz(two.glides_from(50.0), 1.0) / 220.0, 1.0);
}

#[test]
fn the_first_that_fits_plays_and_trim_is_its_own() {
    let usual = Try::node("sampler");
    let two = usual
        .no_entries()
        .entry(&[("trim", -20.0)])
        .entry(&[("trim", 20.0)]);
    assert_near(
        two.play(1.0).loud(0.0, 1.0) / usual.play(1.0).loud(0.0, 1.0),
        0.1,
    );
}

#[test]
fn a_slice_plays_exactly_as_it_is_and_nothing_after_it() {
    let part = |i: usize| 0.5 + i as f32 / 4000.0;
    let sampler = Try::node("sampler").recording(made(1000, None, part));
    let heard = sampler.note(57.0, 4.0).play(1.0);
    for i in 0..1000 {
        assert_eq!([heard.sound[i], heard.right[i]], [part(i), -part(i)]);
    }
    let after = heard.sound[1000..].iter().chain(&heard.right[1000..]);
    assert!(after.copied().all(|x| x == 0.0));
    assert_eq!(heard.finished, Some(992)); // the block its last sample is in
}

#[test]
fn goes_round_its_loop_while_held_and_then_to_the_end() {
    // Ten whole cycles, one more to go round, and a tail that's nothing but 0.25.
    let tone = |i: usize| (i as f32 / 100.0 * TAU).sin();
    let looped = made(1400, Some((1000, 1100)), move |i| {
        if i < 1100 { tone(i % 100) } else { 0.25 }
    });
    let sampler = Try::node("sampler").recording(looped);
    let heard = sampler.note(57.0, 1.0).play(2.0);
    // Held for 24,000 samples: one tone all through, with nothing of the tail and no step where it goes round.
    for i in 0..24_000 {
        assert!((heard.sound[i] - tone(i % 100)).abs() < 1e-4);
    }
    assert_eq!(heard.sound[24_110], 0.25);
    assert!(heard.sound[24_500..].iter().all(|x| *x == 0.0));
    assert!((24_000..24_500).contains(&heard.finished.unwrap()));
    // Between samples too, where a step would show most. A steady tone never goes faster than this.
    let higher = sampler.note(58.3, 1.0).play(0.9).sound;
    let fastest = higher
        .windows(2)
        .fold(0f32, |most, w| most.max((w[1] - w[0]).abs()));
    assert!(
        fastest < 1.01 * TAU / 100.0 * 2f32.powf(1.3 / 12.0),
        "{fastest}"
    );
}

#[test]
fn a_note_is_silent_when_its_recording_is_still_loading() {
    let heard = Try::node("sampler").no_sample("sample").play(1.0);
    assert!(heard.sound.iter().all(|x| *x == 0.0));
    assert_eq!(heard.finished, Some(0));
}

#[test]
fn start_is_how_far_in_a_note_begins() {
    let sampler = Try::node("sampler").recording(made(1000, None, |i| i as f32 / 1000.0));
    assert_eq!(
        sampler.set("start", 25.0).play(0.5).sound[..2],
        [0.25, 0.251]
    );
}
