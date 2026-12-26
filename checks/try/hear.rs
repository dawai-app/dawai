//! Plays any node to a WAV, and says what it costs to run:
//!
//! `cargo run --release -p nodes --example hear -- compressor threshold=-30`
//!
//! Nothing here names a node. What it's given comes from what it says it takes.
use kit::describe::{Def, Gives, Input, Runs, Setting, Unit, find, nodes};
use kit::engine::{Cell, Given, Row, Runner, mix};
use kit::*;
use nodes as _;
use std::hint::black_box;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

/// What `Try` plays at: samples in a second, and beats.
const RATE: usize = 48_000;
const BEATS_A_SECOND: f64 = 2.0;
/// How long it plays, in beats.
const LONG: f64 = 8.0;
/// The keys a node that takes notes is given, spread evenly over that time. Each is held for half of its share.
const KEYS: [f32; 4] = [45.0, 57.0, 64.0, 60.0];

fn main() -> ExitCode {
    let words: Vec<_> = std::env::args().skip(1).collect();
    match hear(&words) {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(wrong) => {
            eprintln!("{wrong}");
            ExitCode::FAILURE
        }
    }
}

fn hear(words: &[String]) -> Result<String, String> {
    let all = || {
        nodes()
            .iter()
            .map(|def| def.id)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let Some((id, given)) = words.split_first() else {
        return Err(format!(
            "Which node? For example: cargo run --release -p nodes --example hear -- lfo cycle=2\nThere are: {}",
            all()
        ));
    };
    let def = find(id).ok_or_else(|| format!("There's no node \"{id}\". There are: {}", all()))?;
    let given = given
        .iter()
        .map(|word| read(def, word))
        .collect::<Result<Vec<_>, _>>()?;
    if def.holds_nodes {
        return Ok(format!(
            "{} only holds other nodes, and the engine does its work. So by itself there's nothing to hear or measure.",
            def.name
        ));
    }
    let set = values(def, &given);
    let sound = play(def, &given);
    if !sound.iter().flatten().all(|x| x.is_finite()) {
        return Err(format!(
            "{id}: something that isn't a number came out, so no file was written"
        ));
    }
    let loudest = sound
        .iter()
        .flatten()
        .fold(0f32, |most, x| most.max(x.abs()));
    let path = save(id, &sound)?;

    let settings: Vec<_> = def
        .settings
        .iter()
        .zip(&set)
        .filter(|(s, _)| s.unit != Unit::Sample)
        .map(|(s, x)| format!("{} {}", s.id, s.written(*x)))
        .collect();
    let settings = if settings.is_empty() {
        "none".into()
    } else {
        settings.join(", ")
    };
    let loudness = if loudest == 0.0 {
        "all of it silent".into()
    } else {
        format!("{:.1} dB at its loudest", 20.0 * loudest.log10())
    };
    let too_loud = if loudest > 1.0 {
        ". That's over full level, so the file is cut off there and sounds rougher than the node"
    } else {
        ""
    };
    Ok(format!(
        "{}: {}\nSettings: {settings}\nGiven: {}\nWrote {}: {:.1} s, {loudness}{too_loud}\nCost: {}",
        def.name,
        def.about,
        what_it_is_given(def),
        path.display(),
        sound.len() as f64 / RATE as f64,
        cost(def, &set, 20)
    ))
}

/// One `id=value`: which setting, and what to set it to. A choice or a switch goes by its name, or its number.
fn read(def: &Def, word: &str) -> Result<(usize, f32), String> {
    let (id, value) = word
        .split_once('=')
        .ok_or_else(|| format!("\"{word}\" isn't a setting. Write it as id=value"))?;
    let Some(place) = def.settings.iter().position(|s| s.id == id) else {
        let all: Vec<_> = def.settings.iter().map(|s| s.id).collect();
        let has = if all.is_empty() {
            "none".into()
        } else {
            all.join(", ")
        };
        return Err(format!("{} has no setting \"{id}\". It has: {has}", def.id));
    };
    let s = &def.settings[place];
    let x = match s.choices.iter().position(|name| name.eq_ignore_ascii_case(value)) {
        Some(at) => at as f32,
        None if s.unit == Unit::Level && value == "off" => s.lowest,
        None => value.parse().map_err(|_| {
            if s.choices.is_empty() {
                format!("{id}={value}: write the number alone, in the setting's own unit. It starts at {}", s.start)
            } else {
                format!("{id} is one of {}, not \"{value}\"", s.choices.join(", "))
            }
        })?,
    };
    s.check(x)?;
    Ok((place, x))
}

/// Every setting's value: where it starts, then `test_with`, then what was asked for. `Try` does the same.
fn values(def: &Def, given: &[(usize, f32)]) -> Vec<f32> {
    let mut set: Vec<_> = def.settings.iter().map(|s| s.start).collect();
    for (id, value) in def.test_with {
        if let Some(place) = def.settings.iter().position(|s| s.id == *id) {
            set[place] = value();
        }
    }
    for (place, x) in given {
        set[*place] = *x;
    }
    set
}

fn what_it_is_given(def: &Def) -> String {
    let mut all = vec![];
    if def.takes(Input::Notes) {
        all.push("four notes, each held for a beat");
    }
    if def.takes(Input::Sound) {
        all.push("music, which stops after three quarters of the time");
    }
    if def.takes(Input::Trigger) {
        all.push("a kick on every beat of its trigger");
    }
    if def.gives != Gives::Sound {
        all.push(
            "a steady tone to move. What you hear is that tone, up to an octave higher or lower",
        );
    }
    if all.is_empty() {
        all.push("nothing");
    }
    all.join(", and ")
}

/// A short tune, brighter on the left, with every other note quiet. It stops before the end, so an echo or anything else
/// that goes on can be heard by itself.
fn music(t: f64) -> [f32; 2] {
    const TUNE: [f64; 8] = [110.0, 220.0, 261.63, 329.63, 87.31, 174.61, 261.63, 349.23];
    let step = t * BEATS_A_SECOND * 2.0;
    if !(0.0..LONG * 0.75).contains(&(t * BEATS_A_SECOND)) {
        return [0.0; 2];
    }
    let (note, since) = (step as usize, step.fract() / BEATS_A_SECOND / 2.0);
    let loud = if note.is_multiple_of(2) { 0.4 } else { 0.1 };
    // Up in 2 ms, and gone by the next note, so that neither end clicks.
    let shape = (since / 0.002).min(1.0) * (-since * 8.0).exp() * ((0.25 - since) / 0.01).min(1.0);
    let part = |n: f64| (since * TUNE[note % 8] * n * std::f64::consts::TAU).sin() / n;
    let (dull, bright) = (
        part(1.0) + part(2.0),
        part(3.0) + part(4.0) + part(5.0) + part(7.0),
    );
    [bright + dull * 0.8, bright * 0.5 + dull].map(|side| (side * shape * loud) as f32)
}

/// A kick on every beat.
fn kick(t: f64) -> f32 {
    let since = (t * BEATS_A_SECOND).rem_euclid(1.0) / BEATS_A_SECOND;
    ((since * 55.0 * std::f64::consts::TAU).sin() * (-since * 18.0).exp()) as f32
}

/// Left and right, for every sample.
fn play(def: &Def, given: &[(usize, f32)]) -> Vec<[f32; 2]> {
    let mut node = Try::node(def.id);
    for (place, x) in given {
        node = node.set(def.settings[*place].id, *x);
    }
    if def.takes(Input::Trigger) {
        node = node.trigger_wave(kick);
    }
    let from = |start: f64| {
        if def.takes(Input::Sound) {
            node.stereo(move |t| music(t + start / BEATS_A_SECOND))
        } else {
            node.clone()
        }
    };
    if !def.takes(Input::Notes) {
        return listen(def, &from(0.0).play(LONG));
    }
    // `Try` plays one note, so each is played by itself and they're put end to end.
    let share = LONG / KEYS.len() as f64;
    let mut all = vec![];
    for (n, key) in KEYS.into_iter().enumerate() {
        let start = n as f64 * share;
        let one = from(start)
            .jump_to(start)
            .note(key, share / 2.0)
            .play(share);
        let mut sound = listen(def, &one);
        if def.gives == Gives::Sound {
            // A Notes box fades a note once it's let go. This does too, but slowly, so that what the node does then can
            // be heard. One that says when it has finished ends by itself.
            let long = sound.len();
            for (i, both) in sound.iter_mut().enumerate() {
                let by = match one.finished {
                    Some(end) => (i < end) as u8 as f32,
                    None => ((long - i) as f32 / (long as f32 / 2.0)).min(1.0),
                };
                *both = both.map(|x| x * by);
            }
        }
        all.extend(sound);
    }
    all
}

/// A control makes no sound, so a tone is moved by it.
fn listen(def: &Def, heard: &Heard) -> Vec<[f32; 2]> {
    if def.gives == Gives::Sound {
        return heard
            .sound
            .iter()
            .zip(&heard.right)
            .map(|(l, r)| [*l, *r])
            .collect();
    }
    let mut turn = 0f64;
    let tone = |x: &f32| {
        turn = (turn + 220.0 * 2f64.powf(*x as f64) / RATE as f64).fract();
        [(turn * std::f64::consts::TAU).sin() as f32 * 0.3; 2]
    };
    heard.control.iter().map(tone).collect()
}

/// Writes it beside whatever else was built, in `target/hear`.
fn save(id: &str, sound: &[[f32; 2]]) -> Result<PathBuf, String> {
    // This program is target/release/examples/hear.
    let program =
        std::env::current_exe().map_err(|e| format!("can't tell where target is: {e}"))?;
    let target = program
        .ancestors()
        .nth(3)
        .ok_or("can't tell where target is")?;
    let folder = target.join("hear");
    let path = folder.join(format!("{id}.wav"));
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(&path, wav(sound)))
        .map_err(|e| format!("can't write {}: {e}", path.display()))?;
    Ok(path)
}

