//! How much work it is to land something while many recordings are still to come. It's counted, because time says little
//! on a busy computer.
use super::MOST_FACTS;
use crate::{Ask, Asked, Stage, When};
use song::{By, Fact, Hold, Id, Kind, NodeInfo, Nodes, Scale, Setting, Song, Step, Who, Written};
use std::collections::BTreeSet;
use std::sync::Arc;
use time::Ticks;

fn stage() -> Stage {
    Stage::new(Song::new(Arc::new(Nodes::new(vec![]))), 48_000.0)
}

fn edit(stage: &mut Stage, step: Step) -> Asked {
    let by = By::new(&Who::new("p1"), 0, 1);
    let asked = stage.edit(vec![step], Ask::person(by)).unwrap();
    asked.expect("it changes something")
}

fn file(n: usize) -> String {
    format!("{n}.wav")
}

fn add_sample(stage: &mut Stage, n: usize) -> Id {
    let id = stage.make_steps(|song| song.new_id(Kind::Sample));
    let fields = [
        ("name", "Take".into()),
        ("file", file(n).as_str().into()),
        ("channels", 2i64.into()),
        ("frames", 1_000i64.into()),
        ("rate", 48_000i64.into()),
    ];
    assert!(edit(stage, Step::make(id, fields)).landed.is_none());
    id
}

/// A song in which a node can play a recording.
fn stage_with_tapes() -> Stage {
    let reel = Setting {
        id: "reel",
        shown: None,
        holds: Hold::Recording,
        scale: Scale::Never,
        start: None,
        unit: "sample",
        fast: false,
        amount: None,
        written: Written::new(|x| format!("{x}")),
        amount_written: Written::new(|x| format!("{x}")),
    };
    let tape = NodeInfo {
        id: "tape",
        gives_sound: true,
        inputs: vec!["sound"],
        settings: vec![reel],
        ..NodeInfo::default()
    };
    let song = Song::new(Arc::new(Nodes::new(vec![tape])));
    Stage::new(song, 48_000.0)
}

fn add_tape(stage: &mut Stage, sample: Option<Id>) -> (Id, Asked) {
    let id = stage.make_steps(|song| song.new_id(Kind::Node));
    let mut fields = vec![
        ("in", Id::SONG.into()),
        ("is", "tape".into()),
        ("name", "Tape".into()),
        ("on", true.into()),
    ];
    fields.extend(sample.map(|sample| ("set.reel", sample.into())));
    (id, edit(stage, Step::make(id, fields)))
}

fn add_cable(stage: &mut Stage, from: Id, to: Id) -> Asked {
    let id = stage.make_steps(|song| song.new_id(Kind::Cable));
    let fields = [
        ("from", from.into()),
        ("to", to.into()),
        ("into", "sound".into()),
    ];
    edit(stage, Step::make(id, fields))
}

/// How often this tried whether something can land.
fn tries(stage: &mut Stage, does: impl FnOnce(&mut Stage)) -> usize {
    let before = stage.landing.tries;
    does(stage);
    stage.landing.tries - before
}

#[test]
fn each_recording_to_come_is_no_more_work_than_the_one_before() {
    let mut stage = stage();
    let each: Vec<usize> = (0..60)
        .map(|n| tries(&mut stage, |stage| _ = add_sample(stage, n)))
        .collect();
    assert!(each.iter().all(|tries| *tries == each[0]), "{each:?}");
    assert_eq!(stage.waiting().len(), 60);

    // Nor does anything else that's done meanwhile wait for them.
    let tempo = Step::set(Id::new(Kind::Tempo, 1), "bpm", 90.0);
    let other = tries(&mut stage, |stage| {
        assert!(edit(stage, tempo).landed.is_some());
    });
    assert!(other < 20, "{other}");

    // One that has loaded lands, and the others go on waiting.
    let landed = stage.loaded(&[&file(30)]).unwrap();
    assert_eq!(landed.edits.len(), 1);
    let files: Vec<String> = (0..60).map(file).collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    assert_eq!(stage.loaded(&files).unwrap().edits.len(), 59);
    assert!(stage.sound() == stage.song().records());
}

