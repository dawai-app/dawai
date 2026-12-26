//! What an edit costs while others wait. `cargo run --release -p stage --example stage_speed`
use song::*;
use stage::{Ask, Stage, When};
use std::sync::Arc;
use std::time::Instant;
use time::Ticks;

fn nodes() -> Arc<Nodes> {
    let level = Setting {
        id: "level",
        holds: Hold::Number {
            low: -60.0,
            high: 12.0,
        },
        scale: Scale::Evenly,
        start: Some(0.0.into()),
        unit: "db",
        fast: false,
        amount: None,
        written: Written::new(|x| format!("{x} dB")),
        amount_written: Written::new(|x| format!("{x} dB")),
    };
    let reel = Setting {
        id: "reel",
        holds: Hold::Recording,
        scale: Scale::Never,
        start: None,
        unit: "sample",
        ..level.clone()
    };
    let node = |id, settings| NodeInfo {
        id,
        gives_sound: true,
        inputs: vec!["sound"],
        settings,
        ..NodeInfo::default()
    };
    let mut all = vec![node("sampler", vec![level.clone(), reel])];
    all.extend(["in", "mute", "level", "out"].map(|id| node(id, vec![level.clone()])));
    Arc::new(Nodes::new(all).with_track(TrackNodes {
        arrives: "in",
        mute: "mute",
        level: "level",
        leaves: "out",
    }))
}

fn by(who: &str) -> By {
    By::new(&Who::new(who), 0, 1)
}

fn time(n: i64) -> Value {
    Value::Time(Ticks(n))
}

/// 30 tracks with a sampler and a clip of 200 notes each, playing.
fn playing() -> (Stage, Vec<Id>, Vec<Id>) {
    let mut song = Song::new(nodes());
    let (mut steps, mut samplers, mut notes) = (vec![], vec![], vec![]);
    for t in 0..30 {
        let (track, new) = song.new_track("Track", 1, f64::from(t));
        steps.extend(new);
        let sampler = song.new_id(Kind::Node);
        let fields = [
            ("in", track.into()),
            ("is", "sampler".into()),
            ("name", "Sampler".into()),
            ("on", true.into()),
        ];
        steps.push(Step::make(sampler, fields));
        samplers.push(sampler);
        let clip = song.new_id(Kind::Clip);
        let fields = [
            ("in", track.into()),
            ("name", "Clip".into()),
            ("loop", time(200 * 240)),
            ("from", time(0)),
            ("at", time(0)),
            ("for", time(400 * 240)),
        ];
        steps.push(Step::make(clip, fields));
        for n in 0..200 {
            let note = song.new_id(Kind::Note);
            let fields = [
                ("in", clip.into()),
                ("at", time(n * 240)),
                ("pitch", 60i64.into()),
                ("len", time(120)),
                ("vel", 100i64.into()),
            ];
            steps.push(Step::make(note, fields));
            notes.push(note);
        }
    }
    song.edit(steps, by("person")).unwrap();
    let mut stage = Stage::new(song, 48_000.0);
    stage.play();
    stage.play_to(100);
    (stage, samplers, notes)
}

/// 50 agents' edits, which each bring in a recording that isn't loaded, play it, and move a note to where the next
/// one's note is, so that they hang together if `together`.
fn waiting(stage: &mut Stage, samplers: &[Id], notes: &[Id], together: bool) {
    for n in (0..50).rev() {
        let sample = stage.make_steps(|song| song.new_id(Kind::Sample));
        let fields = [
            ("name", "Recording".into()),
            ("file", format!("{n}.wav").as_str().into()),
            ("channels", 2i64.into()),
            ("frames", 1_000i64.into()),
            ("rate", 48_000i64.into()),
        ];
        let at = Value::Time(Ticks(
            (n + 1) * 240 + if n == 49 || !together { 7 } else { 0 },
        ));
        let steps = vec![
            Step::make(sample, fields),
            Step::set(samplers[n as usize % 30], "set.reel", sample),
            Step::set(notes[n as usize], "at", at),
        ];
        stage.edit(steps, Ask::agent(by("agent"))).unwrap();
    }
}

