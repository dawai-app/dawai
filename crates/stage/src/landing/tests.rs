//! How much work it is to land something while many recordings are still to come. It's counted, because time says little
//! on a busy computer.
use crate::{Ask, Asked, Stage};
use song::{By, Hold, Id, Kind, NodeInfo, Nodes, Scale, Setting, Song, Step, Who, Written};
use std::sync::Arc;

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
        .map(|n| tries(&mut stage, |stage| drop(add_sample(stage, n))))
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