/// A later change can take the need for a recording away. Then it isn't only loading that helps.
#[test]
fn one_that_gets_another_recording_still_lands() {
    let mut stage = stage();
    let first = add_sample(&mut stage, 0);
    add_sample(&mut stage, 1);
    stage.loaded(&["there.wav"]);
    let asked = edit(&mut stage, Step::set(first, "file", "there.wav"));
    assert_eq!(asked.landed.unwrap().edits.len(), 2);
    assert_eq!(stage.waiting().len(), 1);
    assert!(stage.sound().get(first).is_some());
}

/// Each sample is used in an edit of its own, and what uses it in yet another.
#[test]
fn using_what_is_still_to_come_is_no_more_work_each_time() {
    let mut stage = stage_with_tapes();
    let (end, asked) = add_tape(&mut stage, None);
    assert!(asked.landed.is_some());
    let each: Vec<usize> = (0..40)
        .map(|n| {
            tries(&mut stage, |stage| {
                let sample = add_sample(stage, n);
                let (tape, asked) = add_tape(stage, Some(sample));
                assert!(asked.landed.is_none());
                assert!(add_cable(stage, tape, end).landed.is_none());
            })
        })
        .collect();
    assert!(each.iter().all(|tries| *tries == each[0]), "{each:?}");

    // One recording brings in all three of its edits, and no others.
    let landed = stage.loaded(&[&file(20)]).unwrap();
    assert_eq!(landed.edits.len(), 3);
    assert_eq!(stage.waiting().len(), 39 * 3);
}

/// Then it no longer needs the recording that's still to come.
#[test]
fn what_is_pointed_at_another_sample_still_lands() {
    let mut stage = stage_with_tapes();
    let there = add_sample(&mut stage, 0);
    stage.loaded(&[&file(0)]);
    let to_come = add_sample(&mut stage, 1);
    let (tape, asked) = add_tape(&mut stage, Some(to_come));
    assert!(asked.landed.is_none());
    let asked = edit(&mut stage, Step::set(tape, "set.reel", there));
    assert_eq!(asked.landed.unwrap().edits.len(), 2);
    assert_eq!(stage.waiting().len(), 1);
    assert!(stage.sound().get(tape).is_some());
}

/// Adds a clip with so many notes, always at the same place on the track, so there's only room for one.
fn add_clip(stage: &mut Stage, track: Id, notes: usize) -> u64 {
    let steps = stage.make_steps(|song| {
        let beats = Ticks::from_quarters;
        let clip = song.new_id(Kind::Clip);
        let fields = [
            ("in", track.into()),
            ("name", "Long".into()),
            ("at", beats(0.0).into()),
            ("for", beats(64.0).into()),
            ("loop", beats(64.0).into()),
            ("from", beats(0.0).into()),
        ];
        let mut steps = vec![Step::make(clip, fields)];
        for n in 0..notes {
            let fields = [
                ("in", clip.into()),
                ("at", beats(n as f64 / 8.0).into()),
                ("len", beats(0.125).into()),
                ("pitch", 60i64.into()),
                ("vel", 90i64.into()),
            ];
            steps.push(Step::make(song.new_id(Kind::Note), fields));
        }
        steps
    });
    let asked = stage.edit(steps, agent().at(When::Now)).unwrap();
    asked.expect("it changes something").number
}

fn agent() -> Ask {
    Ask::agent(By::new(&Who::new("a1"), 0, 1))
}