fn knob(stage: &mut Stage, samplers: &[Id], what: &str) {
    let mut times: Vec<f64> = (0..50)
        .map(|n| {
            let level = vec![Step::set(
                samplers[20],
                "set.level",
                -f64::from(n % 50) - 1.0,
            )];
            let started = Instant::now();
            let asked = stage.edit(level, Ask::person(by("person"))).unwrap();
            let took = started.elapsed().as_secs_f64() * 1e3;
            assert!(asked.unwrap().landed.is_some());
            took
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!(
        "{what:70} usually {:.3} ms, at most {:.3} ms",
        times[25], times[49]
    );
}

/// Works out the list, a little at a time.
fn list(stage: &mut Stage) {
    let mut times = vec![];
    let started = Instant::now();
    loop {
        let began = Instant::now();
        let more = stage.work_on_the_list();
        times.push(began.elapsed().as_secs_f64() * 1e3);
        if !more {
            break;
        }
    }
    println!(
        "{:70} {:.3} ms in {} pieces, the longest {:.3} ms",
        "  and then the list",
        started.elapsed().as_secs_f64() * 1e3,
        times.len(),
        times.iter().copied().fold(0.0, f64::max)
    );
}

/// Moves for 4 seconds, one asked this many seconds after the last was, or once that's answered. After each there's one
/// piece of the list, and more until the next is asked.
fn stream(stage: &mut Stage, what: &str, apart: f64, move_another: impl Fn(&mut Stage, i64)) {
    let (mut moves, mut between, mut last) = (0, vec![], Instant::now());
    let started = Instant::now();
    while started.elapsed().as_secs_f64() < 4.0 {
        moves += 1;
        move_another(stage, 3 + moves % 100);
        loop {
            let before = stage.lists();
            let more = stage.work_on_the_list();
            if stage.lists() > before {
                between.push(last.elapsed().as_secs_f64());
                last = Instant::now();
            }
            let left = moves as f64 * apart - started.elapsed().as_secs_f64();
            if left <= 0.0 {
                break;
            }
            if !more {
                std::thread::sleep(std::time::Duration::from_secs_f64(left));
                break;
            }
        }
    }
    between.push(last.elapsed().as_secs_f64());
    println!(
        "  {what}: {moves} in 4 s, {} whole lists, at most {:.3} s apart",
        between.len() - 1,
        between.iter().copied().fold(0.0, f64::max)
    );
}

/// The same with 50 edits that wait, hanging together or each by itself.
fn try_with(together: bool) {
    let (mut stage, samplers, notes) = playing();
    knob(&mut stage, &samplers, "a person's knob, nothing waiting");
    waiting(&mut stage, &samplers, &notes, together);
    knob(
        &mut stage,
        &samplers,
        "and 50 agents' edits waiting for the next bar",
    );
    took(
        "the bar comes, and none of their recordings is loaded",
        || {
            stage.play_to(100_000);
        },
    );
    list(&mut stage);
    assert!(
        stage
            .waiting()
            .iter()
            .all(|w| w.held && !w.loading.is_empty())
    );
    knob(
        &mut stage,
        &samplers,
        "and all 50 held for their recordings",
    );
    // The place of the first note, which is only free once it has moved up.
    let mine = vec![Step::set(notes[199], "at", Value::Time(Ticks(0)))];
    let mut line = None;
    took(
        "a person moves a note to where others are to make room",
        || {
            let mine = stage.edit(mine, Ask::person(by("person"))).unwrap();
            line = mine.unwrap().waiting;
        },
    );
    let line = line.unwrap();
    println!(
        "  it waits for {} edits and {} recordings",
        line.needs.len(),
        line.loading.len()
    );
    list(&mut stage);
    let move_another = |stage: &mut Stage, by_much: i64| {
        let to = Value::Time(Ticks(199 * 240 + by_much));
        let other = vec![Step::set(notes[399], "at", to)];
        let other = stage.edit(other, Ask::person(by("person"))).unwrap();
        assert!(other.unwrap().landed.is_some());
    };
    took("a person moves another note, which lands", || {
        move_another(&mut stage, 3);
    });
    list(&mut stage);
    stream(&mut stage, "20 moves a second", 0.05, move_another);
    stream(&mut stage, "moves that never stop", 0.0, move_another);
    move_another(&mut stage, 3);
    took(
        "one recording loads before any of the list is worked out",
        || {
            stage.loaded(&["49.wav"]);
        },
    );
    list(&mut stage);
    took(
        "the other 49 load, one after another, and everything lands",
        || {
            for n in 0..49 {
                stage.loaded(&[&format!("{n}.wav")]);
            }
            stage.play_to(400_000);
        },
    );
    assert!(stage.waiting().is_empty() && stage.sound() == stage.song().records());
}

/// The list of those 50, with changes of a level beside them that wait for much later.
fn beside_levels(together: bool, levels: i64) {
    let (mut stage, samplers, notes) = playing();
    for n in 0..levels {
        let level = -(n % 50) as f64 - 1.0;
        let level = vec![Step::set(samplers[n as usize % 30], "set.level", level)];
        let ask = Ask::agent(by("agent")).at(When::AtBar(1_000));
        stage.edit(level, ask).unwrap();
    }
    waiting(&mut stage, &samplers, &notes, together);
    stage.play_to(100_000);
    let how = if together { "together" } else { "by itself" };
    println!("{levels} levels waiting, and 50 held, each {how}:");
    list(&mut stage);
}

/// 1,000 edits in one group, undone by one undo, or fewer that each have an undo of their own. What a window's list costs
/// each time it's sent.
fn undone(edits: usize, in_a_group: bool) {
    let (mut stage, _, notes) = playing();
    let soon = || Ask::agent(by("agent")).at(When::AtBar(3));
    let mut last = 0;
    for (n, note) in notes[..edits].iter().enumerate() {
        let ask = Ask {
            group: in_a_group.then(|| "later".into()),
            ..Ask::agent(by("agent")).at(When::AtBar(5))
        };
        // A rule could refuse this, so more has to be looked at than for a number.
        let at = Value::Time(Ticks(n as i64 % 200 * 240 + 7));
        let steps = vec![Step::set(*note, "at", at)];
        last = stage.edit(steps, ask).unwrap().unwrap().number;
        if !in_a_group {
            stage.undo(last, soon()).unwrap();
        }
    }
    if in_a_group {
        stage.undo(last, soon()).unwrap();
    }
    let how = if in_a_group {
        "in a group"
    } else {
        "each by itself"
    };
    println!(
        "{edits} edits undone {how}, {} lines:",
        stage.waiting().len()
    );
    took("  the list", || drop(stage.waiting()));
    let mut times: Vec<f64> = (0..50)
        .map(|_| {
            let started = Instant::now();
            std::hint::black_box(stage.unheard());
            started.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!(
        "{:70} usually {:.3} ms, at most {:.3} ms",
        "  and which of them nobody will hear", times[25], times[49]
    );
    let unheard = stage.unheard();
    let mut list = stage.waiting();
    list.retain(|line| !unheard.comes_to_nothing(line.number));
    assert_eq!(list, []);
}

/// "Stop agents" with this many of their edits waiting, each on another note or all on 20 of them. One in the middle also makes a
/// note that a person's waiting edit needs, if `needed`.
fn stopping(edits: usize, on_the_same: bool, needed: bool) {
    let (mut stage, _, notes) = playing();
    let much_later = When::AtBar(1_000);
    let clip = stage.song().records().get(notes[0]).unwrap().owner();
    for n in 0..edits {
        let note = notes[if on_the_same { n % 20 } else { n }];
        let at = time(n as i64 % 200 * 240 + 1 + (n / 20) as i64);
        let mut steps = vec![Step::set(note, "at", at)];
        let mine = stage.make_steps(|song| song.new_id(Kind::Note));
        if needed && n == edits / 2 {
            let fields = [
                ("in", clip.unwrap().into()),
                ("at", time(7)),
                ("pitch", 90i64.into()),
                ("len", time(120)),
                ("vel", 100i64.into()),
            ];
            steps.push(Step::make(mine, fields));
        }
        let who = by(["agent", "other"][n % 2]);
        stage.edit(steps, Ask::agent(who).at(much_later)).unwrap();
        if needed && n == edits / 2 {
            let louder = vec![Step::set(mine, "vel", 120i64)];
            let ask = Ask::person(by("person")).at(much_later);
            stage.edit(louder, ask).unwrap();
        }
    }
    let mut times: Vec<f64> = (0..21)
        .map(|_| {
            let mut stage = stage.clone();
            let started = Instant::now();
            let stopped = stage.stop_agents(by("person"), false).unwrap();
            let took = started.elapsed().as_secs_f64() * 1e3;
            // Where all are on the same notes, those before the one that stays can still go or not. Without it, all do.
            assert!(needed || stopped.cancelled.len() == edits, "{stopped:?}");
            assert!(!needed || !stopped.stays.is_empty());
            took
        })
        .collect();
    times.sort_by(f64::total_cmp);
    let on = if on_the_same {
        "on 20 notes"
    } else {
        "each on its own note"
    };
    let and = if needed {
        ", and a person's needs one"
    } else {
        ""
    };
    let what = format!("agents stopped with {edits} edits, {on}{and}");
    println!(
        "{what:70} usually {:.3} ms, at most {:.3} ms",
        times[10], times[20]
    );
}

/// A bar cleared on 200 tracks waits for a paste of 50,000 notes in the clips it cuts. What a knob costs meanwhile.
fn cleared() {
    const BAR: i64 = 3_840;
    let mut song = Song::new(nodes());
    let (mut steps, mut tracks, mut clips, mut samplers) = (vec![], vec![], vec![], vec![]);
    for t in 0..200 {
        let (track, new) = song.new_track("Track", 1, f64::from(t));
        steps.extend(new);
        let [sampler, clip] = [Kind::Node, Kind::Clip].map(|kind| song.new_id(kind));
        let fields = [
            ("in", track.into()),
            ("is", "sampler".into()),
            ("name", "Sampler".into()),
            ("on", true.into()),
        ];
        steps.push(Step::make(sampler, fields));
        let fields = [
            ("in", track.into()),
            ("name", "Clip".into()),
            ("loop", time(16 * BAR)),
            ("from", time(0)),
            ("at", time(0)),
            ("for", time(16 * BAR)),
        ];
        steps.push(Step::make(clip, fields));
        tracks.push(track);
        clips.push(clip);
        samplers.push(sampler);
    }
    song.edit(steps, by("person")).unwrap();
    let mut stage = Stage::new(song, 48_000.0);
    stage.play();
    stage.play_to(100);
    knob(&mut stage, &samplers, "200 tracks, nothing waiting");
    let paste = stage.make_steps(|song| {
        let mut steps = vec![];
        for clip in &clips {
            for n in 0..250 {
                let fields = [
                    ("in", (*clip).into()),
                    ("at", time(n * 240)),
                    ("pitch", 60i64.into()),
                    ("len", time(120)),
                    ("vel", 100i64.into()),
                ];
                steps.push(Step::make(song.new_id(Kind::Note), fields));
            }
        }
        steps
    });
    let later = Ask::agent(by("agent")).at(When::AtBar(1_000));
    stage.edit(paste, later).unwrap();
    knob(&mut stage, &samplers, "and a paste of 50,000 notes waiting");
    let (steps, outcome) = stage.make_steps(|song| {
        let mut draft = song.draft();
        let (from, until) = (Ticks(8 * BAR), Ticks(9 * BAR));
        draft.clear(&tracks, from, until).unwrap();
        draft.done()
    });
    let ask = Ask::agent(by("agent")).at(When::Bar);
    stage.edit(steps, ask.cutting(&outcome.cut)).unwrap();
    knob(
        &mut stage,
        &samplers,
        "and a bar cleared on all 200, waiting too",
    );
    stage.play_to(200_000);
    list(&mut stage);
    knob(&mut stage, &samplers, "and that held for the paste");
    let gone = clips.iter().map(|clip| Step::Remove(*clip)).collect();
    took("an agent removes the first part of all 200", || {
        let ask = Ask::agent(by("agent")).at(When::Bar);
        stage.edit(gone, ask).unwrap();
    });
    took("the bar comes", || drop(stage.play_to(400_000)));
    list(&mut stage);
    knob(&mut stage, &samplers, "and those held too");
    assert_eq!(stage.waiting().len(), 3);
}

fn took(what: &str, work: impl FnOnce()) {
    let started = Instant::now();
    work();
    println!("{what:70} {:.3} ms", started.elapsed().as_secs_f64() * 1e3);
}

fn main() {
    for on_the_same in [false, true] {
        for needed in [false, true] {
            stopping(1_000, on_the_same, needed);
        }
    }
    println!("Cleared on many tracks:");
    cleared();
    println!();
    println!("Each by itself:");
    try_with(false);
    println!("\nAll hanging together:");
    try_with(true);
    println!("\nWith levels that wait:");
    for together in [false, true] {
        beside_levels(together, 0);
        beside_levels(together, 200);
    }
    println!("\nUndone before they land:");
    undone(1_000, true);
    undone(100, false);
    undone(500, false);
}
