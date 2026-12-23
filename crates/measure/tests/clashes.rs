//! Tracks whose clashes are known.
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

/// A kick and a bass on the same beats of a bar, or the bass that many beats later.
fn kick_and_bass(song: &Loop, later: f64) -> [Sound; 2] {
    let on = [1.0, 2.5, 4.0];
    [
        song.play(&on.map(|beat| (beat, 0.75, 50.0)), kick(0.12)),
        song.play(&on.map(|beat| (beat + later, 0.25, 55.0)), bass),
    ]
}

/// The beats a clash starts on.
fn starts(clash: &Clash) -> Vec<f64> {
    clash.beats.iter().map(|beat| beat.0).collect()
}

#[test]
fn a_bass_on_the_kick_clashes_and_one_beside_it_doesnt() {
    for bpm in [90.0, 122.0, 174.0] {
        let song = Loop::new(48_000, bpm, 5);
        let [kick, bass] = kick_and_bass(&song, 0.0);
        let found = song.clashes(&[&kick, &bass]);
        assert_eq!(found.worst.len(), 1, "{found:?}");
        let clash = &found.worst[0];
        assert_eq!(clash.tracks, [0, 1]);
        assert_eq!(clash.hz, (45.0, 90.0), "{bpm} bpm");
        assert_eq!(starts(clash), [1.0, 2.5, 4.0], "{bpm} bpm");
        assert!((-10.0..-3.0).contains(&clash.db), "{clash:?}");

        // An eighth off the kick it's gone. A sixteenth off it's gone, or nearly.
        let [kick, bass] = kick_and_bass(&song, 0.5);
        assert_eq!(song.clashes(&[&kick, &bass]).worst, [], "{bpm} bpm");
        let [kick, bass] = kick_and_bass(&song, 0.25);
        let found = song.clashes(&[&kick, &bass]).worst;
        assert!(found.iter().all(|clash| clash.db < -14.0), "{found:?}");
        assert!(bpm > 150.0 || found.is_empty(), "{found:?}");
    }
}

#[test]
fn taking_turns_isnt_a_clash() {
    // Two parts on the same note, a sixteenth apart, each over before the other starts.
    let turns = |later: f64| -> Vec<_> {
        (0..16)
            .map(|i| (1.0 + i as f64 / 2.0 + later, 0.2, 660.0))
            .collect()
    };
    for bpm in [80.0, 126.0, 170.0] {
        let song = Loop::new(48_000, bpm, 8);
        let [call, answer] = [0.0, 0.25].map(|later| song.play(&turns(later), saw(0.2, 2_000.0)));
        assert_eq!(song.clashes(&[&call, &answer]).worst, [], "{bpm} bpm");
    }
    // A long kick, and a bass that's over just before the next one, late in the same sixteenth.
    let song = Loop::new(48_000, 80.0, 8);
    let kick = song.play(
        &each_bar(2, &[1.0, 2.0, 3.0, 4.0].map(|b| (b, 0.9, 50.0))),
        kick(0.45),
    );
    let bass = each_bar(2, &[1.5, 2.5, 3.5, 4.5].map(|b| (b, 0.4, 55.0)));
    let bass = song.play(&bass, saw(0.35, 500.0));
    assert_eq!(song.clashes(&[&kick, &bass]).worst, []);
}

/// The sound at the loudness a mix might have it, in LUFS.
fn set(sound: Sound, loudness: f64) -> Sound {
    let mut meter = Meter::new(48_000).unwrap();
    meter.add(&sound);
    let times = 10f64.powf((loudness - meter.finish().loudness.unwrap()) / 20.0) as f32;
    sound.iter().map(|s| s.map(|v| v * times)).collect()
}

