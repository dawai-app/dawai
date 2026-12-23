//! The first real song dawai plays: records, made by the song's own steps, put into a plan by the translator. Only made to
//! be heard, so it lives on a branch of its own.
//! `cargo run --release -p translator --example first_song -- first-song.wav`
use common::*;
use song::{Id, Kind, Part, Step, Value};
use std::f32::consts::TAU;
use std::io::Write;

#[path = "../tests/common/mod.rs"]
mod common;

const BPM: f64 = 126.0;
/// 16 bars, and then room for the last sounds to end.
const BARS: f64 = 16.0;

/// A sound of this many seconds. `at` is given the time and some noise.
fn made(seconds: f32, mut at: impl FnMut(f32, f32) -> f32) -> Vec<[f32; 2]> {
    let mut dice = 1u32;
    let long = (seconds * RATE as f32) as usize;
    let sound = (0..long).map(|i| {
        dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (dice >> 8) as f32 / (1 << 23) as f32 - 1.0;
        let t = i as f32 / RATE as f32;
        let end = ((seconds - t) / 0.01).min(1.0);
        [at(t, noise) * end; 2]
    });
    sound.collect()
}

fn kick() -> Vec<[f32; 2]> {
    let mut turn = 0.0;
    made(0.45, |t, _| {
        turn += (47.0 + 120.0 * (-t * 35.0).exp() + 500.0 * (-t * 350.0).exp()) / RATE as f32;
        ((turn * TAU).sin() * 1.6).tanh() * (-t * 8.0).exp() * (t * 2_000.0).min(1.0)
    })
}

/// Noise with its lows taken away, so many times.
fn hiss(seconds: f32, falls: f32, by: f32) -> Vec<[f32; 2]> {
    let mut low = [0.0; 3];
    made(seconds, |t, noise| {
        let mut x = noise;
        for low in &mut low {
            *low += (x - *low) * by;
            x -= *low;
        }
        x * (-t * falls).exp()
    })
}

fn clap() -> Vec<[f32; 2]> {
    let (mut low, mut band) = (0.0, 0.0);
    made(0.3, |t, noise| {
        low += (noise - low) * 0.12;
        band += (noise - low - band) * 0.3;
        // Three hands, and then the room.
        let hands = [0.0, 0.011, 0.022].map(|at| {
            if t < at {
                0.0
            } else {
                (-(t - at) * 220.0).exp()
            }
        });
        band * (hands.iter().sum::<f32>() + 0.5 * (-t * 18.0).exp())
    })
}

/// Tones that don't fit together, as in a struck bar.
fn metal() -> Vec<[f32; 2]> {
    made(1.2, |t, _| {
        let tones = [523.0, 1_187.0, 1_733.0, 2_741.0, 3_989.0];
        let all = tones
            .iter()
            .enumerate()
            .map(|(i, hz)| (t * hz * TAU).sin() * (-t * (4.0 + 3.0 * i as f32)).exp());
        all.sum::<f32>() * 0.2 * (t * 1_000.0).min(1.0)
    })
}

/// Moves a cable of the track's own path, so that what's given comes between.
fn between(desk: &mut Desk, from: Id, to: Id, node: Id) {
    let records = desk.song.records();
    let joins = |cable: &Id| {
        let cable = records.get(*cable).unwrap();
        cable.get("from").and_then(Value::id) == Some(from)
    };
    let cable = records.naming_of(to, Kind::Cable).find(joins).unwrap();
    desk.set(cable, "to", node);
    desk.cable(node, to);
}

/// A sampler in a box of its own, that plays each hit to its end.
fn drum(desk: &mut Desk, track: Id, name: &str, sound: Vec<[f32; 2]>, note: i64, db: f64) {
    let sample = desk.sample(name, sound, &[("root", (note as f64).into())]);
    let end = [("until", "The end".into()), ("velocity", 60.0.into())];
    let kit = desk.node(
        track,
        "notes",
        &[
            &end[..],
            &[("lowest", note.into()), ("highest", note.into())],
        ]
        .concat(),
    );
    let sampler = desk.node(kit, "sampler", &[("level", db.into())]);
    desk.entry(sampler, "samples", Some(1.0), &[("sample", sample.into())]);
    desk.cable(sampler, kit);
    let mute = desk.own(track, Part::Mute);
    desk.cable(kit, mute);
}

