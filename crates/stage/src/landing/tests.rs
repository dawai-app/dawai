//! How much work it is to land something while many recordings are still to come. It's counted, because time says little
//! on a busy computer.
use crate::{Ask, Asked, Stage};
use song::{By, Id, Kind, Nodes, Song, Step, Who};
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