#[test]
fn a_full_loop_gives_only_what_clashes_in_it() {
    let song = Loop::new(48_000, 126.0, 8);
    let on = |beats: [f64; 4], long, hz| each_bar(2, &beats.map(|beat| (beat, long, hz)));
    let low = set(
        song.play(&on([1.0, 2.0, 3.0, 4.0], 0.9, 50.0), kick(0.12)),
        -14.0,
    );
    let between = set(song.play(&on([1.5, 2.5, 3.5, 4.5], 0.4, 55.0), bass), -16.0);
    let chord = |from: f64| [220.0, 261.6, 329.6].map(|hz| (from, 0.4, hz));
    let stabs = each_bar(2, &[chord(1.5), chord(3.5)].concat());
    let stabs = set(song.play(&stabs, saw(0.1, 1_500.0)), -20.0);
    let hats = song.play(&on([1.5, 2.5, 3.5, 4.5], 0.3, 0.0), hat(0.1, 0.08, 0.1));
    let hats = set(hats, -24.0);
    let drum = each_bar(2, &[(2.0, 0.6, 190.0), (4.0, 0.6, 190.0)]);
    let drum = set(song.play(&drum, snare), -17.0);
    let apart = [&low, &between, &stabs, &hats, &drum];
    assert_eq!(song.clashes(&apart).worst, []);

    // Two leads that are close in pitch on one long note in each bar.
    let lead = |hz| {
        set(
            song.play(&each_bar(2, &[(3.5, 1.0, hz)]), saw(0.1, 2_500.0)),
            -18.0,
        )
    };
    let [one, other] = [587.3, 699.0].map(lead);
    let with_leads = [&apart[..], &[&one, &other]].concat();
    let found = song.clashes(&with_leads).worst;
    assert_eq!(found[0].tracks, [5, 6], "{found:?}");
    assert_eq!(found[0].beats, [(3.5, 4.5), (7.5, 8.5)]);
    assert!(
        found.iter().all(|clash| clash.tracks == [5, 6]),
        "{found:?}"
    );

    // A bass held under the kick, and the same one ducking out of its way.
    let held = song.play(&[(1.0, 8.0, 55.0)], |t, _, hz| 0.3 * sine(hz * t));
    let beat = 60.0 / 126.0 * 48_000.0;
    let ducked = held.iter().enumerate().map(|(i, s)| {
        let since = (i as f64 / beat).fract();
        s.map(|v| v * (since * 2.0).min(1.0).powi(2) as f32)
    });
    let ducked = set(ducked.collect(), -16.0);
    let found = song.clashes(&[&low, &set(held, -16.0), &stabs]).worst;
    assert_eq!(found[0].tracks, [0, 1]);
    assert_eq!(starts(&found[0]), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
    assert_eq!(song.clashes(&[&low, &ducked, &stabs]).worst, []);
}

#[test]
fn every_sample_rate_gives_the_same() {
    let at = |rate| {
        let song = Loop::new(rate, 122.0, 5);
        let [kick, bass] = kick_and_bass(&song, 0.0);
        song.clashes(&[&kick, &bass]).worst
    };
    let wanted = at(48_000);
    assert_eq!(wanted.len(), 1);
    for rate in [44_100, 88_200, 96_000] {
        let got = at(rate);
        println!("{rate} Hz: {got:?}");
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].hz, wanted[0].hz);
        assert_eq!(got[0].beats, wanted[0].beats);
        assert!((got[0].db - wanted[0].db).abs() < 0.5);
    }
}

#[test]
fn two_pads_a_band_apart_dont_clash() {
    let song = Loop::new(48_000, 122.0, 4);
    let pad = |hz| song.play(&[(1.0, 4.0, hz)], |t, _, hz| 0.3 * sine(hz * t));
    // The middles of 454–571, 571–720 and 720–907 Hz.
    let [low, next, high] = [509.0, 641.0, 808.0].map(pad);
    assert_eq!(song.clashes(&[&low, &next, &high]).worst, []);
    let same = &song.clashes(&[&low, &low]).worst[0];
    assert_eq!(same.beats, [(1.0, 5.0)]);
    assert!((same.db + 3.01).abs() < 0.01, "{same:?}");
}

#[test]
fn a_much_quieter_track_doesnt_clash() {
    let song = Loop::new(48_000, 122.0, 5);
    let [kick, bass] = kick_and_bass(&song, 0.0);
    let quiet: Sound = bass.iter().map(|s| s.map(|v| v / 10.0)).collect();
    assert_eq!(song.clashes(&[&kick, &quiet]).worst, []);
}

/// One plain tone at a level in dB, held from one beat to another.
fn held(song: &Loop, hz: f64, db: f64, from: f64, to: f64) -> Sound {
    let level = 0.5 * 10f64.powf(db / 20.0);
    song.play(&[(from, to - from, hz)], |t, _, hz| level * sine(hz * t))
}

