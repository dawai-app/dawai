//! Tracks whose clashes are known. To see what fuller loops give:
//! `cargo test -p measure --test clashes what_fuller_loops_give -- --nocapture`
use measure::*;
use std::f64::consts::TAU;

type Sound = Vec<[f32; 2]>;

/// A stretch of beats, and the sounds played on them.
struct Loop {
    rate: u32,
    /// How long each beat lasts, in seconds.
    beats: Vec<f64>,
}

impl Loop {
    fn new(rate: u32, bpm: f64, beats: usize) -> Loop {
        Loop {
            rate,
            beats: vec![60.0 / bpm; beats],
        }
    }

    /// Seconds from the start to a beat. The first is 1.
    fn at(&self, beat: f64) -> f64 {
        let whole = (beat - 1.0) as usize;
        let part = (beat - 1.0).fract();
        let within = self.beats.get(whole).map_or(0.0, |long| long * part);
        self.beats[..whole].iter().sum::<f64>() + within
    }

    fn sample(&self, beat: f64) -> u64 {
        (self.at(beat) * self.rate as f64).round() as u64
    }

    fn end(&self) -> u64 {
        self.sample(self.beats.len() as f64 + 1.0)
    }

    /// One track: the same voice for each note, which is (the beat it starts on, how many beats it's
    /// held, its pitch in Hz). A voice takes the seconds since it started, the seconds it's held
    /// and its pitch.
    fn play(&self, notes: &[(f64, f64, f64)], voice: impl Fn(f64, f64, f64) -> f64) -> Sound {
        let mut sound = vec![[0.0; 2]; self.end() as usize];
        for &(beat, long, hz) in notes {
            let start = self.at(beat);
            let held = self.at(beat + long) - start;
            let first = (start * self.rate as f64).ceil() as usize;
            for (i, sample) in sound.iter_mut().enumerate().skip(first) {
                let since = i as f64 / self.rate as f64 - start;
                if since > held + 0.05 {
                    break;
                }
                let value = voice(since, held, hz) * edges(since, held);
                *sample = sample.map(|v| v + value as f32);
            }
        }
        sound
    }

    fn meter(&self, tracks: usize) -> ClashMeter {
        let beats: Vec<u64> = (1..=self.beats.len())
            .map(|beat| self.sample(beat as f64))
            .collect();
        ClashMeter::new(self.rate, tracks, &beats, self.end()).unwrap()
    }

    fn clashes(&self, tracks: &[&Sound]) -> Clashes {
        let mut meter = self.meter(tracks.len());
        for (i, sound) in tracks.iter().enumerate() {
            meter.add(i, sound);
        }
        meter.finish()
    }
}

/// 2 ms in, and 20 ms out once it's let go.
fn edges(since: f64, held: f64) -> f64 {
    (since / 0.002).min(1.0) * (1.0 - (since - held) / 0.02).clamp(0.0, 1.0)
}

fn sine(turns: f64) -> f64 {
    (TAU * turns).sin()
}

/// A drop from far above down to `hz`. It rings for about `ring` seconds, to −20 dB.
fn kick(ring: f64) -> impl Fn(f64, f64, f64) -> f64 {
    move |t, _, hz| {
        let turns = hz * t + 3.0 * (1.0 - (-t * 40.0).exp());
        0.8 * sine(turns) * 10f64.powf(-t / ring)
    }
}

/// A plain low tone that dies away slowly.
fn bass(t: f64, _: f64, hz: f64) -> f64 {
    0.5 * sine(hz * t) * (-2.0 * t).exp()
}

/// Every overtone up to 6 kHz, each weaker than the one before, as a filtered saw has.
fn saw(level: f64, bright: f64) -> impl Fn(f64, f64, f64) -> f64 {
    move |t, _, hz| {
        let mut sum = 0.0;
        for n in 1..=(6_000.0 / hz) as usize {
            let n = n as f64;
            sum += sine(n * hz * t) / n / (1.0 + (n * hz / bright).powi(2));
        }
        level * sum
    }
}

/// Hiss above about 6 kHz that dies away in `ring` seconds. The same every time and at every rate.
fn hat(level: f64, ring: f64, seed: f64) -> impl Fn(f64, f64, f64) -> f64 {
    move |t, _, _| {
        let hiss: f64 = (0..60)
            .map(|n| {
                let spread = (seed + n as f64 * 0.618_034).fract();
                sine((6_000.0 + 150.0 * n as f64 + 140.0 * spread) * t + 7.3 * spread)
            })
            .sum();
        level * hiss / 8.0 * 10f64.powf(-t / ring)
    }
}

/// A drum with a body at `hz` and hiss from 1 to 8 kHz.
fn snare(t: f64, _: f64, hz: f64) -> f64 {
    let hiss: f64 = (0..80)
        .map(|n| {
            let spread = (n as f64 * 0.618_034).fract();
            sine((1_000.0 + 88.0 * n as f64 + 80.0 * spread) * t + 5.1 * spread)
        })
        .sum();
    0.35 * sine(hz * t) * 10f64.powf(-t / 0.12) + 0.05 * hiss * 10f64.powf(-t / 0.15)
}

