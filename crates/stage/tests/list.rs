//! The list of what's waiting is worked out after what was asked for is answered, a little at a time.
use common::both::finish;
use common::{all_nodes, by};
use song::{Id, Kind, Song, Step, Value};
use stage::{Ask, Asked, News, Stage, Told, Waiting, When};
use time::Ticks;

mod common;

const BAR: i64 = 3_840;
const SAMPLES: i64 = 96_000;
const MANY: usize = 6;

struct Held {
    stage: Stage,
    /// Each moves a note to where the next one's is, and plays a recording of its own that isn't loaded. The last moves
    /// its note out of the way. So the first needs all of them.
    edits: Vec<u64>,
    /// The note each of them moves.
    notes: Vec<Id>,
    /// Two notes that have nothing to do with those.
    free: [Id; 2],
}

fn time(ticks: i64) -> Value {
    Value::Time(Ticks(ticks))
}

fn agent() -> Ask {
    Ask::agent(by("agent")).at(When::Bar)
}

fn person() -> Ask {
    Ask::person(by("person"))
}

fn file(n: usize) -> String {
    format!("{n}.wav")
}

/// They're all held, a little after the start of bar 2, and nothing of the list has been worked out.
fn held() -> Held {
    let mut song = Song::new(all_nodes());
    let (track, mut steps) = song.new_track("Bass", 1, 1.0);
    let clip = song.new_id(Kind::Clip);
    let fields = [
        ("in", track.into()),
        ("name", "Line".into()),
        ("loop", time(20 * BAR)),
        ("from", time(0)),
        ("at", time(0)),
        ("for", time(40 * BAR)),
    ];
    steps.push(Step::make(clip, fields));
    let (mut notes, mut tapes) = (vec![], vec![]);
    for n in 0..MANY + 2 {
        let note = song.new_id(Kind::Note);
        let fields = [
            ("in", clip.into()),
            ("at", time(n as i64 * 960)),
            ("pitch", 60i64.into()),
            ("len", time(240)),
            ("vel", 100i64.into()),
        ];
        steps.push(Step::make(note, fields));
        notes.push(note);
        let tape = song.new_id(Kind::Node);
        let fields = [
            ("in", Value::from(track)),
            ("is", "tape".into()),
            ("name", "Tape".into()),
            ("on", true.into()),
        ];
        steps.push(Step::make(tape, fields));
        tapes.push(tape);
    }
    song.edit(steps, by("person")).unwrap();
    let mut stage = Stage::new(song, 48_000.0);
    stage.play();
    stage.play_to(100);
    let mut edits = vec![];
    for n in (0..MANY).rev() {
        let sample = stage.make_steps(|song| song.new_id(Kind::Sample));
        let fields = [
            ("name", "Recording".into()),
            ("file", file(n).as_str().into()),
            ("rate", 48_000i64.into()),
            ("frames", 100i64.into()),
            ("channels", 1i64.into()),
        ];
        let last = if n + 1 == MANY { 10 * BAR } else { 0 };
        let steps = vec![
            Step::make(sample, fields),
            Step::set(tapes[n], "set.reel", sample),
            Step::set(notes[n], "at", time((n as i64 + 1) * 960 + last)),
        ];
        edits.insert(0, stage.edit(steps, agent()).unwrap().unwrap().number);
    }
    assert_eq!(stage.play_to(SAMPLES + 1_000), []);
    stage.take_news();
    Held {
        stage,
        edits,
        free: [notes[MANY], notes[MANY + 1]],
        notes,
    }
}

impl Held {
    /// A person moves a free note, which lands at once and isn't simple: it could make room for something.
    fn moves(&mut self, at: i64) -> Asked {
        let steps = vec![Step::set(self.free[0], "at", time(12 * BAR + at))];
        let asked = self.stage.edit(steps, person()).unwrap().unwrap();
        assert!(asked.landed.is_some() && asked.waiting.is_none());
        asked
    }

    fn line(&self, n: usize) -> Waiting {
        let mut all = self.stage.waiting().into_iter();
        all.find(|w| w.number == self.edits[n]).unwrap()
    }

    /// A person removes the note that the fourth of them moves. So there's room for the third, and nothing before the
    /// fourth needs it or those after it any more.
    fn makes_room(&mut self) {
        let steps = vec![Step::Remove(self.notes[3])];
        let asked = self.stage.edit(steps, person()).unwrap().unwrap();
        assert!(asked.landed.is_some());
    }

    /// The list is whole, and right after that.
    fn has_room(&self) -> bool {
        let mut needs = self.edits[1..3].to_vec();
        needs.sort();
        let first = self.line(0);
        let loading: Vec<String> = first.loading.iter().map(|f| f.to_string()).collect();
        first.needs == needs && loading == [0, 1, 2].map(file) && self.line(2).needs.is_empty()
    }

    /// The list is whole: each needs those after it, and all of their recordings.
    fn is_whole(&self) -> bool {
        (0..MANY).all(|n| {
            let line = self.line(n);
            let mut needs = self.edits[n + 1..].to_vec();
            needs.sort();
            let loading: Vec<String> = line.loading.iter().map(|f| f.to_string()).collect();
            line.held
                && line.worked_out
                && line.needs == needs
                && loading == (n..MANY).map(file).collect::<Vec<_>>()
        })
    }
}