/// A box with one or more saws through a filter that opens with each note. Gives the box and its filter.
fn synth(
    desk: &mut Desk,
    track: Id,
    saws: &[f64],
    cutoff: f64,
    opens: f64,
    more: Fields,
) -> (Id, Id) {
    let kit = desk.node(track, "notes", more);
    let set = [("cutoff", cutoff.into()), ("resonance", 35.0.into())];
    let filter = desk.node(kit, "filter", &set);
    for tune in saws {
        let level = -9.0 - 10.0 * (saws.len() as f64).log10();
        let saw = desk.node(
            kit,
            "saw",
            &[("tune", (*tune).into()), ("level", level.into())],
        );
        desk.cable(saw, filter);
    }
    let falls = [("attack", 1.0.into()), ("decay", 220.0.into())];
    let envelope = desk.node(kit, "envelope", &falls);
    desk.moves(envelope, filter, "cutoff", opens);
    desk.cable(filter, kit);
    (kit, filter)
}

fn song(desk: &mut Desk) {
    let start = desk.song.records().of(Kind::Tempo).next().unwrap().0;
    desk.set(start, "bpm", BPM);
    let all = BARS * 4.0;

    let kicks = desk.track("Kick");
    drum(desk, kicks, "kick.wav", kick(), 36, -5.0);
    let clip = desk.clip(kicks, 0.0, all, 4.0, 0.0);
    desk.notes(clip, &[0.0, 1.0, 2.0, 3.0].map(|at| (at, 0.96, 36, 127)));

    let drums = desk.track("Drums");
    drum(desk, drums, "hat.wav", hiss(0.09, 60.0, 0.5), 42, -9.0);
    drum(desk, drums, "open.wav", hiss(0.32, 12.0, 0.5), 46, -14.0);
    drum(desk, drums, "clap.wav", clap(), 39, -5.0);
    let clip = desk.clip(drums, 8.0, all - 8.0, 4.0, 0.0);
    let hats = (0..16)
        .filter(|i| i % 4 != 2)
        .map(|i| (f64::from(i) / 4.0, 0.2, 42, 60 + 20 * (i64::from(i) % 3)));
    let open = [0.5, 1.5, 2.5, 3.5].map(|at| (at, 0.6, 46, 100));
    let claps = [(1.0, 0.65, 39, 110), (3.0, 0.65, 39, 120)];
    desk.notes(clip, &hats.chain(open).chain(claps).collect::<Vec<_>>());

    // The bass answers the kick, and dips under it.
    let bass = desk.track("Bass");
    let one = [("play", "Mono".into()), ("release", 40.0.into())];
    let (box_, low) = synth(desk, bass, &[0.0], 140.0, 26.0, &one);
    let duck = [
        ("threshold", (-34.0).into()),
        ("ratio", 8.0.into()),
        ("attack", 1.0.into()),
        ("release", 110.0.into()),
    ];
    let duck_bass = desk.node(bass, "compressor", &duck);
    desk.cable(box_, duck_bass);
    let mute = desk.own(bass, Part::Mute);
    desk.cable(duck_bass, mute);
    desk.join(kicks, "raw", duck_bass, "trigger", None);
    let clip = desk.clip(bass, 0.0, all, 8.0, 0.0);
    let line = [
        (0.5, 33, 100),
        (0.75, 33, 80),
        (1.5, 33, 110),
        (2.75, 36, 90),
        (3.5, 33, 110),
    ];
    let again = [
        (4.5, 33, 100),
        (4.75, 33, 80),
        (5.5, 33, 110),
        (6.75, 31, 90),
        (7.5, 40, 110),
    ];
    desk.notes(
        clip,
        &line
            .into_iter()
            .chain(again)
            .map(|(at, key, vel)| (at, 0.22, key, vel))
            .collect::<Vec<_>>(),
    );

    // One short minor chord, off the beat.
    let chords = desk.track("Chord");
    let short = [("release", 90.0.into()), ("voices", 8i64.into())];
    let (box_, high) = synth(desk, chords, &[-0.07, 0.07], 320.0, 30.0, &short);
    let duck_chords = desk.node(chords, "compressor", &duck);
    desk.cable(box_, duck_chords);
    let mute = desk.own(chords, Part::Mute);
    desk.cable(duck_chords, mute);
    desk.join(kicks, "raw", duck_chords, "trigger", None);
    let clip = desk.clip(chords, 16.0, all - 16.0, 16.0, 0.0);
    let hits = [(1.5, 57), (4.75, 57), (9.5, 57), (12.75, 55)];
    let notes = hits
        .iter()
        .flat_map(|(at, root)| [0, 3, 7, 10].map(|up| (*at, 0.35, root + up, 95)));
    desk.notes(clip, &notes.collect::<Vec<_>>());
    let level = desk.own(chords, Part::Level);
    desk.set(level, "set.level", -5.0);

    // The chord is sent to a track that catches the last of each four bars and says it again and again.
    let echo = desk.track("Echo");
    let [feed, a, b] = [Kind::Node, Kind::Cable, Kind::Cable].map(|kind| desk.song.new_id(kind));
    let is = [
        ("in", chords.into()),
        ("is", "feed".into()),
        ("name", "To the echo".into()),
        ("on", true.into()),
        ("set.level", (-4.0).into()),
    ];
    desk.edit(vec![
        Step::make(feed, is),
        Step::make(
            a,
            [
                ("from", level.into()),
                ("to", feed.into()),
                ("into", "sound".into()),
            ],
        ),
        Step::make(b, [("from", feed.into()), ("to", echo.into())]),
    ]);
    let again = desk.node(
        echo,
        "stutter",
        &[("slice", 0.75.into()), ("fade", 25.0.into())],
    );
    let [arrives, mute] = [Part::In, Part::Mute].map(|part| desk.own(echo, part));
    between(desk, arrives, mute, again);
    let fills: Vec<_> = (1..4)
        .flat_map(|n| {
            let at = f64::from(n) * 16.0;
            [(at + 12.75, true, "hold"), (at + 16.0, false, "hold")]
        })
        .collect();
    // Before its first point a curve is what that point says, so it has to say that it's off.
    let fills = [vec![(0.0, false, "hold")], fills].concat();
    desk.curve(None, again, "hold", &fills);

    // Now and then, one struck bar.
    let bar = desk.track("Metal");
    drum(desk, bar, "metal.wav", metal(), 60, -13.0);
    let clip = desk.clip(bar, 32.0, all - 32.0, 12.0, 0.0);
    desk.notes(
        clip,
        &[
            (2.25, 2.5, 60, 100),
            (6.75, 0.24, 63, 70),
            (7.0, 2.5, 60, 50),
        ],
    );
    let level = desk.own(bar, Part::Level);
    desk.set(level, "set.pan", 35.0);

    // One knob opens the bass and the chord, by way of another. It turns all through the song.
    let energy = desk.node(Id::SONG, "macro", &[]);
    let bright = desk.node(Id::SONG, "macro", &[]);
    desk.moves(energy, bright, "value", 100.0);
    desk.moves(bright, high, "cutoff", 26.0);
    desk.moves(energy, low, "cutoff", 12.0);
    let turns = [
        (0.0, 0.0, "hold"),
        (16.0, 0.0, "line"),
        (48.0, 100.0, "line"),
        (60.0, 60.0, "hold"),
    ];
    desk.curve(None, energy, "value", &turns);
}