/// The same notes in every bar of four beats.
fn each_bar(bars: usize, notes: &[(f64, f64, f64)]) -> Vec<(f64, f64, f64)> {
    (0..bars)
        .flat_map(|bar| {
            (notes.iter()).map(move |&(beat, long, hz)| (beat + 4.0 * bar as f64, long, hz))
        })
        .collect()
}

fn told(found: &Clashes, names: &[&str]) {
    if found.worst.is_empty() {
        println!("  nothing");
    }
    for clash in &found.worst {
        let [a, b] = clash.tracks.map(|i| names[i]);
        let beats: Vec<String> = (clash.beats.iter())
            .map(|(from, to)| format!("{from}–{to}"))
            .collect();
        println!(
            "  {a} and {b}, {:.0}–{:.0} Hz, {:.1} dB, beats {}",
            clash.hz.0,
            clash.hz.1,
            clash.db,
            beats.join(", ")
        );
    }
}

/// What fuller loops give, for the pull request.
#[test]
fn what_fuller_loops_give() {
    let four = each_bar(2, &[1., 2., 3., 4.].map(|b| (b, 0.9, 50.0)));
    let off = each_bar(2, &[1.5, 2.5, 3.5, 4.5].map(|b| (b, 0.4, 55.0)));
    let chord = |at: f64, long: f64, notes: &[f64]| notes.iter().map(|&hz| (at, long, hz)).collect::<Vec<_>>();
    let minor = [220.0, 261.6, 329.6];
    let stabs: Vec<_> = each_bar(2, &[chord(1.5, 0.4, &minor), chord(3.5, 0.4, &minor)].concat());
    let held = [chord(1.0, 4.0, &minor), chord(5.0, 4.0, &[174.6, 220.0, 261.6])].concat();
    let tune = each_bar(2, &[(1.0, 0.5, 440.0), (2.0, 0.5, 523.3), (2.75, 0.25, 659.3), (3.5, 1.0, 587.3)]);
    let hats = each_bar(2, &[1.5, 2.5, 3.5, 4.5].map(|b| (b, 0.3, 0.0)));
    let back = each_bar(2, &[(2.0, 0.6, 190.0), (4.0, 0.6, 190.0)]);
    let shaker: Vec<_> = (0..32).map(|i| (1.0 + i as f64 / 4.0, 0.2, 0.0)).collect();
    for bpm in [80.0, 126.0, 170.0] {
        let song = Loop::new(48_000, bpm, 8);
        let short = song.play(&four, kick(0.12));
        let long = song.play(&four, kick(0.45));
        let bass_off = song.play(&off, bass);
        let bass_on = song.play(&four.iter().map(|n| (n.0, 0.5, 55.0)).collect::<Vec<_>>(), bass);
        let saw_bass = song.play(&off, saw(0.35, 500.0));
        let pad = song.play(&held, saw(0.06, 900.0));
        let pad_loud = song.play(&held, saw(0.12, 900.0));
        let stab = song.play(&stabs, saw(0.12, 1_500.0));
        let lead = song.play(&tune, saw(0.15, 2_500.0));
        let hat_a = song.play(&hats, hat(0.12, 0.08, 0.1));
        let shake = song.play(&shaker, hat(0.06, 0.05, 0.4));
        let drum = song.play(&back, snare);
        let loops: [(&str, Vec<(&str, &Sound)>); 9] = [
            ("house, bass between kicks", vec![("kick", &short), ("bass", &bass_off), ("stab", &stab), ("hat", &hat_a), ("snare", &drum)]),
            ("the same with a long kick", vec![("kick", &long), ("bass", &bass_off), ("stab", &stab), ("hat", &hat_a), ("snare", &drum)]),
            ("the same with bass on the kick", vec![("kick", &short), ("bass", &bass_on), ("stab", &stab), ("hat", &hat_a), ("snare", &drum)]),
            ("saw bass, long kick, pad, lead", vec![("kick", &long), ("bass", &saw_bass), ("pad", &pad), ("lead", &lead), ("hat", &hat_a)]),
            ("full, kick and bass apart", vec![("kick", &short), ("bass", &bass_off), ("pad", &pad), ("stab", &stab), ("lead", &lead), ("hat", &hat_a), ("shaker", &shake), ("snare", &drum)]),
            ("no low end: pad and stab, same chord", vec![("pad", &pad), ("stab", &stab)]),
            ("pad, stab and lead under a kick", vec![("kick", &short), ("pad", &pad), ("stab", &stab), ("lead", &lead)]),
            ("loud pad, stab and lead under a kick", vec![("kick", &short), ("pad", &pad_loud), ("stab", &stab), ("lead", &lead)]),
            ("hats only", vec![("hat", &hat_a), ("shaker", &shake)]),
        ];
        println!("\n{bpm} bpm");
        for (name, tracks) in loops {
            println!("{name}");
            let (names, sounds): (Vec<_>, Vec<_>) = tracks.into_iter().unzip();
            told(&song.clashes(&sounds), &names);
        }
    }
}