/// A WAV of 16-bit stereo: 44 bytes that say so, then the samples.
fn wav(sound: &[[f32; 2]]) -> Vec<u8> {
    const EACH: u16 = 4; // bytes for one sample of both sides
    let long = sound.len() as u32 * EACH as u32;
    let mut file = Vec::with_capacity(44 + long as usize);
    file.extend(b"RIFF");
    file.extend((36 + long).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes()); // how long this part is
    file.extend(1u16.to_le_bytes()); // plain numbers
    file.extend(2u16.to_le_bytes()); // sides
    file.extend((RATE as u32).to_le_bytes());
    file.extend((RATE as u32 * EACH as u32).to_le_bytes());
    file.extend(EACH.to_le_bytes());
    file.extend(16u16.to_le_bytes()); // bits
    file.extend(b"data");
    file.extend(long.to_le_bytes());
    for x in sound.iter().flatten() {
        file.extend(((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    file
}

/// What it costs, in words. The more times it's timed, the surer it is.
fn cost(def: &Def, set: &[f32], times: usize) -> String {
    let rate = SampleRate(RATE as f32);
    let one = time(def, set, &mut *(def.one)(rate), times);
    let eight = match def.eight {
        Some(eight) => {
            let all = time(def, set, &mut *eight(rate), times);
            format!("{all:.1} ns for eight together, {:.1} ns each", all / 8.0)
        }
        None => "it never runs as eight, because it can't go in a Notes box".into(),
    };
    let unsure = if cfg!(debug_assertions) {
        "\nThis build isn't optimised, so that cost means nothing. For the real one, run it with --release"
    } else {
        ""
    };
    format!("{one:.1} ns a sample for one voice; {eight}{unsure}")
}

/// How many ns it takes for each sample, all its voices together, with its settings standing still. It's run as the
/// engine would, not through `Try`, which takes far longer than most nodes. The quickest time is the one least disturbed
/// by whatever else the computer is doing.
fn time<const V: usize>(def: &Def, set: &[f32], runner: &mut dyn Runner<V>, times: usize) -> f64 {
    let recording = recording();
    let given: Vec<Given<V>> = def
        .settings
        .iter()
        .zip(set)
        .map(|(s, x)| match s.unit {
            Unit::Sample => Given::sample(Some(&recording)),
            _ => Given::still(s.gets(Wide::all(*x))),
        })
        .collect();
    let cell = |s: &Setting| match s.unit {
        Unit::Sample => Cell::Sample(Some(&recording)),
        Unit::Text => Cell::Text("Test"),
        _ => Cell::Number(std::env::var(format!("LIST_{}", s.id)).map_or(s.start, |x| x.parse().unwrap())),
    };
    let cells: Option<Vec<_>> = def
        .list
        .as_ref()
        .map(|list| list.each.iter().map(cell).collect());
    let list: Vec<_> = cells.iter().map(|values| Row { id: 1, values }).collect();

    // Made beforehand, so that making them isn't timed.
    let blocks = RATE / BLOCK;
    let made = |f: &dyn Fn(f64) -> [f32; 2]| -> Vec<Sound<V>> {
        let stereo = |i: usize| {
            let [left, right] = f(i as f64 / RATE as f64).map(Wide::all);
            Stereo { left, right }
        };
        (0..blocks)
            .map(|b| std::array::from_fn(|i| stereo(b * BLOCK + i)))
            .collect()
    };
    let sound = def.takes(Input::Sound).then(|| made(&music));
    let trigger = def.takes(Input::Trigger).then(|| made(&|t| [kick(t); 2]));
    let notes = def.takes(Input::Notes);
    let in_box = notes && def.runs == Runs::Either;
    let each = BEATS_A_SECOND / RATE as f64;

    // One second of it. Without the node, it's what all the rest costs, to be taken away.
    let second = |mut runner: Option<&mut dyn Runner<V>>| {
        let start = Instant::now();
        for b in 0..blocks {
            let mut io = Io::quiet();
            if let Some(sound) = &sound {
                io.sound = sound[b];
            }
            io.trigger = trigger.as_ref().map(|trigger| &trigger[b]);
            io.beats = (each * BLOCK as f64) as f32;
            io.song = Clock {
                beat: [(b * BLOCK) as f64 * each; V],
                each,
            };
            io.age = io.song;
            io.jumped = b == 0 && !in_box;
            io.seed(
                std::array::from_fn(|v| mix(v as u32, 1)),
                [b as u32; V],
                SampleRate(RATE as f32),
            );
            if notes {
                // A new note on every beat, so a recording that ends doesn't make it look cheap.
                let age = io.song.beat[0].fract();
                let first = b % (blocks / BEATS_A_SECOND as usize) == 0;
                if in_box {
                    io.age.beat = [age; V];
                }
                io.note.number = Wide(std::array::from_fn(|v| 57.0 + v as f32));
                io.note.pitch = Value::sliding(io.note.number, io.note.number);
                io.note.velocity = Wide::all(0.8);
                io.note.held = Which([age < 0.5; V]);
                io.note.luck = Wide::all(0.5);
                io.started = Which([first; V]);
                if let Some(runner) = runner.as_mut().filter(|_| first && in_box) {
                    runner.clear_voices(Which::ALL);
                }
            }
            if let Some(runner) = &mut runner {
                runner.play(black_box(&given), black_box(&list), &mut io);
            }
            black_box(&io);
        }
        start.elapsed().as_secs_f64() * 1e9 / (blocks * BLOCK) as f64
    };
    let (mut with, mut without) = (f64::MAX, f64::MAX);
    for _ in 0..times {
        with = with.min(second(Some(&mut *runner)));
        without = without.min(second(None));
    }
    (with - without).max(0.0)
}

/// One second of a tone, for a `Sample`.
fn recording() -> Audio {
    let tone = |i: usize| (i as f32 / RATE as f32 * 220.0 * TAU).sin() * 0.5;
    Audio {
        rate: RATE as f32,
        root: 57.0,
        beats: None,
        loops: None,
        sound: (0..RATE).map(|i| [tone(i); 2]).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    choices!(Shape: Round, Rough = "Very rough");

    // No node in main takes notes yet. This also has the other things that need care: a recording and a list.
    node! {
        id: "a_test_voice", name: "A test voice",
        about: "Plays a tone for each note.",
        takes: [notes],
        gives: Sound,
        settings: {
            shape: Choice(Shape) = Shape::Round, "Its shape.";
            level: Level(-60.0..6.0) = -6.0, "How loud it is.";
            tape: Sample = (), "A recording.";
        }
        list rows: "Its rows." {
            name: Text = "", "What it's called.";
            tape: Sample = (), "A recording.";
        }
    }

    pub struct State<const V: usize> {
        turn: Wide<V>,
    }

    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;

        fn new(_: SampleRate) -> Self {
            State { turn: Wide::ZERO }
        }

        fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
            let there = set.tape.is_some() && set.rows.iter().all(|row| row.tape.is_some());
            for i in 0..BLOCK {
                let hz = ((io.note.pitch.at(i) - 69.0) / 12.0).pow2() * 440.0;
                self.turn = (self.turn + hz / RATE as f32).fract();
                let wave = match set.shape.at(i) {
                    Shape::Round => (self.turn * TAU).sin(),
                    Shape::Rough => self.turn * 2.0 - 1.0,
                };
                io.sound[i] = Stereo::both(wave * set.level.at(i) * there as u8 as f32);
            }
        }

        fn clear(&mut self, which: Which<V>) {
            self.turn.clear(which);
        }
    }

    /// Gives back what it was given: the trigger is added on the left.
    mod inputs {
        use kit::*;

        node! {
            id: "test_inputs", name: "Test inputs", about: "Gives back what comes in.",
            takes: [sound, trigger], gives: Sound, settings: {}
        }

        pub struct State<const V: usize>;

        impl<const V: usize> Node<V> for State<V> {
            type Settings<'a> = Settings<'a, V>;

            fn new(_: SampleRate) -> Self {
                State
            }

            fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
                for i in 0..BLOCK {
                    if let Some(trigger) = io.trigger {
                        io.sound[i].left += trigger[i].left;
                    }
                }
            }
        }
    }

    mod control {
        use kit::*;

        node! {
            id: "test_control", name: "Test control", about: "Gives one number.",
            takes: [], gives: Control,
            settings: { value: Percent(-100.0..100.0) = 0.0, "The number."; }
        }

        pub struct State<const V: usize>;

        impl<const V: usize> Node<V> for State<V> {
            type Settings<'a> = Settings<'a, V>;

            fn new(_: SampleRate) -> Self {
                State
            }

            fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
                io.control = set.value.end() / 100.0;
            }
        }
    }

    /// How often it goes up through 0 on the left in one second.
    fn hz(sound: &[[f32; 2]]) -> f32 {
        let ups = sound.windows(2).filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0);
        ups.count() as f32 * RATE as f32 / sound.len() as f32
    }

    #[test]
    fn music_and_the_kick_arrive_on_their_own_sides() {
        for (i, [left, right]) in play(find("test_inputs").unwrap(), &[])
            .into_iter()
            .enumerate()
        {
            let t = i as f64 / RATE as f64;
            let [music_left, music_right] = music(t);
            assert_eq!(
                [left, right],
                [music_left + kick(t), music_right],
                "at {t} s"
            );
        }
        let far =
            |f: &dyn Fn(f64) -> f32| (0..RATE).any(|i| f(i as f64 / RATE as f64).abs() > 0.05);
        assert!(far(&kick), "the kick is next to silent");
        assert!(
            far(&|t| music(t)[0] - music(t)[1]),
            "both sides of the music are the same"
        );
    }

    #[test]
    fn a_control_moves_the_tone_by_up_to_an_octave() {
        let def = find("test_control").unwrap();
        for (value, expected) in [(-100.0, 110.0), (0.0, 220.0), (100.0, 440.0)] {
            let heard = hz(&play(def, &[(0, value)])[..RATE]);
            assert!(
                (heard - expected).abs() < 2.0,
                "{value} %: {heard} Hz, not {expected}"
            );
        }
    }

    #[test]
    fn every_node_can_be_heard_and_measured() {
        let all = nodes();
        assert!(all.len() > 1, "no nodes were found");
        for def in all.into_iter().filter(|def| !def.holds_nodes) {
            let sound = play(def, &[]);
            assert_eq!(sound.len(), RATE * 4, "{}", def.id);
            let sum: f32 = sound.iter().flatten().map(|x| x.abs()).sum();
            assert!(
                sum.is_finite() && sum > 100.0,
                "{} made next to no sound: {sum}",
                def.id
            );
            let said = cost(def, &values(def, &[]), 1);
            assert!(
                said.contains("ns a sample for one voice"),
                "{}: {said}",
                def.id
            );
            assert_eq!(
                said.contains("eight together"),
                def.eight.is_some(),
                "{}",
                def.id
            );
            assert_eq!(said.contains("means nothing"), cfg!(debug_assertions));
        }
    }

    #[test]
    fn notes_are_played_one_after_another() {
        let sound = play(find("a_test_voice").unwrap(), &[]);
        for (n, key) in KEYS.into_iter().enumerate() {
            // The half second it's held.
            let held = &sound[n * RATE..n * RATE + RATE / 2];
            let (heard, expected) = (hz(held), 440.0 * 2f32.powf((key - 69.0) / 12.0));
            assert!(
                (heard - expected).abs() < 4.0,
                "note {n}: {heard} Hz, not {expected}"
            );
        }
    }

    #[test]
    fn settings_are_read_by_name_or_number() {
        let def = find("a_test_voice").unwrap();
        assert_eq!(read(def, "shape=very rough"), Ok((0, 1.0)));
        assert_eq!(read(def, "shape=1"), Ok((0, 1.0)));
        assert_eq!(read(def, "level=-12.5"), Ok((1, -12.5)));
        assert_eq!(read(def, "level=off"), Ok((1, -60.0)));
        for (word, says) in [
            ("level", "id=value"),
            ("loud=3", "It has: shape, level, tape"),
            ("level=-6dB", "the number alone"),
            ("level=20", "from off to 6 dB"),
            ("shape=Square", "Round, Very rough"),
            ("tape=1", "isn't a number"),
        ] {
            let wrong = read(def, word).unwrap_err();
            assert!(wrong.contains(says), "{word}: {wrong}");
        }
        let quiet = play(def, &[(1, -60.0)]);
        assert!(
            quiet.iter().flatten().all(|x| *x == 0.0),
            "level=off wasn't silent"
        );
        assert!(hear(&["no_such_node".into()]).unwrap_err().contains("lfo"));
    }

    #[test]
    fn the_file_says_what_is_in_it() {
        let file = wav(&[[0.0, 1.0], [-1.0, 2.0]]);
        let number = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap());
        assert_eq!(
            (&file[..4], &file[8..16], &file[36..40]),
            (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..])
        );
        assert_eq!(
            (number(4), number(24), number(28), number(40)),
            (44, 48_000, 192_000, 8)
        );
        assert_eq!(file[44..], [0, 0, 255, 127, 1, 128, 255, 127]);
    }
}