/// Each puts a clip where the one before still is, because the undo of that waits for the next bar. So all of them wait. An edit can
/// have thousands of facts, so it's those that are counted here, not only the tries.
#[test]
fn large_edits_that_pile_up_dont_take_ever_longer_and_all_land() {
    let mut stage = stage();
    let (track, steps) = stage.make_steps(|song| song.new_track("Bass", 1, 1.0));
    stage.edit(steps, agent()).unwrap();
    stage.play();
    stage.play_to(100);
    let mut each = vec![];
    for _ in 0..9 {
        let before = stage.landing.facts;
        let edit = add_clip(&mut stage, track, 100);
        stage.undo(edit, agent()).unwrap();
        each.push(stage.landing.facts - before);
    }
    let last = add_clip(&mut stage, track, 100);
    assert_eq!(stage.waiting().len(), 18, "all but the first wait");
    // Two searches, and besides them each edit of 101 facts is tried a few times.
    let most = 2 * MOST_FACTS + 5 * 9 * 101;
    assert!(each.iter().all(|facts| *facts < most), "{each:?}");

    // What has nothing to do with them doesn't wait.
    let tempo = Step::set(Id::new(Kind::Tempo, 1), "bpm", 90.0);
    let landed = stage.edit(vec![tempo], agent().at(When::Now)).unwrap();
    assert!(landed.unwrap().landed.is_some());

    // From the next bar on it's as if none had waited.
    stage.play_to(5 * 48_000);
    assert_eq!(stage.waiting(), vec![]);
    assert!(stage.sound() == stage.song().records());
    let made = |fact: &Fact| matches!(fact, Fact::Made(id, _) if id.kind() == Kind::Clip);
    let clip = { stage.song().change(last).unwrap().facts.iter() }.find(|fact| made(fact));
    assert!(stage.sound().get(clip.unwrap().id()).is_some());
}

/// Each search takes long here, because a tape that has been given another name since could be helped by more than its recording. So
/// one landing doesn't get to all of them. #1354
#[test]
fn what_one_landing_did_not_get_to_lands_soon_after_that() {
    let mut stage = stage_with_tapes();
    let there = add_sample(&mut stage, 0);
    stage.loaded(&[&file(0)]);
    let ((first, _), (second, _)) = (add_tape(&mut stage, None), add_tape(&mut stage, None));
    let cable = add_cable(&mut stage, first, second).number;
    let cable = stage.song().change(cable).unwrap().facts[0].id();
    stage.play();
    stage.play_to(100);
    let mut tapes = vec![];
    for n in 1..=40 {
        let sample = add_sample(&mut stage, n);
        let (tape, asked) = add_tape(&mut stage, Some(sample));
        let name = edit(&mut stage, Step::set(tape, "name", "Other"));
        assert!(name.landed.is_none());
        tapes.push((tape, asked.number));
    }
    // It looks on until it has found one, or has looked at all of them.
    let looks_on = |stage: &mut Stage| {
        let mut rounds = 0;
        while stage.is_behind() {
            let before = stage.landing.facts;
            let landed = stage.looks_on();
            // The last search can go over it, by what it may have itself.
            let facts = stage.landing.facts - before;
            assert!(facts < 4 * MOST_FACTS, "{facts}");
            rounds += 1;
            assert!(rounds < 100, "it looks on for ever");
            if landed.is_some() {
                return (rounds, landed);
            }
        }
        (rounds, None)
    };
    let (rounds, landed) = looks_on(&mut stage);
    assert!(rounds > 1 && landed.is_none(), "{rounds} {landed:?}");

    // What a person has just asked for is looked at first. This one can land if the agent's comes forward.
    let remove = stage.edit(vec![Step::Remove(cable)], agent()).unwrap();
    assert!(remove.unwrap().landed.is_none(), "it's for the next bar");
    let asked = add_cable(&mut stage, second, first);
    assert_eq!(asked.landed.unwrap().edits.len(), 2);

    // The last of those that are stuck can land once an agent's gives it another recording.
    let _ = looks_on(&mut stage);
    let (tape, number) = tapes[39];
    let step = Step::set(tape, "set.reel", there);
    let helps = stage.edit(vec![step], agent()).unwrap().unwrap();
    assert!(helps.landed.is_none() && stage.is_behind());
    let mut cancelled = stage.clone();
    let landed = looks_on(&mut stage).1.expect("it can land now").edits;
    assert!(landed.contains(&number) && landed.contains(&helps.number));

    // Once nothing is due any more, there's nothing to look on for.
    let all = cancelled.waiting().into_iter().map(|line| line.number);
    for number in all.collect::<BTreeSet<_>>().into_iter().rev() {
        let _ = cancelled.cancel(number, By::new(&Who::new("p1"), 0, 1));
    }
    assert!(!cancelled.is_behind());
}