#[test]
fn what_they_share_must_be_within_15_db_of_the_loudest() {
    // The loudest comes last, so what counted at first may not count in the end.
    let song = Loop::new(48_000, 122.0, 4);
    let loud = held(&song, 3_200.0, 0.0, 3.0, 5.0);
    let shared = |db| {
        let quiet = held(&song, 1_020.0, db, 1.0, 3.0);
        song.clashes(&[&quiet, &loud, &quiet]).worst
    };
    let near = shared(-14.8);
    assert_eq!(near.len(), 1);
    assert_eq!(near[0].tracks, [0, 2]);
    assert!((near[0].db + 14.8).abs() < 0.1, "{near:?}");
    assert_eq!(shared(-15.2), []);
}

#[test]
fn neighbouring_bands_are_one_clash_and_others_arent() {
    let song = Loop::new(48_000, 122.0, 2);
    // In 907–1,143, 1,143–1,440 and 3,629–4,572 Hz.
    let mut sound = held(&song, 1_020.0, 0.0, 1.0, 3.0);
    for (hz, db) in [(1_280.0, -2.0), (4_000.0, -4.0)] {
        for (sum, more) in sound.iter_mut().zip(held(&song, hz, db, 1.0, 3.0)) {
            *sum = [sum[0] + more[0], sum[1] + more[1]];
        }
    }
    let found = song.clashes(&[&sound, &sound]).worst;
    let hz: Vec<_> = (found.iter())
        .map(|clash| (clash.hz.0.round(), clash.hz.1.round()))
        .collect();
    assert_eq!(hz, [(907.0, 1_440.0), (3_629.0, 4_572.0)]);
}

#[test]
fn neighbouring_bands_on_different_beats_are_one_clash() {
    let song = Loop::new(48_000, 122.0, 4);
    let notes = [(1.0, 0.75, 1_020.0), (3.0, 0.75, 1_280.0)];
    let sound = song.play(&notes, |t, _, hz| 0.5 * sine(hz * t));
    let found = song.clashes(&[&sound, &sound]).worst;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        (found[0].hz.0.round(), found[0].hz.1.round()),
        (907.0, 1_440.0)
    );
    assert_eq!(starts(&found[0]), [1.0, 3.0]);
}

#[test]
fn the_last_moment_counts_like_any_other() {
    // The same clash just before the end, and with a silent beat after it.
    let song = Loop::new(48_000, 122.0, 4);
    let loud = held(&song, 3_200.0, 0.0, 1.0, 2.0);
    let mut sound = held(&song, 1_020.0, -6.0, 3.75, 5.0);
    sound.truncate(song.sample(4.0) as usize);
    let cut = Loop::new(48_000, 122.0, 3);
    let last = cut.clashes(&[&loud, &sound, &sound]).worst;
    assert_eq!(last.len(), 1);
    sound.resize(song.end() as usize, [0.0; 2]);
    assert_eq!(song.clashes(&[&loud, &sound, &sound]).worst, last);
}

#[test]
fn a_slower_tempo_doesnt_count_for_more() {
    // Two beats at 60 bpm and then four at 174, with a clash in each: the second is louder.
    let mut song = Loop::new(48_000, 60.0, 2);
    song.beats.extend([60.0 / 174.0; 4]);
    let slow = held(&song, 1_020.0, -2.0, 1.0, 3.0);
    let fast = held(&song, 1_020.0, 0.0, 3.0, 7.0);
    let found = song.clashes(&[&slow, &slow, &fast, &fast]).worst;
    assert_eq!(found[0].tracks, [2, 3]);
    assert_eq!(found[1].tracks, [0, 1]);
    assert!((found[0].db - found[1].db - 2.0).abs() < 0.1, "{found:?}");
}

#[test]
fn beats_can_change_length_partway() {
    // Three beats at 90 bpm and then five at 174.
    let mut song = Loop::new(48_000, 90.0, 3);
    song.beats.extend([60.0 / 174.0; 5]);
    let on = [1.0, 2.5, 4.5, 6.0, 7.75];
    let kick = song.play(&on.map(|beat| (beat, 0.75, 50.0)), kick(0.12));
    let bass = song.play(&on.map(|beat| (beat, 0.25, 55.0)), bass);
    let found = song.clashes(&[&kick, &bass]);
    assert_eq!(found.worst.len(), 1);
    assert_eq!(starts(&found.worst[0]), on);
}

