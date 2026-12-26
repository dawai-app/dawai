//! Undo of a knob while an older change still waits to set it. It gives back what was heard, and what waits goes on waiting (#1653).
//! At 120 beats a minute in 4/4 a bar is 96,000 samples.
use common::{all_nodes, by};
use song::{Id, Part, Song, Step};
use stage::{Ask, Asked, Stage, Told, When};

mod common;

const SAMPLES: i64 = 96_000;

struct Tried {
    stage: Stage,
    level: Id,
}

fn tried() -> Tried {
    let song = Song::new(all_nodes());
    let level = song.records().own_node(Id::MAIN, Part::Level).unwrap();
    let mut stage = Stage::new(song, 48_000.0);
    stage.play();
    stage.play_to(100);
    Tried { stage, level }
}

fn person() -> Ask {
    Ask::person(by("person"))
}

fn agent(when: When) -> Ask {
    Ask::agent(by("agent")).at(when)
}

impl Tried {
    fn turn(&mut self, to: f64, ask: Ask) -> u64 {
        let steps = vec![Step::set(self.level, "set.level", to)];
        self.stage.edit(steps, ask).unwrap().unwrap().number
    }

    fn undo(&mut self, number: u64, ask: Ask) -> Asked {
        self.stage.undo(number, ask).unwrap()
    }

    fn level(&self) -> f64 {
        let level = self.stage.sound().value(self.level, "set.level");
        level.unwrap().number().unwrap()
    }

    fn waiting(&self) -> Vec<u64> {
        let all = self.stage.waiting();
        all.iter().map(|line| line.number).collect()
    }

    /// What's heard in the middle of this bar.
    fn in_bar(&mut self, bar: i64) -> f64 {
        self.stage.play_to((bar - 1) * SAMPLES + SAMPLES / 2);
        self.level()
    }
}

#[test]
fn the_agents_value_waits_again_and_nobody_hears_it_early() {
    let mut t = tried();
    let waits = t.turn(-3.0, agent(When::AtBar(5)));
    let turned = t.turn(-9.0, person());
    assert_eq!((t.level(), t.waiting()), (-9.0, vec![]));
    t.stage.take_news();
    let undo = t.undo(turned, person()).number;
    assert_eq!((t.level(), t.waiting()), (0.0, vec![waits]));
    let early = |told: &Told| matches!(told, Told::HeardEarly { .. });
    assert!(!t.stage.take_news().iter().any(|news| early(&news.what)));
    // A redo is the person's value again, and undoing that is the same once more.
    let redo = t.undo(undo, person()).number;
    assert_eq!((t.level(), t.waiting()), (-9.0, vec![]));
    t.undo(redo, person());
    assert_eq!((t.level(), t.waiting()), (0.0, vec![waits]));
    assert_eq!(t.in_bar(4), 0.0);
    assert_eq!(t.in_bar(5), -3.0);
    assert!(t.stage.sound() == t.stage.song().records());
}

#[test]
fn a_drag_is_undone_whole() {
    let mut t = tried();
    let waits = t.turn(-3.0, agent(When::AtBar(5)));
    let drag = || person().in_group("drag");
    t.turn(-9.0, drag());
    t.turn(-3.0, drag());
    let last = t.turn(-12.0, drag());
    t.undo(last, person());
    assert_eq!((t.level(), t.waiting()), (0.0, vec![waits]));
    assert_eq!(t.in_bar(5), -3.0);
}

#[test]
fn once_its_moment_has_passed_undo_gives_the_agents_value() {
    let mut t = tried();
    t.turn(-3.0, agent(When::AtBar(3)));
    let turned = t.turn(-9.0, person());
    assert_eq!(t.in_bar(3), -9.0);
    t.undo(turned, person());
    assert_eq!(t.level(), -3.0);
}

/// Each at its own moment, also if the first of them passed while the person's was heard.
#[test]
fn two_that_wait_come_one_after_the_other() {
    for passes in [false, true] {
        let mut t = tried();
        t.turn(-3.0, agent(When::AtBar(3)));
        let last = t.turn(-6.0, agent(When::AtBar(5)));
        let turned = t.turn(-9.0, person());
        if passes {
            assert_eq!(t.in_bar(3), -9.0);
        }
        t.undo(turned, person());
        assert_eq!(t.level(), if passes { -3.0 } else { 0.0 });
        assert_eq!(t.in_bar(4), -3.0);
        assert_eq!(t.waiting(), [last]);
        assert_eq!(t.in_bar(5), -6.0);
    }
}

/// Then what's heard stays as it is.
#[test]
fn cancelling_the_agents_after_the_undo_is_silent() {
    let mut t = tried();
    let waits = t.turn(-3.0, agent(When::AtBar(5)));
    let turned = t.turn(-9.0, person());
    t.undo(turned, person());
    t.stage.cancel(waits, by("person")).unwrap();
    assert_eq!((t.level(), t.waiting()), (0.0, vec![]));
    assert_eq!(t.in_bar(6), 0.0);
    assert!(t.stage.sound() == t.stage.song().records());
}

/// Of two that wait, the newer is undone before either is heard. The older one stays where it was.
#[test]
fn undoing_one_that_waits_brings_no_other_forward() {
    for at_its_bar in [false, true] {
        let mut t = tried();
        let first = t.turn(-3.0, agent(When::AtBar(5)));
        let second = t.turn(-6.0, agent(When::AtBar(3)));
        let ask = if at_its_bar {
            agent(When::AtBar(3))
        } else {
            person()
        };
        t.undo(second, ask);
        assert_eq!(t.level(), 0.0);
        assert_eq!(t.in_bar(4), 0.0);
        assert_eq!(t.waiting(), [first]);
        assert_eq!(t.in_bar(5), -3.0);
    }
}
