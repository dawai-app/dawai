//! Undo of a knob while an older change still waits to set it. It gives back what was heard, and what waits goes on waiting (#1653).
//! At 120 beats a minute in 4/4 a bar is 96,000 samples.
use common::{all_nodes, by};
use nodes as _; // a macro is a real node
use song::{Id, Kind, Part, Song, Step, Value};
use stage::{Act, Ask, Asked, Loops, News, Stage, Told, When};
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

/// The undo itself is for a later bar. Then the agent's value waits again from that bar on, and still comes at its own. It's in the list
/// all that time. If its bar comes before the undo's it isn't, because then it's the undo that brings it.
#[test]
fn an_undo_for_a_later_bar_lets_the_agents_value_wait_from_there() {
    let mut t = tried();
    let waits = t.turn(-3.0, agent(When::AtBar(5)));
    let turned = t.turn(-9.0, person());
    let undo = t.undo(turned, person().at(When::AtBar(3))).number;
    assert_eq!((t.level(), t.waiting()), (-9.0, vec![undo, waits]));
    assert_eq!(t.in_bar(2), -9.0);
    assert_eq!(t.in_bar(3), 0.0);
    assert_eq!(t.waiting(), [waits]);
    assert_eq!(t.in_bar(4), 0.0);
    assert_eq!(t.in_bar(5), -3.0);
    let mut t = tried();
    t.turn(-3.0, agent(When::AtBar(5)));
    let turned = t.turn(-9.0, person());
    let undo = t.undo(turned, person().at(When::AtBar(7))).number;
    assert_eq!(t.waiting(), [undo]);
    assert_eq!((t.in_bar(6), t.in_bar(7)), (-9.0, -3.0));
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

/// A drag that still waits is undone in one go, right now or at a bar, over an older value that waits too. Nothing of either is heard
/// before that one's bar. Brought back, each comes at its own again.
#[test]
fn undoing_a_whole_drag_that_waits_brings_no_other_forward() {
    for (first, second) in [(0.0, -40.0), (-40.0, 0.0)] {
        for when in [When::Now, When::AtBar(2)] {
            for is_back in [false, true] {
                let about = format!("{first} waits, undone at {when}, brought back: {is_back}");
                let mut t = tried();
                t.turn(-30.0, person());
                t.turn(first, agent(When::AtBar(5)));
                let drag = || agent(When::AtBar(7)).in_group("drag");
                t.turn(-10.0, drag());
                let last = t.turn(second, drag());
                let undo = t.undo(last, agent(when)).number;
                assert_eq!(t.in_bar(2), -30.0, "{about}");
                if is_back {
                    t.undo(undo, person());
                }
                assert_eq!(t.in_bar(4), -30.0, "{about}");
                assert_eq!(t.in_bar(6), first, "{about}");
                let at_the_end = if is_back { second } else { first };
                assert_eq!(t.in_bar(7), at_the_end, "{about}");
                assert!(t.stage.sound() == t.stage.song().records(), "{about}");
            }
        }
    }
}

/// Two edits wait, and each sets the level and a note. The newer is undone at a bar before either's. Neither part of the older one is
/// heard before its own bar.
#[test]
fn an_undo_at_a_bar_brings_no_other_edit_forward_in_halves() {
    for loud in [0.0, -40.0] {
        let mut t = tried();
        let note = t.note();
        t.turn(-30.0, person());
        let mut both = |db: f64, vel: i64, bar| {
            let steps = vec![
                Step::set(t.level, "set.level", db),
                Step::set(note, "vel", vel),
            ];
            let asked = t.stage.edit(steps, agent(When::AtBar(bar)));
            asked.unwrap().unwrap().number
        };
        both(loud, 120, 5);
        let newer = both(-10.0, 90, 9);
        t.undo(newer, agent(When::AtBar(2)));
        let heard = |t: &Tried| (t.level(), t.stage.sound().value(note, "vel"));
        t.in_bar(4);
        assert_eq!(heard(&t), (-30.0, Some(100i64.into())));
        t.in_bar(5);
        assert_eq!(heard(&t), (loud, Some(120i64.into())));
        assert!(t.stage.sound() == t.stage.song().records());
    }
}

/// A person's undo waits for bar 4. Before that an agent's newer edit lands and is undone, and it set the same two things as an older one
/// that still waits. Once the first undo lands nothing is left to come, so what's heard is what the song says (#1715).
#[test]
fn an_undo_that_lands_after_a_newer_one_leaves_what_the_song_says() {
    for (is, says) in [(0.0, -12.0), (-40.0, -12.0), (-12.0, 0.0)] {
        let mut t = tried();
        let note = t.note();
        t.turn(-20.0, person());
        t.turn(is, person());
        let both = |t: &mut Tried, db: f64, pitch: i64, bar| {
            let steps = vec![
                Step::set(t.level, "set.level", db),
                Step::set(note, "pitch", pitch),
            ];
            let asked = t.stage.edit(steps, agent(When::AtBar(bar)));
            asked.unwrap().unwrap().number
        };
        both(&mut t, says, 70, 7);
        let turned = t.turn(-13.0, person());
        t.undo(turned, person().at(When::AtBar(4)));
        let newer = both(&mut t, -28.0, 71, 3);
        assert_eq!((t.in_bar(2), t.in_bar(3)), (-13.0, -28.0));
        t.undo(newer, person());
        assert_eq!(t.level(), -13.0);
        for bar in 4..=8 {
            assert_eq!(t.in_bar(bar), says, "{is} dB before, in bar {bar}");
        }
        assert!(t.stage.sound() == t.stage.song().records());
    }
}

/// The bar of a waiting value passes while a person's is heard, over an older one that still waits. Both are undone, one after the other.
#[test]
fn two_undos_in_a_row_bring_no_third_one_forward() {
    for (oldest, newer) in [(0.0, -40.0), (-40.0, 0.0)] {
        let mut t = tried();
        t.turn(-30.0, person());
        let waits = t.turn(oldest, agent(When::AtBar(9)));
        let passes = t.turn(newer, agent(When::AtBar(3)));
        let turned = t.turn(-31.0, person());
        assert_eq!(t.in_bar(4), -31.0);
        t.undo(turned, person());
        assert_eq!(t.level(), newer);
        t.undo(passes, person());
        assert_eq!((t.level(), t.waiting()), (-30.0, vec![waits]));
        assert_eq!(t.in_bar(8), -30.0);
        assert_eq!(t.in_bar(9), oldest);
        assert!(t.stage.sound() == t.stage.song().records());
    }
}

/// After the person's turn somebody changed the same and took it back, and one of those two still waits. Neither is ever heard after
/// the person's undo, and the value that waited before all that comes at its own bar.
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
            let expected = if bar < 9 { 0.0 } else { -20.0 };
            assert_eq!(heard, expected, "bar {bar}, lands first: {lands_first}");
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

/// An agent's edit waits for bar 5: a value, louder or quieter, and maybe a note's velocity with it. It's cancelled, and undo brings
/// it back. All of it waits for bar 5 again, however often that's done.
#[test]
fn what_is_cancelled_and_brought_back_waits_for_its_bar_again() {
    for (to, with_a_note) in [(0.0, false), (-40.0, false), (0.0, true)] {
        let mut t = tried();
        let note = t.note();
        t.turn(-30.0, person());
        let mut steps = vec![Step::set(t.level, "set.level", to)];
        steps.extend(with_a_note.then(|| Step::set(note, "vel", 120i64)));
        let edit = t.stage.edit(steps, agent(When::AtBar(5)));
        let edit = edit.unwrap().unwrap().number;
        let heard = |t: &Tried| (t.level(), t.stage.sound().value(note, "vel"));
        let before = heard(&t);
        let mut last = t.stage.cancel(edit, by("person")).unwrap().undo.unwrap();
        t.stage.take_news();
        for round in 0..3 {
            let back = t.undo(last, person());
            assert_eq!(
                (heard(&t), t.waiting()),
                (before.clone(), vec![back.number])
            );
            let lands = back.waiting.unwrap().lands.unwrap().sample;
            assert_eq!(lands, 4 * SAMPLES);
            let told = |t: &mut Tried| {
                let news = t.stage.take_news().into_iter();
                let mut news = news.filter(|news| news.to == by("agent").who);
                let one = news.next().map(|news| (news.number, news.what));
                assert_eq!(news.next(), None);
                one
            };
            let because = back.number;
            assert_eq!(told(&mut t), Some((edit, Told::WaitsAgain { because })));
            last = t.undo(back.number, person()).number;
            assert_eq!((heard(&t), t.waiting()), (before.clone(), vec![]));
            let cancelled = by("person").who;
            assert_eq!(
                told(&mut t),
                Some((edit, Told::Cancelled { by: cancelled })),
                "{round}"
            );
        }
        t.undo(last, person());
        t.in_bar(4);
        assert_eq!(heard(&t), before);
        t.in_bar(5);
        let vel = if with_a_note { 120i64 } else { 100 };
        assert_eq!(heard(&t), (to, Some(vel.into())));
        assert!(t.waiting().is_empty());
        assert!(t.stage.sound() == t.stage.song().records());
    }
}

/// Once its bar has passed there's nothing to wait for. Going back to before that bar doesn't change it.
#[test]
fn what_is_brought_back_after_its_bar_is_heard_at_once() {
    for goes_back in [false, true] {
        let mut t = tried();
        let edit = t.turn(-3.0, agent(When::AtBar(3)));
        let undo = t.stage.cancel(edit, by("person")).unwrap().undo.unwrap();
        assert_eq!(t.in_bar(3), 0.0);
        if goes_back {
            t.stage.jump(Ticks(0));
        }
        t.undo(undo, person());
        assert_eq!((t.level(), t.waiting()), (-3.0, vec![]));
    }
}

/// The song goes elsewhere between the cancel and the undo. It waits by the same rule as one that was never cancelled.
#[test]
fn its_moment_goes_along_with_the_song() {
    const BAR: i64 = 3_840;
    let bars = |from: i64, to: i64| Loops::These {
        from: Ticks((from - 1) * BAR),
        to: Ticks((to - 1) * BAR),
    };
    let cue = |t: &mut Tried, act: Act| {
        let ask = person().at(When::Now);
        t.stage.cue("goes", vec![act], ask).unwrap();
    };
    let goes: [&dyn Fn(&mut Tried); 6] = [
        &|t| t.stage.jump(Ticks(3 * BAR)),
        &|t| t.stage.jump(Ticks(6 * BAR)),
        &|t| t.stage.pause(),
        &|t| {
            t.stage.pause();
            t.stage.jump(Ticks(2 * BAR));
            t.stage.play();
        },
        &|t| cue(t, Act::Loop(bars(1, 7))),
        &|t| cue(t, Act::Loop(bars(1, 3))),
    ];
    for when in [When::AtBar(5), When::FourBars, When::Loop] {
        for (which, goes) in goes.iter().enumerate() {
            let [mut stayed, mut back] = [false, true].map(|is_cancelled| {
                let mut t = tried();
                let edit = t.turn(-3.0, agent(when));
                let undo = is_cancelled.then(|| t.stage.cancel(edit, by("person")).unwrap().undo);
                goes(&mut t);
                if let Some(undo) = undo {
                    t.undo(undo.unwrap(), person());
                }
                t
            });
            let is = |t: &Tried| {
                let lands = |line: stage::Waiting| line.lands.map(|at| at.running);
                let lands: Vec<_> = t.stage.waiting().into_iter().map(lands).collect();
                (t.level(), lands)
            };
            let about = format!("{when}, {which}");
            // Past its bar the other one has its moment right here, and lands with the next sample.
            if (when, which) != (When::AtBar(5), 1) {
                assert_eq!(is(&back), is(&stayed), "{about}");
                assert_eq!(back.level(), 0.0, "{about}");
            }
            for t in [&mut stayed, &mut back] {
                t.stage.play();
            }
            for half in 1..24 {
                for t in [&mut stayed, &mut back] {
                    t.stage.play_to(half * SAMPLES / 2 + 200);
                }
                assert_eq!(is(&back), is(&stayed), "{about}, half {half}");
            }
        }
    }
}

/// One undo brings back all that agents had waiting, so all of it waits for the last of their bars that's still to come.
#[test]
fn what_agents_had_waiting_when_they_were_stopped_waits_again() {
    for bar in [1, 4, 6] {
        let mut t = tried();
        let note = t.note();
        t.turn(-3.0, agent(When::AtBar(3)));
        let steps = vec![Step::set(note, "vel", 120i64)];
        t.stage.edit(steps, agent(When::AtBar(5))).unwrap();
        let heard = |t: &Tried| (t.level(), t.stage.sound().value(note, "vel"));
        let [before, after] = [(0.0, 100i64), (-3.0, 120)].map(|(db, v)| (db, Some(v.into())));
        let stopped = t.stage.stop_agents(by("person")).unwrap();
        t.in_bar(bar);
        assert_eq!(heard(&t), before);
        let back = t.undo(stopped.undo.unwrap(), person());
        if bar < 5 {
            assert_eq!(heard(&t), before, "bar {bar}");
            assert_eq!(t.waiting(), [back.number]);
            t.in_bar(4);
            assert_eq!(heard(&t), before, "bar {bar}");
            t.in_bar(5);
        }
        assert_eq!(heard(&t), after, "bar {bar}");
        assert!(t.stage.sound() == t.stage.song().records());
    }
}

/// The song goes elsewhere in between, so that another of them is the last now. What was to land four bars on is that by the song's
/// clock, and a bar is a bar of the song.
#[test]
fn what_agents_had_waiting_waits_for_the_one_that_is_last_after_a_jump() {
    for (loud, quiet) in [(0.0, -30.0), (-30.0, 0.0)] {
        let mut t = tried();
        let note = t.note();
        let end = Step::set(Id::SONG, "end", Ticks(1_000 * 3_840));
        t.stage.edit(vec![end], person()).unwrap();
        t.turn(quiet, person());
        t.turn(loud, agent(When::FourBars));
        let steps = vec![Step::set(note, "vel", 120i64)];
        t.stage.edit(steps, agent(When::AtBar(9))).unwrap();
        let stopped = t.stage.stop_agents(by("person")).unwrap();
        // Bar 9 is right here now, and the level is still four bars away.
        t.stage.jump(Ticks(8 * 3_840));
        let back = t.undo(stopped.undo.unwrap(), person());
        assert_eq!((t.level(), t.waiting()), (quiet, vec![back.number]));
        assert_eq!(t.in_bar(3), quiet);
        assert_eq!(t.in_bar(6), loud);
        assert_eq!(t.stage.sound().value(note, "vel"), Some(120i64.into()));
        assert!(t.stage.sound() == t.stage.song().records());
    }
}

/// Whoever brings it back, it's never before its bar. Asked for later than that, it's later.
#[test]
fn it_comes_at_the_later_of_the_two_moments() {
    for (when, lands) in [(When::Now, 5), (When::Bar, 5), (When::AtBar(7), 7)] {
        let mut t = tried();
        let edit = t.turn(-3.0, agent(When::AtBar(5)));
        let undo = t.stage.cancel(edit, by("agent")).unwrap().undo.unwrap();
        t.undo(undo, agent(when));
        assert_eq!(t.in_bar(lands - 1), 0.0, "{when}");
        assert_eq!(t.in_bar(lands), -3.0, "{when}");
    }
}

/// The song has the agent's value already, and what waits is all that's between that and what's heard (#1693).
#[test]
fn a_person_who_sets_what_waits_hears_it_at_once() {
    let mut t = tried();
    t.turn(-30.0, person());
    let waits = t.turn(0.0, agent(When::AtBar(5)));
    t.stage.take_news();
    let same = t.turn(0.0, person());
    assert_eq!((t.level(), t.waiting()), (0.0, vec![]));
    let told = |t: &mut Tried| {
        let news = t.stage.take_news().into_iter();
        let its = news.filter(|news| news.to == by("agent").who);
        let its = its.map(|news| (news.number, news.what));
        its.collect::<Vec<_>>()
    };
    let early = |because| [(waits, Told::HeardEarly { because })];
    let again = |because| [(waits, Told::WaitsAgain { because })];
    assert_eq!(told(&mut t), early(same));
    // Once more is nothing: nobody waits to set it now.
    let steps = vec![Step::set(t.level, "set.level", 0.0)];
    assert_eq!(t.stage.edit(steps, person()).unwrap(), None);
    let undo = t.undo(same, person()).number;
    assert_eq!((t.level(), t.waiting()), (-30.0, vec![waits]));
    assert_eq!(told(&mut t), again(undo));
    let redo = t.undo(undo, person()).number;
    assert_eq!((t.level(), t.waiting()), (0.0, vec![]));
    assert_eq!(told(&mut t), early(redo));
    let undo = t.undo(redo, person()).number;
    assert_eq!(told(&mut t), again(undo));
    assert_eq!(t.in_bar(4), -30.0);
    assert_eq!(t.in_bar(5), 0.0);
    assert!(t.stage.sound() == t.stage.song().records());
}

#[test]
fn with_nothing_waiting_or_for_an_agent_the_same_value_is_no_change() {
    let mut t = tried();
    let same = vec![Step::set(t.level, "set.level", -30.0)];
    t.turn(-30.0, person());
    assert_eq!(t.stage.edit(same.clone(), person()).unwrap(), None);
    t.turn(-20.0, agent(When::AtBar(3)));
    t.turn(-30.0, agent(When::AtBar(5)));
    let count = t.stage.song().since(0).count();
    assert_eq!(t.stage.edit(same, agent(When::Now)).unwrap(), None);
    assert_eq!(t.stage.song().since(0).count(), count);
}

/// The person set it too, so it's theirs now, and the agent can't take that back.
#[test]
fn what_a_person_set_stays_when_the_agent_takes_its_own_back() {
    for cancels in [false, true] {
        let mut t = tried();
        t.turn(-30.0, person());
        let waits = t.turn(-3.0, agent(When::AtBar(5)));
        t.turn(-3.0, person());
        let is_back = match cancels {
            true => t.stage.cancel(waits, by("agent")).is_ok(),
            false => t.stage.undo(waits, agent(When::Now)).is_ok(),
        };
        assert!(!is_back, "a person has set the same since");
        assert_eq!((t.level(), t.in_bar(6)), (-3.0, -3.0));
        assert!(t.stage.sound() == t.stage.song().records());
    }
}

/// A switch, a box that's on or off, where a send is taken and how far something moves, all in one edit with a note. A person sets them
/// one by one: only that comes early, and an undo gives back only that.
#[test]
fn it_goes_for_everything_with_a_value_and_brings_nothing_else() {
    let mut t = tried();
    let note = t.note();
    let is_track = |id: &Id| *id != Id::MAIN && *id != Id::SONG;
    let records = t.stage.song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    let track = tracks.find(is_track).unwrap();
    let mute = records.own_node(track, Part::Mute).unwrap();
    drop(tracks);
    let (nodes, steps) = t.stage.make_steps(|song| {
        let ids = [Kind::Node, Kind::Node, Kind::Cable, Kind::Cable].map(|kind| song.new_id(kind));
        let [sway, hand, moves, hears] = ids;
        let node = |id, is: &str| {
            let fields = [("in", Id::MAIN.into()), ("is", is.into())];
            let more = [("name", "Made".into()), ("on", true.into())];
            Step::make(id, fields.into_iter().chain(more))
        };
        let depth = [
            ("from", hand.into()),
            ("to", sway.into()),
            ("into", "depth".into()),
            ("amount", 10.0.into()),
        ];
        let heard = [
            ("from", track.into()),
            ("tap", "raw".into()),
            ("to", sway.into()),
            ("into", "trigger".into()),
        ];
        let cables = [Step::make(moves, depth), Step::make(hears, heard)];
        let nodes = [node(sway, "wobbler"), node(hand, "hand")];
        (ids, nodes.into_iter().chain(cables).collect::<Vec<_>>())
    });
    let [sway, _, moves, hears] = nodes;
    t.stage.edit(steps, person()).unwrap();
    let all: [(Id, &'static str, Value, Value); 4] = [
        (mute, "set.mute", false.into(), true.into()),
        (sway, "on", true.into(), false.into()),
        (hears, "tap", "raw".into(), "after".into()),
        (moves, "amount", 10.0.into(), 40.0.into()),
    ];
    let set =
        |(id, field, _, to): &(Id, &'static str, Value, Value)| Step::set(*id, *field, to.clone());
    let mut steps: Vec<Step> = all.iter().map(set).collect();
    steps.push(Step::set(note, "pitch", 72i64));
    let asked = t.stage.edit(steps, agent(When::AtBar(5))).unwrap();
    let waits = asked.unwrap().number;
    let heard = |t: &Tried, (id, field, ..): &(Id, &'static str, Value, Value)| {
        t.stage.sound().value(*id, field).unwrap()
    };
    for one in &all {
        let (id, field, was, to) = one;
        let what_waits = |t: &Tried| {
            let mut all = t.stage.waits().into_iter();
            all.find(|waits| (waits.id, &*waits.field) == (*id, *field))
        };
        let is_told = |t: &Tried| {
            let its = what_waits(t).expect("it's told");
            assert_eq!(its.is.as_ref().zip(its.to.as_ref()), Some((was, to)));
            assert_eq!(its.edit, waits);
        };
        let is_a_number = *field == "amount";
        assert_eq!(heard(&t, one), *was);
        if !is_a_number {
            is_told(&t);
        }
        let same = t.stage.edit(vec![set(one)], person()).unwrap();
        let same = same.expect("it's a change").number;
        assert_eq!(heard(&t, one), *to, "{field}");
        assert_eq!(what_waits(&t), None);
        let others = all.iter().filter(|other| other.1 != *field);
        others.for_each(|other| assert_eq!(heard(&t, other), other.2, "{field}"));
        let pitch = |t: &Tried| t.stage.sound().value(note, "pitch").unwrap();
        assert_eq!(pitch(&t), 60i64.into());
        assert_eq!(t.waiting(), [waits]);
        t.undo(same, person());
        assert_eq!(heard(&t, one), *was, "{field}");
        if !is_a_number {
            is_told(&t);
        }
    }
    t.stage.play_to(4 * SAMPLES + SAMPLES / 2);
    all.iter().for_each(|one| assert_eq!(heard(&t, one), one.3));
    assert_eq!(t.stage.waits(), []);
    assert!(t.stage.sound() == t.stage.song().records());
    // And unmuted the same way.
    let off = || vec![Step::set(mute, "set.mute", false)];
    t.stage.edit(off(), agent(When::AtBar(9))).unwrap();
    let is_muted = |t: &Tried| t.stage.sound().value(mute, "set.mute") == Some(true.into());
    assert!(is_muted(&t));
    let same = t.stage.edit(off(), person()).unwrap().unwrap().number;
    assert!(!is_muted(&t));
    t.undo(same, person());
    assert!(is_muted(&t));
    t.stage.play_to(8 * SAMPLES + 100);
    assert!(!is_muted(&t));
}

/// A swap made since is nothing to whether a node is on: it's as off after the undo as it was before the person's press.
#[test]
fn a_node_goes_off_again_with_an_undo_while_a_swap_of_it_waits() {
    let mut t = tried();
    let (node, steps) = t.stage.make_steps(|song| {
        let id = song.new_id(Kind::Node);
        let fields = [("in", Id::MAIN.into()), ("is", "sway".into())];
        let more = [("name", "Made".into()), ("on", false.into())];
        (id, vec![Step::make(id, fields.into_iter().chain(more))])
    });
    t.stage.edit(steps, person()).unwrap();
    let on = || vec![Step::set(node, "on", true)];
    let is_on = |t: &Tried| t.stage.sound().value(node, "on") == Some(true.into());
    let waits = t.stage.edit(on(), agent(When::AtBar(5))).unwrap();
    let same = t.stage.edit(on(), person()).unwrap().unwrap().number;
    assert!(is_on(&t));
    let swap = vec![Step::set(node, "is", "wobbler")];
    let swap = t.stage.edit(swap, agent(When::AtBar(9))).unwrap();
    t.undo(same, person());
    assert!(!is_on(&t));
    assert_eq!(
        t.waiting(),
        [waits, swap].map(|asked| asked.unwrap().number)
    );
    t.stage.play_to(4 * SAMPLES + 100);
    assert!(is_on(&t));
    t.stage.play_to(8 * SAMPLES + 100);
    assert!(t.stage.sound() == t.stage.song().records());
}

/// The song's tempo, and how far a macro moves it. A person sets another number, or exactly the one that waits, and undoes that. What
/// else waits lands on its own bar all the same.
#[test]
fn a_tempo_goes_like_a_knob_and_what_else_waits_keeps_its_bar() {
    for (of_macro, is, waits) in [
        (false, 120.0, 180.0),
        (false, 120.0, 60.0),
        (true, 10.0, -20.0),
    ] {
        for to in [is - 1.0, waits] {
            let mut song = Song::new(translator::nodes());
            let level = song.records().own_node(Id::MAIN, Part::Level).unwrap();
            let mut id = song.records().of(Kind::Tempo).next().unwrap().0;
            if of_macro {
                id = song.new_id(Kind::Node);
                let fields: [(&str, Value); 5] = [
                    ("in", Id::SONG.into()),
                    ("is", "macro".into()),
                    ("name", "Energy".into()),
                    ("on", true.into()),
                    ("tempo", is.into()),
                ];
                song.edit(vec![Step::make(id, fields)], by("person"))
                    .unwrap();
            }
            let mut stage = Stage::new(song, 48_000.0);
            stage.play();
            stage.play_to(100);
            let field = if of_macro { "tempo" } else { "bpm" };
            let set = |stage: &mut Stage, to: f64, ask: Ask| {
                let steps = vec![Step::set(id, field, to)];
                stage.edit(steps, ask).unwrap().unwrap().number
            };
            let heard = |stage: &Stage| {
                let heard = stage.sound().value(id, field);
                let told = stage.waits().into_iter().find(|one| one.id == id);
                let told = told.map(|one| (one.field, one.is, one.edit, one.to));
                (heard.unwrap().number().unwrap(), told)
            };
            let agents = set(&mut stage, waits, agent(When::AtBar(5)));
            let is_now = Some(is.into());
            let told = Some((field.to_string(), is_now, agents, Some(waits.into())));
            let quieter = vec![Step::set(level, "set.level", -9.0)];
            stage.edit(quieter, agent(When::AtBar(4))).unwrap();
            assert_eq!(heard(&stage), (is, told.clone()));

            let turned = set(&mut stage, to, person());
            assert_eq!(heard(&stage), (to, None));
            stage.undo(turned, person()).unwrap();
            assert_eq!(heard(&stage), (is, told));

            let is_quieter =
                |stage: &Stage| stage.sound().value(level, "set.level") == Some((-9.0).into());
            // By when each lands, to the nearest 10 samples.
            let bar = |stage: &Stage| stage.now().song.0 as f64 / 3_840.0;
            while !is_quieter(&stage) {
                assert!(bar(&stage) < 3.01, "it's still to land at {}", bar(&stage));
                stage.play_to(stage.played() + 10);
            }
            assert!((bar(&stage) - 3.0).abs() < 0.01, "{}", bar(&stage));
            assert_eq!(heard(&stage).0, is);
            while heard(&stage).0 != waits {
                assert!(bar(&stage) < 4.01, "it's still to land at {}", bar(&stage));
                stage.play_to(stage.played() + 10);
            }
            assert!((bar(&stage) - 4.0).abs() < 0.01, "{}", bar(&stage));
            assert_eq!(stage.waits(), []);
            assert!(stage.sound() == stage.song().records());
        }
    }
}

/// A box called Duck that listens to a track, and all that it can listen to instead: two other tracks and a Notes box.
struct Listens {
    t: Tried,
    note: Id,
    cable: Id,
    kick: Id,
    snare: Id,
    hats: Id,
    boxed: Id,
}

fn listens() -> Listens {
    let mut t = tried();
    let note = t.note();
    let ((cable, [kick, snare, hats], boxed), steps) = t.stage.make_steps(|song| {
        let mut steps = vec![];
        let tracks = ["Kick", "Snare", "Hats"].map(|name| {
            let (track, its) = song.new_track(name, 2, 2.0);
            steps.extend(its);
            track
        });
        let [duck, boxed] = [Kind::Node; 2].map(|kind| song.new_id(kind));
        let cable = song.new_id(Kind::Cable);
        let node = |id, on: Id, is: &str, name: &str| {
            let fields = [("in", on.into()), ("is", is.into())];
            let more = [("name", name.into()), ("on", true.into())];
            Step::make(id, fields.into_iter().chain(more))
        };
        let hears = [
            ("from", tracks[0].into()),
            ("tap", "raw".into()),
            ("to", duck.into()),
            ("into", "trigger".into()),
        ];
        steps.extend([
            node(duck, Id::MAIN, "wobbler", "Duck"),
            node(boxed, tracks[2], "case", "Closed"),
            Step::make(cable, hears),
        ]);
        ((cable, tracks, boxed), steps)
    });
    t.stage.edit(steps, person()).unwrap();
    Listens {
        t,
        note,
        cable,
        kick,
        snare,
        hats,
        boxed,
    }
}

impl Listens {
    /// What the window and an agent's edit do to the cable that's there.
    fn to(&self, from: Id) -> Vec<Step> {
        let tap = match from.kind() {
            Kind::Track => Step::set(self.cable, "tap", "raw"),
            _ => Step::clear(self.cable, "tap"),
        };
        vec![Step::set(self.cable, "from", from), tap]
    }

    fn heard(&self) -> Id {
        let from = self.t.stage.sound().value(self.cable, "from");
        from.unwrap().id().unwrap()
    }

    fn pitch(&self) -> Value {
        self.t.stage.sound().value(self.note, "pitch").unwrap()
    }
}

/// An agent changes what a box listens to for a later bar, together with a note. A person picks the same source, or another one:
/// only that is heard at once, and an undo gives back what was heard. From a track to a Notes box too, which has no place where it's
/// taken (#1711).
#[test]
fn what_a_trigger_listens_to_goes_like_a_knob() {
    for to_a_box in [false, true] {
        for picks_the_same in [true, false] {
            let mut l = listens();
            let agents = if to_a_box { l.boxed } else { l.snare };
            let mut steps = l.to(agents);
            steps.push(Step::set(l.note, "pitch", 72i64));
            let asked = l.t.stage.edit(steps, agent(When::AtBar(5))).unwrap();
            let waits = asked.unwrap().number;
            assert_eq!((l.heard(), l.pitch()), (l.kick, 60i64.into()));

            let picked = if picks_the_same { agents } else { l.hats };
            let turned = l.t.stage.edit(l.to(picked), person()).unwrap();
            let turned = turned.expect("it's a change").number;
            assert_eq!((l.heard(), l.pitch()), (picked, 60i64.into()));
            assert_eq!(l.t.waiting(), [waits], "the note is still to come");

            l.t.undo(turned, person());
            assert_eq!((l.heard(), l.pitch()), (l.kick, 60i64.into()));
            assert_eq!(l.t.waiting(), [waits]);
            l.t.stage.play_to(4 * SAMPLES - 1_000);
            assert_eq!(l.heard(), l.kick);
            l.t.stage.play_to(4 * SAMPLES + 1_000);
            assert_eq!((l.heard(), l.pitch()), (agents, 72i64.into()));
            assert!(l.t.stage.sound() == l.t.stage.song().records());
        }
    }
}

/// What was heard has been deleted since the person's pick. The undo can't give that back, so the agent's comes with it.
#[test]
fn an_undo_never_waits_for_a_source_that_was_deleted() {
    let mut l = listens();
    let asked = l.t.stage.edit(l.to(l.snare), agent(When::AtBar(5)));
    asked.unwrap();
    let same = l.t.stage.edit(l.to(l.snare), person()).unwrap();
    let gone = vec![Step::Remove(l.kick)];
    l.t.stage.edit(gone, person()).unwrap();
    assert!(l.t.stage.sound().get(l.kick).is_none());
    l.t.undo(same.unwrap().number, person());
    assert_eq!((l.heard(), l.t.waiting()), (l.snare, vec![]));
    assert!(l.t.stage.sound() == l.t.stage.song().records());
}

/// Its source is part of what waits, so picking that is no change: all of the agent's edit would come with it.
#[test]
fn a_source_that_isnt_there_yet_is_no_change() {
    let mut l = listens();
    let (new, mut steps) = l.t.stage.make_steps(|song| song.new_track("Clap", 3, 9.0));
    steps.extend(l.to(new));
    l.t.stage.edit(steps, agent(When::AtBar(5))).unwrap();
    assert_eq!(l.t.stage.edit(l.to(new), person()).unwrap(), None);
    assert_eq!(l.heard(), l.kick);
}

/// A sound cable's source is no value: it's set along with others, when a box is put in between.
#[test]
fn where_a_sound_cable_comes_from_is_never_kept_as_the_same() {
    let mut t = tried();
    let ((cable, late), steps) = t.stage.make_steps(|song| {
        let (track, mut steps) = song.new_track("Pads", 2, 2.0);
        let [first, late, last] = [Kind::Node; 3].map(|kind| song.new_id(kind));
        for (id, is) in [(first, "wobbler"), (late, "wobbler"), (last, "pause")] {
            let fields = [("in", track.into()), ("is", is.into())];
            let more = [("name", id.to_string().into()), ("on", true.into())];
            steps.push(Step::make(id, fields.into_iter().chain(more)));
        }
        let cable = song.new_id(Kind::Cable);
        let ends = [
            ("from", first.into()),
            ("to", last.into()),
            ("into", "sound".into()),
        ];
        steps.push(Step::make(cable, ends));
        ((cable, late), steps)
    });
    t.stage.edit(steps, person()).unwrap();
    let set = || vec![Step::set(cable, "from", late)];
    t.stage.edit(set(), agent(When::AtBar(5))).unwrap();
    assert_eq!(t.stage.edit(set(), person()).unwrap(), None);
}

/// A whole rack goes like a knob, as one node's switch does.
#[test]
fn a_racks_switch_is_undone_as_a_value() {
    let mut t = tried();
    let of = |song: &mut Song| {
        let (track, mut steps) = song.new_track("Bass", 1, 1.0);
        let rack = song.new_id(Kind::Rack);
        let fields = [("in", Value::Id(track)), ("name", "Growl".into())];
        steps.push(Step::make(rack, fields));
        (steps, rack)
    };
    let (steps, rack) = t.stage.make_steps(of);
    t.stage.edit(steps, person()).unwrap();
    let off = |t: &Tried| t.stage.sound().value(rack, "on") == Some(false.into());
    let switch = |t: &mut Tried, on: bool| {
        t.stage.make_steps(|song| {
            let mut draft = song.draft();
            draft.switch_rack(rack, on).unwrap();
            draft.done().0
        })
    };
    let steps = switch(&mut t, false);
    let edit = t.stage.edit(steps, agent(When::AtBar(5)));
    let waits = edit.unwrap().unwrap().number;
    assert_eq!((off(&t), t.waiting()), (false, vec![waits]));
    // The person sets just what waits, and is heard at once.
    let steps = switch(&mut t, false);
    let edit = t.stage.edit(steps, person()).unwrap().unwrap();
    assert_eq!((off(&t), t.waiting()), (true, vec![]));
    t.undo(edit.number, person());
    assert_eq!((off(&t), t.waiting()), (false, vec![waits]));
    t.in_bar(4);
    assert!(!off(&t));
    t.in_bar(5);
    assert!(off(&t));
    // The same when it's switched on again.
    let steps = switch(&mut t, true);
    let edit = t.stage.edit(steps, agent(When::AtBar(9)));
    edit.unwrap().unwrap();
    assert!(off(&t));
    let steps = switch(&mut t, true);
    t.stage.edit(steps, person()).unwrap().unwrap();
    assert_eq!((off(&t), t.waiting()), (false, vec![]));
    assert!(t.stage.sound() == t.stage.song().records());
}

/// The way round a rack goes at a later bar. A person who switches the rack off before that brings it forward.
#[test]
fn a_rack_goes_off_with_what_still_waits_to_make_that_possible() {
    let mut t = tried();
    let of = |song: &mut Song| {
        let (track, mut steps) = song.new_track("Bass", 1, 1.0);
        let [tape, one, two] = [(); 3].map(|()| song.new_id(Kind::Node));
        let [to_one, to_two, on, past] = [(); 4].map(|()| song.new_id(Kind::Cable));
        let rack = song.new_id(Kind::Rack);
        let fields = [("in", Value::Id(track)), ("name", "Growl".into())];
        steps.push(Step::make(rack, fields));
        for (id, is) in [(tape, "tape"), (one, "wobbler"), (two, "wobbler")] {
            let fields: [(&str, Value); 4] = [
                ("in", track.into()),
                ("is", is.into()),
                ("name", is.into()),
                ("on", true.into()),
            ];
            steps.push(Step::make(id, fields));
        }
        steps.push(Step::set(one, "rack", rack));
        let ways = [(to_one, tape, one), (to_two, one, two), (past, tape, two)];
        for (id, from, to) in ways {
            let fields: [(&str, Value); 3] = [
                ("from", from.into()),
                ("to", to.into()),
                ("into", "sound".into()),
            ];
            steps.push(Step::make(id, fields));
        }
        let out: [(&str, Value); 2] = [("from", two.into()), ("to", Id::MAIN.into())];
        steps.push(Step::make(on, out));
        (steps, (rack, past))
    };
    let (steps, (rack, past)) = t.stage.make_steps(of);
    t.stage.edit(steps, person()).unwrap();
    let off = || vec![Step::set(rack, "on", false)];
    let no = t.stage.edit(off(), person());
    assert!(no.is_err(), "it's off with a way round it");
    let goes = t
        .stage
        .edit(vec![Step::Remove(past)], agent(When::AtBar(5)));
    goes.unwrap();
    assert!(t.stage.sound().get(past).is_some());
    t.stage.edit(off(), person()).unwrap();
    assert!(t.stage.sound().get(past).is_none());
    assert_eq!(t.stage.sound().value(rack, "on"), Some(false.into()));
}

/// The end of the song waits as a tempo does, and only of this one it can be that there's none.
#[test]
fn the_songs_end_waits_and_is_undone_as_a_tempo_is() {
    let mut t = tried();
    t.note(); // in a clip of ten bars
    // Bars that go round keep it playing after its end.
    let (from, to) = (Ticks(0), Ticks(8 * 3_840));
    let round = vec![Act::Loop(Loops::These { from, to })];
    t.stage.cue("loop", round, person().at(When::Now)).unwrap();
    let bar = |n: i64| Value::Time(Ticks((n - 1) * 3_840));
    let to = |to: Option<Value>| match to {
        Some(to) => vec![Step::set(Id::SONG, "end", to)],
        None => vec![Step::clear(Id::SONG, "end")],
    };
    let waits = |t: &Tried| {
        let all = t.stage.waits().into_iter();
        all.map(|one| (one.id, one.field, one.is, one.to))
            .collect::<Vec<_>>()
    };
    let one = |is: Option<Value>, to| vec![(Id::SONG, "end".to_string(), is, to)];
    let end = |t: &Tried| t.stage.sound().value(Id::SONG, "end");
    // One that's before bar 3, or nobody could hear it before then and it would land at once.
    let first = t.stage.edit(to(Some(bar(2))), agent(When::AtBar(3)));
    let first = first.unwrap().unwrap().number;
    assert_eq!((end(&t), t.waiting()), (None, vec![first]));
    assert_eq!(waits(&t), one(None, Some(bar(2))));
    // A person's is heard at once, and with its undo the other waits again.
    let by_hand = t.stage.edit(to(Some(bar(6))), person()).unwrap().unwrap();
    assert_eq!(end(&t), Some(bar(6)));
    t.undo(by_hand.number, person());
    assert_eq!(end(&t), None);
    assert_eq!(waits(&t), one(None, Some(bar(2))));
    t.stage.play_to(2 * SAMPLES + 100);
    assert_eq!((end(&t), waits(&t)), (Some(bar(2)), vec![]));
    t.stage.edit(to(None), agent(When::AtBar(5))).unwrap();
    assert_eq!(waits(&t), one(Some(bar(2)), None));
    t.stage.play_to(4 * SAMPLES + 100);
    assert_eq!((end(&t), waits(&t)), (None, vec![]));
    assert!(t.stage.sound() == t.stage.song().records());
}