/// Tracks with more than three clashes among them.
fn crowd(song: &Loop) -> Vec<Sound> {
    let long = |hz: f64, level: f64, from: f64| {
        song.play(&[(from, 1.0, hz)], move |t, _, hz| level * sine(hz * t))
    };
    vec![
        long(1_000.0, 0.30, 1.0),
        long(1_010.0, 0.25, 1.0),
        long(2_000.0, 0.28, 2.0),
        long(2_030.0, 0.22, 2.0),
        long(330.0, 0.20, 3.0),
        long(333.0, 0.20, 3.0),
        long(505.0, 0.18, 4.0),
        long(510.0, 0.15, 4.0),
        // Too quiet to clash, but they count towards the loudest place.
        long(990.0, 0.031, 1.0),
        long(1_003.0, 0.037, 1.0),
        long(1_020.0, 0.043, 1.0),
    ]
}

#[test]
fn the_worst_three_come_worst_first() {
    let song = Loop::new(48_000, 122.0, 4);
    let sounds = crowd(&song);
    let found = song.clashes(&sounds.iter().collect::<Vec<_>>());
    let tracks: Vec<_> = found.worst.iter().map(|clash| clash.tracks).collect();
    assert_eq!(tracks, [[0, 1], [2, 3], [4, 5]]);
    assert!(found.worst.is_sorted_by(|a, b| a.db > b.db), "{found:?}");
}

#[test]
fn neither_order_nor_pieces_nor_turning_it_all_up_changes_anything() {
    let song = Loop::new(48_000, 122.0, 4);
    let sounds = crowd(&song);
    let wanted = song.clashes(&sounds.iter().collect::<Vec<_>>());

    // Turned round, handed over in small pieces, each track in turn.
    for size in [1, 37, 5_000] {
        let mut meter = song.meter(sounds.len());
        for from in (0..sounds[0].len()).step_by(size) {
            for (i, sound) in sounds.iter().rev().enumerate() {
                meter.add(i, &sound[from..sound.len().min(from + size)]);
            }
        }
        let mut got = meter.finish();
        for clash in &mut got.worst {
            let [a, b] = clash.tracks.map(|i| sounds.len() - 1 - i);
            clash.tracks = [b, a];
        }
        assert_eq!(got, wanted);
    }

    for times in [0.01, 30.0] {
        let turned: Vec<Sound> = (sounds.iter())
            .map(|sound| sound.iter().map(|s| s.map(|v| v * times)).collect())
            .collect();
        let got = song.clashes(&turned.iter().collect::<Vec<_>>());
        for (got, wanted) in got.worst.iter().zip(&wanted.worst) {
            assert_eq!((got.tracks, got.hz), (wanted.tracks, wanted.hz));
            assert_eq!(got.beats, wanted.beats);
            assert!((got.db - wanted.db).abs() < 0.001);
        }
    }
}

#[test]
fn not_even_the_last_digits_depend_on_the_order() {
    let song = Loop::new(48_000, 122.0, 1);
    let parts = [0.0, -1.3, -2.9, -4.1, -7.7, -11.3, -13.9];
    let mut sounds: Vec<Sound> = (parts.iter().enumerate())
        .map(|(i, &db)| held(&song, 1_010.0 + 7.0 * i as f64, db, 1.0, 2.0))
        .collect();
    let mut worst = || {
        sounds.rotate_left(1);
        let found = song.clashes(&sounds.iter().collect::<Vec<_>>()).worst;
        found.iter().map(|clash| clash.db).collect::<Vec<_>>()
    };
    let wanted = worst();
    assert_eq!(wanted.len(), 3);
    for _ in 1..parts.len() {
        assert_eq!(worst(), wanted);
    }
}

#[test]
fn a_tie_goes_to_the_earliest_then_the_lowest_then_the_first_given() {
    // A beat of exactly 48 windows' steps, so every beat is looked at in the same way.
    let beats = [0, 24_576, 49_152];
    let tone = |hz: f64, beat: usize| -> Sound {
        let mut sound = vec![[0.0; 2]; 73_728];
        for (i, sample) in sound[beats[beat] as usize..][..24_576]
            .iter_mut()
            .enumerate()
        {
            *sample = [(0.3 * sine(hz * i as f64 / 48_000.0)) as f32; 2];
        }
        sound
    };
    let [low, high, late] = [tone(3_187.5, 0), tone(6_375.0, 0), tone(3_187.5, 1)];
    let found = |sounds: &[&Sound]| -> Vec<[usize; 2]> {
        let mut meter = ClashMeter::new(48_000, sounds.len(), &beats, 73_728).unwrap();
        for (i, sound) in sounds.iter().enumerate() {
            meter.add(i, sound);
        }
        let worst = meter.finish().worst;
        assert!(worst.iter().all(|c| (c.db - worst[0].db).abs() < 0.005));
        worst.iter().map(|clash| clash.tracks).collect()
    };
    assert_eq!(
        found(&[&late, &late, &high, &high, &low, &low]),
        [[4, 5], [2, 3], [0, 1]]
    );
    assert_eq!(found(&[&low, &low, &low, &low]), [[0, 1], [0, 2], [0, 3]]);
}