fn waits(news: &[News]) -> usize {
    let waits = |n: &&News| matches!(n.what, Told::Waits { .. });
    news.iter().filter(waits).count()
}

#[test]
fn the_list_comes_whole_and_everybody_is_told_at_once() {
    let mut t = held();
    for _ in 0..MANY {
        assert!(t.stage.work_on_the_list());
        assert_eq!(t.stage.take_news(), []);
        for n in 0..MANY {
            let line = t.line(n);
            assert!(line.held && !line.worked_out);
            assert!(line.needs.is_empty() && line.loading.is_empty());
        }
    }
    assert_eq!(t.stage.lists(), 0);
    assert!(!t.stage.work_on_the_list());
    assert!(t.is_whole());
    assert_eq!((waits(&t.stage.take_news()), t.stage.lists()), (MANY, 1));
    // Nothing is told or counted twice.
    assert!(!t.stage.work_on_the_list());
    assert_eq!((t.stage.take_news(), t.stage.lists()), (vec![], 1));
}

#[test]
fn the_last_whole_list_stands_until_the_next() {
    let mut t = held();
    finish(&mut t.stage);
    t.moves(0);
    assert!(t.is_whole(), "as it was");
    for _ in 0..MANY {
        assert!(t.stage.work_on_the_list());
        assert!(t.is_whole());
    }
    t.stage.take_news();
    assert!(!t.stage.work_on_the_list());
    assert!(t.is_whole());
    assert_eq!(t.stage.lists(), 2);
    assert_eq!(t.stage.take_news(), [], "it says the same as before");
}

#[test]
fn what_lands_halfway_begins_the_list_again() {
    let mut t = held();
    for at in 0..4 {
        t.moves(at);
        t.stage.work_on_the_list();
    }
    // Whatever was before, it begins again after a whole list.
    finish(&mut t.stage);
    t.moves(0);
    for _ in 0..MANY {
        t.stage.work_on_the_list();
    }
    t.makes_room();
    let before = t.stage.lists();
    while t.stage.lists() == before {
        t.stage.work_on_the_list();
    }
    assert!(t.has_room(), "{:?}", t.stage.waiting());
}

/// So many moves landed before it was finished that it goes on with what it had found, and then that isn't so any more.
fn held_with_old_answers() -> Held {
    let mut t = held();
    let next_is_whole = |t: &Held| {
        let mut stage = t.stage.clone();
        stage.work_on_the_list();
        stage.lists() > 0
    };
    for at in 0.. {
        t.moves(at);
        if next_is_whole(&t) {
            break;
        }
        t.stage.work_on_the_list();
    }
    t.makes_room();
    assert!(next_is_whole(&t), "it has kept them");
    t
}

#[test]
fn an_answer_that_was_kept_is_worked_out_again_after() {
    let mut t = held_with_old_answers();
    assert!(t.stage.work_on_the_list(), "there's more to do");
    finish(&mut t.stage);
    assert!(t.has_room(), "{:?}", t.stage.waiting());
}

#[test]
fn a_recording_that_loads_is_never_judged_by_an_old_answer() {
    let mut t = held_with_old_answers();
    let files = [0, 1, 2].map(file);
    let files = files.each_ref().map(String::as_str);
    // The first lacks nothing more. By the old answer it would, and then it would land right here.
    assert_eq!(t.stage.loaded(&files), None);
    let lands = t.line(0).lands.map(|at| at.sample);
    assert_eq!(lands, Some(2 * SAMPLES));
}

#[test]
fn what_has_gone_is_never_in_the_list() {
    let mut t = held();
    finish(&mut t.stage);
    // Nobody needs the first, so it can be cancelled.
    let first = t.edits[0];
    t.stage.cancel(first, by("person")).unwrap();
    let waiting = t.stage.waiting();
    assert_eq!(waiting.len(), MANY - 1);
    assert!(
        waiting
            .iter()
            .all(|w| w.number != first && !w.needs.contains(&first))
    );

    // Here all that the first needs lands, and the list from before still names them.
    let mut t = held();
    finish(&mut t.stage);
    let files: Vec<String> = (1..MANY).map(file).collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    t.stage.loaded(&files);
    assert!(!t.line(0).needs.is_empty());
    assert_eq!(t.stage.play_to(2 * SAMPLES + 1).len(), 1);
    assert!(t.line(0).needs.is_empty());
}

#[test]
fn a_stream_of_edits_still_gets_a_list_and_the_right_one_after_it() {
    let mut t = held();
    let mut without = 0;
    for turn in 0..100 {
        t.moves(turn);
        let before = t.stage.lists();
        t.stage.work_on_the_list();
        without = if t.stage.lists() > before {
            assert!(t.is_whole());
            0
        } else {
            without + 1
        };
        // As it promises. It begins again twice, and then goes through all of them.
        assert!(without < MANY + 4, "no list for {without} turns");
    }
    assert!(t.stage.lists() >= 9);
    finish(&mut t.stage);
    assert!(t.is_whole());
}