fn main() {
    let name = std::env::args().nth(1).expect("where to put the sound");
    let mut desk = Desk::default();
    song(&mut desk);
    println!(
        "{} records, {} changes",
        desk.song.records().len(),
        desk.song.since(0).count()
    );
    let beat = 60.0 / BPM * f64::from(RATE);
    let sound = desk.hear(0.0, ((BARS * 4.0 + 6.0) * beat) as usize);
    measure(&sound, beat);
    std::fs::write(&name, wav(&sound)).unwrap();
    println!("{name}: {:.1} s", sound.len() as f64 / f64::from(RATE));
    let records = desk.song.records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    let echo = tracks.find(|id| records.name(*id) == Some("Echo")).unwrap();
    let mute = desk.own(echo, Part::Mute);
    drop(tracks);
    let muted = desk.set(mute, "set.mute", true);
    let without = desk.hear(0.0, sound.len());
    let apart: Vec<_> = sound
        .iter()
        .zip(&without)
        .map(|(a, b)| [a[0] - b[0], a[1] - b[1]])
        .collect();
    println!("\nWhat the echo adds, quarter beat by quarter beat from beat 28");
    for i in 0..24 {
        let [from, to] = [i, i + 1].map(|i| ((28.0 + f64::from(i) / 4.0) * beat) as usize);
        let loud = apart[from..to].iter().fold(0f32, |m, x| m.max(x[0].abs()));
        print!(" {loud:.3}");
    }
    println!();
    desk.undo(muted);
    // Each track by itself, to measure what one part does.
    for track in ["Kick", "Bass", "Metal", "Chord"] {
        let records = desk.song.records();
        let tracks: Vec<Id> = records.of(Kind::Track).map(|(id, _)| id).collect();
        let others: Vec<Id> = tracks
            .into_iter()
            .filter(|id| *id != Id::MAIN && records.name(*id) != Some(track))
            .collect();
        let steps = others
            .iter()
            .map(|id| Step::set(desk.own(*id, Part::Mute), "set.mute", true));
        let muted = desk.edit(steps.collect());
        let alone = desk.hear(0.0, sound.len());
        println!("\n{track} alone");
        measure(&alone, beat);
        let begins: Vec<String> = begins(&alone, beat)
            .iter()
            .take(12)
            .map(|x| format!("{x:.2}"))
            .collect();
        println!("  sounds begin at beats {}", begins.join(" "));
        if track == "Bass" {
            // While the filter closes, the wave comes a little later each time. So keep the filter still.
            let cables = desk.song.records().of(Kind::Cable);
            let swept = cables.filter(|(_, cable)| cable.get("amount") == Some(&26.0.into()));
            let steps = swept.map(|(id, _)| Step::set(id, "amount", 0.0)).collect();
            let stilled = desk.edit(steps);
            let alone = desk.hear(0.0, sound.len());
            desk.undo(stilled);
            for (at, key) in [(0.5, 33), (1.5, 33), (6.75, 31), (7.5, 40)] {
                let want = 440.0 * 2f64.powf((f64::from(key) - 69.0) / 12.0);
                println!(
                    "  at beat {at} it's {:.2} Hz, and {key} is {want:.2}",
                    pitch(&alone, (at + 0.02) * beat)
                );
            }
        }
        desk.undo(muted);
    }
}