#[test]
fn whats_before_the_first_beat_or_after_the_end_isnt_looked_at() {
    let song = Loop::new(48_000, 122.0, 5);
    let [kick, bass] = kick_and_bass(&song, 0.0);
    let wanted = song.clashes(&[&kick, &bass]);
    // The same, with something much louder on both sides of it.
    let loud: Sound = (0..30_011)
        .map(|i| [(i as f32 * 0.007).sin() * 9.0; 2])
        .collect();
    let around = |sound: &Sound| [&loud[..], sound, &loud].concat();
    let beats: Vec<u64> = (1..=5)
        .map(|beat| song.sample(beat as f64) + 30_011)
        .collect();
    let mut meter = ClashMeter::new(48_000, 2, &beats, song.end() + 30_011).unwrap();
    meter.add(0, &around(&kick));
    for piece in around(&bass).chunks(1_000) {
        meter.add(1, piece);
    }
    assert_eq!(meter.finish(), wanted);
}

#[test]
fn no_clash_is_an_ordinary_answer() {
    let song = Loop::new(48_000, 122.0, 5);
    let [kick, _] = kick_and_bass(&song, 0.0);
    let silence = vec![[0.0; 2]; kick.len()];
    // Below −60 dB is silent, as it is for `Meter`.
    let faint: Sound = kick.iter().map(|s| s.map(|v| v / 1_000.0)).collect();
    let nothing = Clashes::default();
    assert_eq!(song.clashes(&[]), nothing);
    assert_eq!(song.clashes(&[&kick]), nothing);
    assert_eq!(song.clashes(&[&kick, &silence]), nothing);
    assert_eq!(song.clashes(&[&silence, &silence]), nothing);
    assert_eq!(song.clashes(&[&faint, &faint]), nothing);
    assert_eq!(song.meter(3).finish(), nothing);
}

#[test]
fn a_track_that_stops_early_is_silent_after_that() {
    let song = Loop::new(48_000, 122.0, 5);
    let [kick, mut bass] = kick_and_bass(&song, 0.0);
    let cut = song.sample(3.0) as usize;
    let short = song.clashes(&[&kick, &bass[..cut].to_vec()]);
    assert_eq!(starts(&short.worst[0]), [1.0, 2.5]);
    bass[cut..].fill([0.0; 2]);
    assert_eq!(short, song.clashes(&[&kick, &bass]));
}

#[test]
fn a_value_that_isnt_a_number_is_told_and_measured_as_0() {
    let song = Loop::new(48_000, 122.0, 5);
    let [kick, mut bass] = kick_and_bass(&song, 0.0);
    bass[700][1] = 0.0;
    let without = song.clashes(&[&kick, &bass]);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        bass[700][1] = bad;
        let with = song.clashes(&[&kick, &bass]);
        assert!(with.not_a_number && !without.not_a_number);
        assert_eq!(with.worst, without.worst);
    }
    let huge: Sound = kick
        .iter()
        .map(|s| s.map(|v| v.signum() * f32::MAX))
        .collect();
    let found = song.clashes(&[&huge, &huge]);
    assert!(found.worst[0].db.is_finite() && !found.not_a_number);
}

#[test]
fn beats_and_rates_it_cant_use_are_refused() {
    let refused = |rate, beats: &[u64], end| ClashMeter::new(rate, 2, beats, end).err();
    for rate in [0, 7_999, 384_001] {
        assert_eq!(
            refused(rate, &[0], 9),
            Some(Unusable::Rate(UnusableRate(rate)))
        );
    }
    for rate in [8_000, 384_000] {
        assert_eq!(refused(rate, &[0], 9), None);
    }
    for (beats, end) in [
        (&[][..], 9),
        (&[5], 5),
        (&[5, 5], 9),
        (&[5, 3], 9),
        (&[0, 9], 8),
    ] {
        assert_eq!(refused(48_000, beats, end), Some(Unusable::Beats));
    }
}