#[test]
fn an_answer_says_what_it_waits_for_even_halfway() {
    let mut t = held();
    t.stage.work_on_the_list();
    // To where the first of them was, which is only free once they have all moved.
    let steps = vec![Step::set(t.free[1], "at", time(0))];
    let asked = t.stage.edit(steps, person()).unwrap().unwrap();
    let line = asked.waiting.unwrap();
    let mut needs = t.edits.clone();
    needs.sort();
    assert!(line.held && line.worked_out);
    assert_eq!((line.needs, line.loading.len()), (needs, MANY));
    assert_eq!(t.stage.lists(), 0);
}

#[test]
fn a_recording_that_loads_halfway_doesnt_land_an_agents_edit_partway_through_a_bar() {
    for pieces in 0..=MANY + 1 {
        let mut t = held();
        for _ in 0..pieces {
            t.stage.work_on_the_list();
        }
        // The last needs only its own.
        assert_eq!(
            t.stage.loaded(&[&file(MANY - 1)]),
            None,
            "after {pieces} pieces"
        );
        let line = t.line(MANY - 1);
        assert_eq!(line.lands.map(|at| at.sample), Some(2 * SAMPLES));
        // The one before it still lacks another.
        assert_eq!(t.line(MANY - 2).lands, None);
        let landed = t.stage.play_to(2 * SAMPLES + 1);
        assert_eq!(landed[0].edits, [t.edits[MANY - 1]]);
    }
}

#[test]
fn recordings_that_load_together_are_looked_at_together() {
    let mut t = held();
    t.stage.work_on_the_list();
    let files: Vec<String> = (1..MANY).map(file).collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    assert_eq!(t.stage.loaded(&files), None);
    // All but the first are ready, and land together at the next bar. The first still needs its own.
    let landed = t.stage.play_to(2 * SAMPLES + 1);
    assert_eq!(landed.len(), 1);
    let mut edits = t.edits[1..].to_vec();
    edits.sort();
    assert_eq!(landed[0].edits, edits);
    finish(&mut t.stage);
    let line = t.line(0);
    assert_eq!(
        (line.needs, line.loading),
        (vec![], vec![file(0).as_str().into()])
    );
}

#[test]
fn looking_ahead_leaves_the_work_as_it_was() {
    let mut t = held();
    t.stage.loaded(&[&file(MANY - 1)]); // so that something lands at bar 3
    let left = |stage: &Stage| {
        let mut stage = stage.clone();
        let mut pieces = 1;
        while stage.work_on_the_list() {
            pieces += 1;
        }
        (pieces, stage.waiting())
    };
    loop {
        let before = left(&t.stage);
        assert_eq!(t.stage.coming(2 * SAMPLES + 1).len(), 1);
        assert_eq!(left(&t.stage), before);
        if !t.stage.work_on_the_list() {
            break;
        }
    }
}

/// The undo is held like what it takes back, but it's by someone else, who hasn't been told yet.
#[test]
fn whoever_cancels_is_told_what_the_undo_waits_for() {
    let mut held = held();
    let samples = held.stage.song().records().of(Kind::Sample);
    let sample = samples.map(|(id, _)| id).max().unwrap();
    let loud = |held: &Held, vel: i64| Step::set(held.free[1], "vel", vel);
    // Renaming a recording needs the edit that brings it. The loudness is changed after that, and that's undone, so taking
    // it back isn't as if it had never been.
    let steps = vec![Step::set(sample, "name", "Again"), loud(&held, 50)];
    let renames = held.stage.edit(steps, agent()).unwrap().unwrap().number;
    let steps = vec![loud(&held, 60)];
    let louder = held.stage.edit(steps, agent()).unwrap().unwrap().number;
    held.stage.undo(louder, agent()).unwrap();
    held.stage.play_to(2 * SAMPLES + 1_000);
    finish(&mut held.stage);
    held.stage.take_news();

    let cancelled = held.stage.cancel(renames, by("person")).unwrap();
    let undo = cancelled.undo.unwrap();
    finish(&mut held.stage);
    let waiting = held.stage.waiting();
    let line = waiting.iter().find(|line| line.number == undo).unwrap();
    assert!(line.held && line.needs.contains(&held.edits[0]), "{line:?}");
    let waits = News {
        to: by("person").who,
        number: undo,
        what: Told::Waits {
            needs: line.needs.clone(),
            loading: line.loading.clone(),
        },
    };
    assert!(held.stage.take_news().contains(&waits));
}

#[test]
fn a_recording_that_has_to_load_again_is_in_the_list_again() {
    let mut t = held();
    finish(&mut t.stage);
    // The first still needs others, so it stays held.
    t.stage.loaded(&[&file(0)]);
    finish(&mut t.stage);
    assert_eq!(t.line(0).loading.len(), MANY - 1);
    t.stage.not_loaded(&file(0));
    finish(&mut t.stage);
    assert!(t.is_whole(), "{:?}", t.stage.waiting());
}