/// How often a wave comes again in the next 90 ms, between 40 and 120 times a second.
fn pitch(sound: &[[f32; 2]], from: f64) -> f64 {
    let from = from as usize;
    let long = 2_600;
    let same = |ago: usize| -> f64 {
        let pairs =
            (from..from + long).map(|i| (f64::from(sound[i][0]), f64::from(sound[i + ago][0])));
        let (both, a, b) = pairs.fold((0.0, 0.0, 0.0), |(x, y, z), (a, b)| {
            (x + a * b, y + a * a, z + b * b)
        });
        both / (a * b).sqrt().max(1e-12)
    };
    let best = (400..1_200)
        .max_by(|a, b| same(*a).total_cmp(&same(*b)))
        .unwrap();
    f64::from(RATE) / best as f64
}

fn measure(sound: &[[f32; 2]], beat: f64) {
    let all = sound.as_flattened();
    let loudest = all.iter().fold(0f32, |m, x| m.max(x.abs()));
    let last = sound
        .iter()
        .rposition(|x| x[0].abs().max(x[1].abs()) > 1e-4);
    let steps = sound.windows(2).map(|w| (w[1][0] - w[0][0]).abs());
    let step = steps
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    println!(
        "  loudest point {:.2} dB, biggest step between two samples {:.3} at beat {:.3}",
        20.0 * loudest.log10(),
        step.1,
        step.0 as f64 / beat
    );
    println!(
        "  last heard at beat {:.2}",
        last.unwrap_or(0) as f64 / beat
    );
}

/// Where the sound goes from quiet to loud.
fn begins(sound: &[[f32; 2]], beat: f64) -> Vec<f64> {
    let piece = 240; // 5 ms
    let loud: Vec<f32> = sound
        .chunks(piece)
        .map(|c| c.iter().fold(0f32, |m, x| m.max(x[0].abs())))
        .collect();
    let mut found = vec![];
    let mut last = -10i64;
    for i in 1..loud.len() {
        if loud[i] > 0.01 && loud[i] > loud[i.saturating_sub(4)] * 3.0 && i as i64 - last > 8 {
            found.push((i * piece) as f64 / beat);
            last = i as i64;
        }
    }
    found
}

/// 24 bits, left and right.
fn wav(sound: &[[f32; 2]]) -> Vec<u8> {
    let bytes = (sound.len() * 6) as u32;
    let mut out = vec![];
    out.write_all(b"RIFF").unwrap();
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1u16, 2].iter().flat_map(|x| x.to_le_bytes()));
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 6).to_le_bytes());
    out.extend([6u16, 24].iter().flat_map(|x| x.to_le_bytes()));
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    for x in sound.as_flattened() {
        let x = (x.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
        out.extend(&x.to_le_bytes()[..3]);
    }
    out
}
