//! Undo of a knob while an older change still waits to set it. It gives back what was heard, and what waits goes on waiting (#1653).
//! At 120 beats a minute in 4/4 a bar is 96,000 samples.
use common::{all_nodes, by};
use song::{Id, Kind, Part, Song, Step, Value};
use stage::{Ask, Asked, News, Stage, Told, When};
use time::Ticks;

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

    /// In a clip that plays from the start.
    fn note(&mut self) -> Id {
        let time = |ticks| Value::Time(Ticks(ticks));
        let of = |song: &mut Song| {
            let (track, mut steps) = song.new_track("Bass", 1, 1.0);
            let [clip, note] = [Kind::Clip, Kind::Note].map(|kind| song.new_id(kind));
            let fields = [
                ("in", track.into()),
                ("name", "Line".into()),
                ("loop", time(3_840)),
                ("from", time(0)),
                ("at", time(0)),
                ("for", time(10 * 3_840)),
            ];
            let its = [
                ("in", clip.into()),
                ("at", time(0)),
                ("pitch", 60i64.into()),
                ("len", time(240)),
                ("vel", 100i64.into()),
            ];
            steps.extend([Step::make(clip, fields), Step::make(note, its)]);
            (steps, note)
        };
        let (steps, note) = self.stage.make_steps(of);
        self.stage.edit(steps, person()).unwrap().unwrap();
        note
    }

    fn undo(&mut self, number: u64, ask: Ask) -> Asked {
        self.stage.undo(number, ask).unwrap()
    }

    fn level(&self) -> f64 {
        let level = self.stage.sound().value(self.level, "set.level");
        level.unwrap().number().unwrap()
    }

    /// With something left to do.
    fn waiting(&self) -> Vec<u64> {
        let all = self.stage.waiting().into_iter().map(|line| line.number);
        all.filter(|number| !self.stage.is_settled(*number))
            .collect()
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

/// The undo itself is for a later bar. Then the agent's value waits again from that bar on, and still comes at its own (#1678: it isn't
/// in the list before).
#[test]
fn an_undo_for_a_later_bar_lets_the_agents_value_wait_from_there() {
    let mut t = tried();
    let waits = t.turn(-3.0, agent(When::AtBar(5)));
    let turned = t.turn(-9.0, person());
    let undo = t.undo(turned, person().at(When::AtBar(3))).number;
    assert_eq!((t.level(), t.waiting()), (-9.0, vec![undo]));
    assert_eq!(t.in_bar(2), -9.0);
    assert_eq!(t.in_bar(3), 0.0);
    assert_eq!(t.waiting(), [waits]);
    assert_eq!(t.in_bar(4), 0.0);
    assert_eq!(t.in_bar(5), -3.0);
}

/// An undo for a later bar is undone before that. Its bar goes by with nothing to hear, and undoing once more still gives back what
/// was heard before the person's turn, and not the agent's value.
#[test]
fn a_redo_that_overtakes_its_undo_is_undone_to_what_was_heard() {
    for is_drag in [false, true] {
        let mut t = tried();
        let waits = t.turn(-3.0, agent(When::AtBar(5)));
        if is_drag {
            t.turn(-6.0, person().in_group("drag"));
        }
        let turned = t.turn(-9.0, person().in_group("drag"));
        let undo = t.undo(turned, person().at(When::AtBar(3))).number;
        let redo = t.undo(undo, person()).number;
        assert_eq!(t.in_bar(3), -9.0);
        t.undo(redo, person());
        let about = format!("a drag: {is_drag}");
        assert_eq!((t.level(), t.waiting()), (0.0, vec![waits]), "{about}");
        assert_eq!(t.in_bar(4), 0.0, "{about}");
        assert_eq!(t.in_bar(5), -3.0, "{about}");
        assert!(t.stage.sound() == t.stage.song().records());
    }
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
    assert_eq!(t.level(), 0.0);
    assert_eq!(t.in_bar(6), 0.0);
    assert!(t.waiting().is_empty());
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

/// After the person's turn somebody changed the same and took it back, and one of those two still waits. Neither is ever heard after
/// the person's undo.
#[test]
fn what_was_taken_back_since_is_never_heard() {
    for lands_first in [false, true] {
        let mut t = tried();
        t.turn(-20.0, agent(When::AtBar(9)));
        let turned = t.turn(-31.0, person());
        let louder = t.turn(-3.0, agent(When::AtBar(if lands_first { 2 } else { 5 })));
        if lands_first {
            assert_eq!(t.in_bar(2), -3.0);
            t.undo(louder, agent(When::AtBar(5)));
        } else {
            t.undo(louder, person());
            assert_eq!(t.level(), -31.0);
        }
        t.undo(turned, person());
        for bar in 2..=10 {
            let heard = t.in_bar(bar);
            assert_eq!(heard, -20.0, "bar {bar}, lands first: {lands_first}");
        }
        assert!(t.waiting().is_empty());
        assert!(t.stage.sound() == t.stage.song().records());
    }
}

/// An agent takes back its own edit, that has landed or not, and a person brings the edit back before its bar. A value waits again. With
/// a note's velocity in the same edit, all of it is heard at once: never the one without the other.
#[test]
fn what_is_brought_back_before_its_bar_is_never_heard_in_halves() {
    for with_a_note in [false, true] {
        for lands_first in [false, true] {
            let mut t = tried();
            let note = t.note();
            let mut steps = vec![Step::set(t.level, "set.level", -3.0)];
            steps.extend(with_a_note.then(|| Step::set(note, "vel", 120i64)));
            let edit = t.stage.edit(steps, agent(When::AtBar(5)));
            let edit = edit.unwrap().unwrap().number;
            let undo = t.undo(edit, agent(When::Bar)).number;
            if lands_first {
                assert_eq!(t.in_bar(2), 0.0);
            }
            t.undo(undo, person());
            let heard = |t: &Tried| (t.level(), t.stage.sound().value(note, "vel"));
            let [before, after] = [(0.0, 100i64), (-3.0, 120)].map(|(db, v)| (db, Some(v.into())));
            let about = format!("with a note: {with_a_note}, lands first: {lands_first}");
            if with_a_note {
                assert_eq!(heard(&t), after, "{about}");
            } else {
                assert_eq!(heard(&t), before, "{about}");
                assert_eq!(t.waiting(), [edit], "{about}");
                let again = |news: &News| {
                    news.number == edit && matches!(news.what, Told::WaitsAgain { .. })
                };
                assert!(t.stage.take_news().iter().any(again), "{about}");
                assert_eq!(t.in_bar(4), 0.0, "{about}");
                assert_eq!(t.in_bar(5), -3.0, "{about}");
            }
        }
    }
}
