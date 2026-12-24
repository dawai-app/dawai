use kit::*;

node! {
    id: "sampler", name: "Sampler",
    about: "Plays recordings, whole or chopped into slices, at the pitch of the note.",
    takes: [notes],
    gives: Sound,
    settings: {
        tune:  Semitones(-48.0..48.0) fast = 0.0, "Moves the pitch away from the note. Parts of a semitone work too, for a fine detune: 0.1 st is 10 cents.";
        start: Percent(0.0..100.0) = 0.0, "How far into the recording each note begins.";
        level: Level(-60.0..12.0) fast = 0.0, "How loud it is.";
    }
    list samples: "Which recording plays for which notes. The first that fits a note plays it. For two at once, use two samplers side by side." {
        sample:  Sample = (), "The recording. If it begins right on its hit, set the Notes box's attack to 0.1 ms, or the hit loses its edge. Keep it at 1 ms for slices played one after another, so that they join without a bump.";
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
    /// Where in the recording it began, and where it is now, in the recording's own samples. With a loop, it may be a
    /// little past the loop's end.
    began: f64,
    at: f64,
}

pub struct State<const V: usize> {
    rate: f32,
    reader: Reader,
    voices: [Option<Playing>; V],
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate: rate.0,
            reader: Reader::new(),
            voices: [None; V],
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let mut found = [None; V];
        let (mut root, mut follow, mut trim) = (Wide::ZERO, Wide::ZERO, Wide::ZERO);
        let mut rate = Wide::ONE;
        for v in 0..V {
            if io.started.0[v] {
                // By the key that was played, because `pitch` may still be gliding there. One that isn't loaded by now
                // stays silent for this note: coming in late would be worse.
                let key = io.note.number.0[v];
                let entry = (set.samples.iter()).find(|e| e.lowest <= key && key <= e.highest);
                self.voices[v] = entry.and_then(|entry| {
                    let long = entry.sample?.sound.len() as f64;
                    // On a whole sample, so that at its own speed it comes out just as it is.
                    let began = (long * set.start.at(0).0[v] as f64 / 100.0).floor();
                    Some(Playing {
                        entry: entry.id,
                        began,
                        at: began,
                    })
                });
            }
            found[v] = self.voices[v].and_then(|playing| {
                let entry = set.samples.iter().find(|e| e.id == playing.entry)?;
                let audio = entry.sample?;
                (root.0[v], trim.0[v]) = (audio.root, entry.trim);
                rate.0[v] = audio.rate / self.rate;
                follow.0[v] = entry.follow as u8 as f32;
                Some(audio)
            });
        }
        // For all the voices at once, because that's far quicker than one by one.
        let trim = trim.from_db();
        let mut levels = [Wide::ZERO; BLOCK];
        let mut speeds = [Wide::ZERO; BLOCK];
        for i in 0..BLOCK {
            levels[i] = set.level.at(i) * trim;
            let up = (io.note.pitch.at(i) - root) * follow + set.tune.at(i);
            speeds[i] = (up / 12.0).pow2() * rate;
        }
        for v in 0..V {
            let (Some(audio), Some(now)) = (found[v], &mut self.voices[v]) else {
                self.voices[v] = None;
                io.finished.0[v] = true;
                continue;
            };
            let end = audio.sound.len();
            // It keeps going round its loop, also once the note is let go, until the Notes box has faded it. Many recordings
            // loop right up to their end, and would stop at once otherwise.
            let round = audio.loops.filter(|(from, to)| from < to && *to <= end);
            // A note may also begin after the loop, and then never gets to it.
            let round = round.filter(|(_, to)| now.began < *to as f64);
            if io.started.0[v] && io.note.since[v] > 0.0 {
                // It begins partway through its note, so it's that far into the recording, at the speed it has now. A glide
                // before this can't be known.
                let gone = io.note.since[v] * self.rate as f64 * speeds[0].0[v] as f64;
                now.at = (now.began + gone).round();
            }
            for i in 0..BLOCK {
                let speed = speeds[i].0[v];
                let [left, right] = match round {
                    Some(round) => self.reader.read_round(audio, now.at, speed, round),
                    None => self.reader.read(audio, now.at, speed),
                };
                io.sound[i].left.0[v] = left * levels[i].0[v];
                io.sound[i].right.0[v] = right * levels[i].0[v];
                now.at += speed as f64;
                if let Some(round) = round {
                    now.at = Reader::back_round(now.at, round);
                }
            }
            io.finished.0[v] = round.is_none() && now.at >= end as f64;
            io.will_finish.0[v] = round.is_none();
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
    assert!(heard.will_finish);
}

#[test]
fn goes_round_its_loop_for_as_long_as_it_plays() {
    // Ten whole cycles, one more to go round, and a tail that's nothing but 0.25.
    let tone = |i: usize| (i as f32 / 100.0 * TAU).sin();
    let looped = made(1400, Some((1000, 1100)), move |i| {
        if i < 1100 { tone(i % 100) } else { 0.25 }
    });
    let sampler = Try::node("sampler").recording(looped);
    let heard = sampler.note(57.0, 1.0).play(2.0);
    assert!(!heard.will_finish);
    // Let go halfway: one tone all through, with nothing of the tail and no step where it goes round.
    assert!((0..48_000).all(|i| (heard.sound[i] - tone(i % 100)).abs() < 1e-4));
    assert_eq!(heard.finished, None);
    // At another pitch it's still one tone, in time after going round 250 times. This one is nothing but its loop, so there's
    // nothing before it to lean on.
    let all = Try::node("sampler").recording(made(100, Some((0, 100)), tone));
    let speed = 2f64.powf(1.3 / 12.0) / 100.0;
    for (which, higher) in [("only a loop", all), ("with a tail", sampler.clone())] {
        let heard = higher.note(58.3, 1.0).play(1.0);
        // Also when the recording ends where its loop does, it never stops by itself.
        assert_eq!(heard.finished, None, "{which}");
        let higher = heard.sound;
        // It begins out of silence, which takes 12 samples to settle.
        for (i, x) in higher.iter().enumerate().skip(12) {
            let wants = (i as f64 * speed * TAU as f64).sin() as f32;
            // A step where it goes round would show from the first time on. Later, a hair of pitch adds up.
            let near = if i < 1500 { 1e-3 } else { 0.02 };
            assert!(
                (x - wants).abs() < near,
                "{which}: at {i} it's {x}, not {wants}"
            );
        }
    }
    // A note that begins after the loop never goes back to it.
    let after = sampler.set("start", 90.0).play(1.0);
    assert!(after.sound[..139].iter().all(|x| *x == 0.25) && after.finished == Some(128));
    assert!(after.will_finish);
    // Nor does one that begins just where the loop ends: here halfway through, at sample 50.
    let ends = made(100, Some((20, 50)), |i| if i < 50 { 0.9 } else { 0.25 });
    let after = Try::node("sampler").recording(ends).set("start", 50.0);
    assert!(after.play(1.0).finished.is_some());
}

#[test]
fn a_note_is_silent_when_its_recording_is_still_loading() {
    let heard = Try::node("sampler").no_sample("sample").play(1.0);
    assert!(heard.sound.iter().all(|x| *x == 0.0));
    assert_eq!(heard.finished, Some(0));
}

#[test]
fn start_is_how_far_in_a_note_begins() {
    // A quarter of 1,001 samples isn't a whole number. It begins on one all the same, so they come out just as they are.
    for long in [1000, 1001] {
        let sampler = Try::node("sampler").recording(made(long, None, |i| i as f32 / 1000.0));
        assert_eq!(
            sampler.set("start", 25.0).play(0.5).sound[..2],
            [0.25, 0.251]
        );
    }
}

#[test]
fn what_is_too_high_to_play_is_taken_out() {
    // An octave up, 15,000 Hz would be 30,000, and would come back as a wrong note as loud as itself.
    let tone = |i: usize| (i as f32 * 0.3125 * TAU).sin();
    // The short loop is always read as a loop, and holds five whole cycles.
    for loops in [None, Some((32, 48))] {
        let sampler = Try::node("sampler").recording(made(20_000, loops, tone));
        let heard = sampler.set("tune", 12.0).play(0.3);
        assert!(heard.loud(0.01, 0.3) < 0.05, "{loops:?}");
    }
}

#[test]
fn a_loop_of_any_length_is_the_same_as_having_it_written_out() {
    // Before the loop, in it and after it are all quite different, so anything read from the wrong side shows.
    let random = |i: usize| (i as f32 * 12.9898).sin() * 0.9;
    for long in [1, 2, 5, 11, 12, 13, 23, 24, 25, 60] {
        let (from, to) = (50, 50 + long);
        let looped = made(150, Some((from, to)), random);
        let written = made(9_000, None, move |i| {
            random(if i < to { i } else { from + (i - from) % long })
        });
        for tune in [0.0, -7.3, 4.1, 26.0] {
            let [looped, written] = [&looped, &written].map(|audio| {
                let sampler = Try::node("sampler").recording(audio.clone());
                sampler.set("tune", tune).play(0.07).sound
            });
            for (i, (x, wants)) in looped.iter().zip(&written).enumerate() {
                // At its own speed it's the same to the last digit.
                let near = if tune == 0.0 { 0.0 } else { 1e-3 };
                assert!(
                    (x - wants).abs() <= near,
                    "a loop of {long}, tuned by {tune}: at {i} it's {x}, not {wants}"
                );
            }
        }
    }
}

#[test]
fn a_loop_shorter_than_one_step_is_still_gone_round() {
    // Four octaves up, each step is 16 samples, and the loop is 10. What's around the loop is twice as loud.
    let part = |i: usize| if (40..50).contains(&i) { 0.5 } else { 1.0 };
    let sampler = Try::node("sampler").recording(made(100, Some((40, 50)), part));
    let heard = sampler.set("tune", 48.0).play(1.0);
    assert!(heard.sound[4..].iter().all(|x| *x == 0.5));
    assert_eq!(heard.finished, None);
}

#[test]
fn partway_through_a_note_it_is_that_far_into_the_recording() {
    // Slow enough that a sample too far or too few is hardly seen, and never the same twice.
    let part = |i: usize| (i as f32 * 0.001).sin() * 0.5 + i as f32 / 100_000.0;
    let sampler = Try::node("sampler").note(60.0, 50.0);
    for (loops, start) in [(None, 0.0), (None, 20.0), (Some((9_000, 21_000)), 0.0)] {
        let sampler = sampler
            .recording(made(40_000, loops, part))
            .set("start", start);
        for tune in [-3.0, 0.0, 7.0] {
            let sampler = sampler.set("tune", tune);
            let whole = sampler.play(4.0);
            for beats in [0.013, 0.5, 1.9, 3.1] {
                let rest = sampler.partway(beats).play(0.5);
                let from = (beats * 24_000.0) as usize;
                // It comes in at once, which takes a few samples to settle at another speed. Where it goes round its loop
                // the two may do so a sample apart.
                let far =
                    (12..10_000).filter(|i| (rest.sound[*i] - whole.sound[from + i]).abs() > 3e-3);
                let far = far.count();
                assert!(
                    far < 40,
                    "{loops:?}, {start}, {tune}, {beats} beats in: {far} are wrong"
                );
            }
        }
    }
    // On a whole sample, so at its own speed it's still just as it is. The others in its eight begin at their start.
    let own = sampler.recording(made(40_000, None, part)).note(57.0, 50.0);
    for sampler in [own.clone(), own.others_start(0.0)] {
        let rest = sampler.partway(0.013_02).play(0.1).sound;
        assert!((0..2_000).all(|i| rest[i] == part(312 + i)));
    }
    // Past the end there's nothing left to play.
    let after = sampler
        .recording(made(1_000, None, part))
        .partway(1.0)
        .play(0.5);
    assert!(after.sound.iter().all(|x| *x == 0.0) && after.finished == Some(0));
}
