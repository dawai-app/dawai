//! Random sessions by a person and two agents, checked against a slower, simpler way to work out
//! what undo should do.
//!
//! `SONG_SESSIONS=100000` for more of them, `SONG_SEED=123` to start from one that failed.
use common::disk::Pretend;
use common::fits::{Plain, after, broken, leads_out_of_a_rack, lets_sound_out_twice};
use song::random::{Dice, allowed, apply_seen_whole, edit_seen_whole, proposed, racks, refused};
use song::saving::testing::Steps;
use song::*;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

mod common;

/// What happened, to be sure the sessions really did everything.
type Counts = BTreeMap<String, u64>;

/// Enough to have tried everything, whichever seed they start from. With fewer, that's luck, so it isn't asked.
const FULL: u64 = 500;

/// How many ways there are to be refused.
const WAYS: usize = 38;

#[test]
fn undo_returns_exactly_what_was_there() {
    sessions(100);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn undo_returns_exactly_what_was_there_in_full() {
    sessions(FULL);
}

fn sessions(usual: u64) {
    let from_outside = |name, usual| {
        let given = std::env::var(name).ok();
        given.map_or(usual, |n| n.parse::<u64>().expect("a number"))
    };
    let first = from_outside("SONG_SEED", 1);
    let end = first + from_outside("SONG_SESSIONS", usual);
    let (next, total) = (AtomicU64::new(first), Mutex::new(Counts::new()));
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut counts = Counts::new();
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= end {
                        break;
                    }
                    let run = AssertUnwindSafe(|| Session::new(seed).run(&mut counts));
                    if catch_unwind(run).is_err() {
                        next.store(end, Ordering::Relaxed); // the others can stop
                        panic!("run it again with: SONG_SEED={seed} SONG_SESSIONS=1 cargo test -p song --test sessions");
                    }
                }
                let mut total = total.lock().unwrap();
                for (what, n) in counts {
                    *total.entry(what).or_default() += n;
                }
            });
        }
    });
    let total = total.into_inner().unwrap();
    for (what, n) in &total {
        println!("{n:10}  {what}");
    }
    let ways = total.keys().filter(|k| k.starts_with("refused: ")).count();
    assert!(ways <= WAYS, "there's a new way to be wrong: change WAYS");
    if end - first >= FULL {
        let seen = |what: &str| total.keys().any(|k| k.starts_with(what));
        for kind in KINDS {
            // Racks are counted by what was done with them.
            let elsewhere = [Kind::Song, Kind::Rack].contains(&kind.kind);
            assert!(seen(&format!("made a {}", kind.name)) || elsewhere);
        }
        assert_eq!(ways, WAYS, "every way to be wrong was tried");
        for what in [
            "undone",
            "closed and opened again",
            "cleared up a send",
            "took out what the final mix started with",
            "undone a group",
            "undone the rest of a group",
            "undone one of a group",
            "a group started again",
            "a group started again, straight after the last time",
            "a group started again, brought back what it removed",
            "a group started again, and nothing was different",
            "no group to start again",
            "starting again refused: the group can't be undone",
            "starting again refused: the steps don't fit",
            "undo refused: changed",
            "undo refused: gone",
            "undo refused: what it needs is gone",
            "undo refused: added to",
            "undo refused: done",
            "racks: group",
            "racks: ungroup",
            "racks: take out a rack",
            "racks: add a macro",
            "racks: put into a rack",
            "racks: take out of a rack",
            "racks: pin",
            "racks: connect a rack's macro",
            "racks: move a rack",
            "racks: copy a rack",
            "racks: move into a rack",
            "racks: move after one in a rack",
            "racks: switch a rack",
            "racks: connect sound beside a rack",
        ] {
            assert!(total.contains_key(what), "no session had: {what}");
        }
        // Too rare to ask of so few.
        let rare = "undo refused: it wouldn't be valid";
        assert!(end - first < 10_000 || total.contains_key(rare), "{rare}");
    }
}

/// A field, or without one, whether a record is there.
type Spot = (Id, Option<String>);

struct Session {
    dice: Dice,
    /// Racks have dice of their own.
    racks: Dice,
    song: Song,
    /// As it was when it was new.
    first: Song,
    /// The song after each change. The first is before any.
    states: Vec<Records>,
    people: Vec<Who>,
    /// The groups that were undone, by their first change.
    ended: BTreeSet<u64>,
    /// The last change that started a group again.
    started: Option<u64>,
}

impl Session {
    fn new(seed: u64) -> Session {
        // Half of them start with something on the final mix, as a real new song does.
        let song = Song::new(if seed.is_multiple_of(2) {
            common::nodes_with_a_final_mix()
        } else {
            common::nodes_with_a_macro()
        });
        Session {
            // Seeds one apart would otherwise share most of their numbers.
            dice: Dice::new(seed.wrapping_mul(0xd1342543de82ef95)),
            racks: Dice::new(!seed),
            states: vec![song.records().clone()],
            first: song.clone(),
            song,
            people: ["person", "agent 1", "agent 2"].map(Who::new).to_vec(),
            ended: BTreeSet::new(),
            started: None,
        }
    }

    fn run(mut self, counts: &mut Counts) {
        let mut count = |what: String| *counts.entry(what).or_default() += 1;
        for turn in 0..120 {
            let by = self.somebody(turn);
            let done = self.states.len() as i64 - 1;
            match self.dice.whole(1, 20) {
                1..=5 if done > 0 => {
                    // Mostly something recent.
                    let oldest = if self.dice.one_in(3) {
                        1
                    } else {
                        (done - 8).max(1)
                    };
                    let number = self.dice.whole(oldest, done) as u64;
                    count(self.undo(number, by));
                }
                6 | 7 if self.song.change(self.newest()).is_some() => {
                    self.back_and_forth(done as u64)
                }
                8 => self.walk_back(),
                9 if self.dice.one_in(2) => {
                    // A cue or a landing takes a number too.
                    self.states.push(self.song.records().clone());
                    assert_eq!(self.song.new_number(), self.newest());
                }
                10 | 11 => {
                    let wrong = refused(&mut self.song, &mut self.dice);
                    let result = self.edit(wrong.steps.clone(), by);
                    let Err(refusal) = result else {
                        panic!("nothing wrong with {wrong:?}");
                    };
                    let id = refusal.id.unwrap();
                    // Good steps before it can be half of the circle. Then it's as true of what they moved.
                    let as_true = wrong.how == "a node inside itself"
                        && self
                            .moved_into_a_circle(&wrong.steps, wrong.id)
                            .contains(&id);
                    assert!(id == wrong.id || as_true, "{refusal}\n{wrong:?}");
                    if wrong.field.is_some() {
                        assert_eq!(refusal.field, wrong.field, "{refusal}\n{wrong:?}");
                    }
                    self.nothing_changed();
                    // Whether an id is new is for the song to say, and not for its records.
                    if !["an id used before", "an id nobody was given"].contains(&wrong.how) {
                        let whole = edit_seen_whole(self.song.records(), wrong.steps.clone());
                        assert!(whole.is_err(), "looking at it all: {wrong:?}");
                    }
                    count(format!("refused: {}", wrong.how));
                }
                12 | 13 => count(self.propose(by)),
                14 => {
                    count(self.start_again(by.clone()));
                    // A knob in a panel does it time after time, with nothing in between.
                    if self.dice.one_in(2) {
                        count(self.start_again(by));
                    }
                }
                _ => {
                    let steps = allowed(&mut self.song, &mut self.dice);
                    let before = self.song.records().clone();
                    let result = self.edit(steps.clone(), by);
                    let number = result.unwrap_or_else(|refusal| panic!("{refusal}\n{steps:?}"));
                    if number.is_none() {
                        self.nothing_changed();
                        continue;
                    }
                    self.note_state();
                    if let [Step::Remove(id)] = steps[..] {
                        let mut expected = before.taken_with(id);
                        expected.sort();
                        let gone = before.iter().map(|(id, _)| id);
                        let gone = gone.filter(|id| self.song.records().get(*id).is_none());
                        assert_eq!(gone.collect::<Vec<_>>(), expected);
                        // What has a slice in a setting stays.
                        let only_lines = expected.iter().all(|id| id.kind() == Kind::Entry);
                        assert!(only_lines || !before.is_slice(id), "{id}: {expected:?}");
                    }
                    if self.sends_were_cleared() {
                        count("cleared up a send".into());
                    }
                    for fact in &self.song.change(self.newest()).unwrap().facts {
                        let first = self.states[0].get(fact.id()).and_then(|r| r.get("is"));
                        if matches!(fact, Fact::Gone(..)) && first == Some(&"squash".into()) {
                            count("took out what the final mix started with".into());
                        }
                        match fact {
                            Fact::Made(id, _) => count(format!("made a {}", id.kind())),
                            Fact::Gone(id, _) => count(format!("removed a {}", id.kind())),
                            Fact::Set { id, .. } => count(format!("changed a {}", id.kind())),
                        }
                    }
                }
            }
            if self.racks.one_in(4) {
                let by = By::new(&self.racks.pick(&self.people).unwrap().clone(), turn, turn);
                self.racks(by).into_iter().for_each(&mut count);
            }
            if turn % 40 == 0 {
                self.check_everything();
            }
            // What comes after has to go just as it would have.
            if self.dice.one_in(60) {
                self.close_and_open();
                count("closed and opened again".into());
            }
        }
        self.check_everything();
        // Doing what each change did, one after the other, gives the same song.
        let mut copy = Records::new(self.song.records().nodes().clone());
        for change in self.song.since(0) {
            copy.apply(change.facts.clone()).unwrap();
        }
        assert!(copy == *self.song.records());
        if self.dice.one_in(3) {
            count(self.land_in_another_order());
        }
    }

    fn close_and_open(&mut self) {
        let steps = Steps::make(Pretend::default(), &self.first);
        let disk = steps.unwrap().close(&self.song).unwrap();
        let nodes = self.song.records().nodes().clone();
        let (song, _, notes) = Steps::open(disk, nodes).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        self.nothing_changed();
        assert!(song.records() == self.song.records());
        assert!(song.since(0).eq(self.song.since(0)));
        self.song = song;
        self.check_everything();
    }

    /// A second copy gets the changes in any order it can. Asking whether one fits says the same as
    /// doing it, changes nothing, and if it doesn't, says what to look for.
    fn land_in_another_order(&mut self) -> String {
        let mut copy = Records::new(self.song.records().nodes().clone());
        let changes = self.song.since(0).map(|c| c.facts.clone());
        let mut waiting: Vec<Vec<Fact>> = changes.collect();
        let mut in_a_row = 0;
        while !waiting.is_empty() && in_a_row < 200 {
            // One of the next few.
            let n = self.dice.whole(0, waiting.len().min(12) as i64 - 1) as usize;
            // Looking at everything each time would take most of the sessions' time.
            let before = self.dice.one_in(8).then(|| copy.clone());
            let same = |copy: &Records| {
                let same = before.as_ref().is_none_or(|before| before == copy);
                same && (before.is_none() || copy.lookups_are_right())
            };
            let asked = copy.would_apply(&waiting[n]);
            assert!(same(&copy));
            let done = copy.apply(waiting[n].clone());
            assert_eq!(asked, done);
            match done {
                Ok(()) => {
                    drop(waiting.remove(n));
                    in_a_row = 0;
                }
                Err(refusal) => {
                    assert!(same(&copy));
                    let named = refusal.causes.iter().any(|c| c.id.is_some());
                    assert!(named, "{refusal}");
                    in_a_row += 1;
                }
            }
        }
        copy.check().unwrap();
        let wrong = broken(&plain(&copy), copy.nodes());
        assert!(wrong.is_empty(), "{wrong:?}");
        if !waiting.is_empty() {
            // Two can each need the other gone first. Landing those together is for later.
            return "landed in another order, all but a few".into();
        }
        assert!(copy == *self.song.records());
        "landed in another order".into()
    }

    /// Nothing that only sends sound on is left without a cable out, if the last change removed one.
    /// Returns whether such a node went.
    fn sends_were_cleared(&self) -> bool {
        let records = self.song.records();
        let is = |record: &Record| record.get("is") == Some(&"sender".into());
        let from = |record: &Record| record.get("from").and_then(Value::id);
        let mut cleared = false;
        for fact in &self.song.change(self.newest()).unwrap().facts {
            let Fact::Gone(id, record) = fact else {
                continue;
            };
            cleared |= id.kind() == Kind::Node && is(record);
            let sender = from(record).filter(|id| records.get(*id).is_some_and(is));
            if let Some(sender) = sender {
                let mut cables = records.of(Kind::Cable);
                assert!(
                    cables.any(|(_, cable)| from(cable) == Some(sender)),
                    "{sender}"
                );
            }
        }
        cleared
    }

    /// Something that may not fit with the rest: it's done or refused as the other way to work it out
    /// says, and for the same kind of reason.
    fn propose(&mut self, by: By) -> String {
        let steps = proposed(&mut self.song, &mut self.dice);
        self.propose_these(steps, by)
    }

    /// Something with a rack, which may not fit either.
    fn racks(&mut self, by: By) -> Option<String> {
        let (what, steps) = racks(&mut self.song, &mut self.racks)?;
        let removes = steps.iter().any(|step| matches!(step, Step::Remove(_)));
        let fits = edit_seen_whole(self.song.records(), steps.clone()).is_ok();
        if removes && !fits {
            return None; // nothing here says why
        }
        let said = self.propose_these(steps, by);
        Some(format!("{}: {what}", if fits { "racks" } else { &said }))
    }

    fn propose_these(&mut self, steps: Vec<Step>, by: By) -> String {
        let removes = steps.iter().any(|step| matches!(step, Step::Remove(_)));
        let wrong = if removes {
            BTreeSet::new()
        } else {
            let before = plain(self.song.records());
            let (after, nodes) = (after(before.clone(), &steps), self.song.records().nodes());
            let mut wrong = broken(&after, nodes);
            if leads_out_of_a_rack(&before, &after, nodes) {
                wrong.insert(("out of a rack", Why::NotAllowed));
            }
            if lets_sound_out_twice(&before, &after, nodes) {
                wrong.insert(("out twice", Why::NotAllowed));
            }
            wrong
        };
        let whole = edit_seen_whole(self.song.records(), steps.clone());
        let result = self.song.edit(steps.clone(), by);
        assert_eq!(whole.is_ok(), result.is_ok(), "{whole:?}: {steps:?}");
        match result {
            Ok(number) => {
                assert!(wrong.is_empty(), "{wrong:?} wasn't noticed: {steps:?}");
                if number.is_some() {
                    self.note_state();
                }
                "it fits".into()
            }
            Err(refusal) => {
                let same = wrong.iter().any(|(_, why)| *why == refusal.why);
                assert!(same, "{refusal}\nbut really {wrong:?}: {steps:?}");
                self.nothing_changed();
                if refusal.why == Why::InTheWay {
                    assert!(!refusal.causes.is_empty(), "{refusal}");
                }
                let rules: Vec<_> = wrong.iter().map(|(rule, _)| *rule).collect();
                match rules[..] {
                    [rule] => format!("doesn't fit: {rule}"),
                    _ => "doesn't fit: more than one".into(),
                }
            }
        }
    }

    fn somebody(&mut self, turn: i64) -> By {
        let who = self.dice.pick(&self.people).unwrap().clone();
        By::new(&who, turn, turn)
    }

    /// An edit, half of the time in a group. Everyone uses the same few names for theirs, so names
    /// are used again after an undo, and others' edits come in between.
    fn edit(&mut self, steps: Vec<Step>, by: By) -> Result<Option<u64>, Refusal> {
        let name = self.dice.pick([None, None, Some("fills"), Some("intro")]);
        let Some(name) = name.unwrap() else {
            return self.song.edit(steps, by);
        };
        let who = by.who.clone();
        let result = self.song.edit_group(name, steps, by);
        if let Ok(Some(number)) = result {
            // It goes on with this person's last change of that name, unless that was undone as a
            // group since. Undoing it any other way doesn't end it.
            let earlier = self
                .song
                .since(0)
                .filter(|c| c.number < number && c.by.who == who);
            let last = earlier
                .filter_map(|c| c.group.clone())
                .rfind(|g| &*g.name == name);
            let going_on = last.filter(|g| !self.ended.contains(&g.first));
            let (first, place) = going_on.map_or((number, 1), |g| (g.first, g.place + 1));
            let group = self.song.change(number).unwrap().group.clone().unwrap();
            assert_eq!(
                (group.first, group.place, &*group.name),
                (first, place, name)
            );
            assert_eq!(self.song.group(&who, name), Some(first));
        }
        result
    }

    /// It's the same as undoing the group and then doing the steps, but it's one change in that group.
    fn start_again(&mut self, by: By) -> String {
        let (who, name) = (by.who.clone(), self.dice.pick(["fills", "intro"]).unwrap());
        let own = self.song.since(0).filter(|c| c.by.who == who);
        let last = own.filter_map(|c| c.group.clone());
        let last = last.filter(|g| &*g.name == name).last();
        let last = last.filter(|g| !self.ended.contains(&g.first));
        let undone = last.as_ref().map(|g| self.to_undo(g.first, true));
        let undone = undone.filter(|undone| !undone.is_empty());
        // Then the song has a quick way, that has to come to the same.
        let straight = undone.is_some() && self.started == Some(self.newest()) && {
            let newest = self.song.change(self.newest()).unwrap().group.as_ref();
            newest.map(|g| g.first) == last.as_ref().map(|g| g.first)
        };
        let mut other = self.song.clone();
        if let (Some(group), Some(_)) = (&last, &undone)
            && let Err(refusal) = other.undo(group.first, by.clone())
        {
            let steps = allowed(&mut self.song, &mut self.dice);
            let refused = self.song.draft_again(&who, name).err();
            assert_eq!(refused.as_ref(), Some(&refusal));
            let refused = self.song.edit_again(name, steps, vec![], by).unwrap_err();
            assert_eq!(refused, refusal);
            self.nothing_changed();
            return "starting again refused: the group can't be undone".into();
        }
        let steps = match self.dice.one_in(3) {
            true => proposed(&mut other, &mut self.dice),
            false => allowed(&mut other, &mut self.dice),
        };
        // The ids in them have to be given out here too.
        let next = other.new_id(Kind::Note).number();
        while self.song.new_id(Kind::Note).number() < next {}
        let draft = self.song.draft_again(&who, name).unwrap();
        assert!(draft.records() == other.records());
        drop(draft);
        self.nothing_changed();
        let expected = other.edit(steps.clone(), by.clone());
        let number = match self.song.edit_again(name, steps, vec![], by) {
            Ok(number) => number,
            Err(refusal) => {
                assert_eq!(Err(refusal), expected);
                self.nothing_changed();
                return "starting again refused: the steps don't fit".into();
            }
        };
        assert!(expected.is_ok(), "{expected:?}");
        assert!(self.song.records() == other.records());
        let Some(number) = number else {
            self.nothing_changed();
            return "a group started again, and nothing was different".into();
        };
        self.note_state();
        self.started = Some(number);
        let change = self.song.change(number).unwrap();
        let group = change.group.as_ref().unwrap();
        let (first, place) = last.map_or((number, 1), |g| (g.first, g.place + 1));
        assert_eq!(
            (group.first, group.place, &*group.name),
            (first, place, name)
        );
        assert!(change.undoes.is_empty() && change.ends.is_none());
        let what = |fact: &Fact| match fact {
            Fact::Set { id, field, .. } => (*id, Some(field.to_string())),
            fact => (fact.id(), None),
        };
        let spots: BTreeSet<Spot> = change.facts.iter().map(what).collect();
        assert_eq!(
            spots.len(),
            change.facts.len(),
            "each thing once: {change:?}"
        );
        let Some(undone) = undone else {
            return "no group to start again".into();
        };
        let facts = undone
            .iter()
            .flat_map(|n| &self.song.change(*n).unwrap().facts);
        let gone: BTreeSet<Id> = facts
            .filter(|fact| matches!(fact, Fact::Gone(..)))
            .map(Fact::id)
            .collect();
        let back = |fact: &Fact| matches!(fact, Fact::Made(id, _) if gone.contains(id));
        match change.facts.iter().any(back) {
            _ if straight => "a group started again, straight after the last time".into(),
            true => "a group started again, brought back what it removed".into(),
            false => "a group started again".into(),
        }
    }

    fn newest(&self) -> u64 {
        self.states.len() as u64 - 1
    }

    fn note_state(&mut self) {
        self.states.push(self.song.records().clone());
        let newest = self.song.since(0).next_back().unwrap();
        assert_eq!(newest.number, self.newest(), "numbers go up by one");
        // The tracks that went somewhere before this change, and don't now.
        let (was, now) = (
            &self.states[self.newest() as usize - 1],
            self.song.records(),
        );
        let tracks = now.of(Kind::Track).map(|(id, _)| id);
        let tracks = tracks.filter(|id| was.get(*id).is_some() && *id != Id::MAIN);
        let silent = tracks.filter(|id| now.goes_nowhere(*id) && !was.goes_nowhere(*id));
        let facts = &newest.facts;
        let silent: Vec<Id> = silent.collect();
        assert_eq!(now.left_going_nowhere(facts), silent, "{facts:?}");
        let is_off = |(_, rack): (Id, &Record)| rack.get("on").is_some();
        if now.of(Kind::Rack).any(is_off) {
            // Only what sound goes through, because looking at every note after each change takes long.
            let sounds = [Kind::Track, Kind::Rack, Kind::Node, Kind::Cable];
            let only = |records: &Records| -> Plain {
                let all = sounds.iter().flat_map(|kind| records.of(*kind));
                all.map(|(id, record)| (id, fields(record))).collect()
            };
            let twice = lets_sound_out_twice(&only(was), &only(now), now.nodes());
            assert!(!twice, "it's too loud with a rack off: {facts:?}");
        }
        self.is_short(&newest.title, &newest.lines);
        // And so are the words for it and the one before it together. One in four is still thousands.
        if self.newest().is_multiple_of(4) {
            let last: Vec<_> = self.song.since(self.newest().saturating_sub(2)).collect();
            let facts: Vec<_> = last.iter().flat_map(|c| c.facts.clone()).collect();
            let words = what_changed(self.song.records(), &facts);
            self.is_short(&words.title, &words.lines);
        }
    }

    /// Every change has words, and never too many.
    fn is_short(&self, title: &str, lines: &[String]) {
        assert!((1..=11).contains(&lines.len()), "{title}\n{lines:#?}");
        let more = |line: &String| line.starts_with("and ") && line.ends_with(" more");
        assert!(lines.len() < 11 || more(&lines[10]), "{lines:#?}");
        for text in lines.iter().map(String::as_str).chain([title]) {
            let length = text.chars().count();
            assert!((1..=200).contains(&length), "{length}: {text}");
            assert!(!text.contains(char::is_control), "{text:?}");
        }
    }

    fn nothing_changed(&self) {
        assert!(self.song.records() == self.states.last().unwrap());
        assert_eq!(self.song.since(self.newest()).count(), 0);
    }

    /// Undoing what was just done gives exactly what was there. Undoing that brings it back. It's only refused if a rack would be
    /// off again where sound comes out twice, after what was taken away before.
    fn back_and_forth(&mut self, number: u64) {
        let by = By::new(&self.people[0], 0, 0);
        let undo = match self.song.cancel(number, by.clone()) {
            Ok(undo) => undo,
            Err(refusal) => {
                let (now, before) = (self.song.records(), &self.states[number as usize - 1]);
                let twice = lets_sound_out_twice(&plain(now), &plain(before), now.nodes());
                assert!(twice, "{refusal}");
                self.nothing_changed();
                return;
            }
        };
        self.note_state();
        assert!(self.states[undo as usize] == self.states[number as usize - 1]);
        let facts = [number, undo].map(|n| self.song.change(n).unwrap().facts.clone());
        let words = what_changed(self.song.records(), &facts.concat());
        assert_eq!(words.title, "changed nothing in the end");
        let redo = self.song.undo(undo, by).unwrap();
        self.note_state();
        assert!(self.states[redo as usize] == self.states[number as usize]);
        assert_eq!(self.song.undone_by(number), None);
    }

    /// Several people change one field in turn. Undoing from the newest back works every time, and
    /// so does undoing those undos from the newest back.
    fn walk_back(&mut self) {
        let mut done = vec![];
        for _ in 0..self.dice.whole(2, 6) {
            let by = self.somebody(0);
            let key = self.dice.pick(["C major", "F minor", "Bb dorian"]).unwrap();
            let step = Step::set(Id::SONG, "key", key);
            if let Some(number) = self.song.edit(vec![step], by).unwrap() {
                self.note_state();
                done.push(number);
            }
        }
        for _ in 0..self.dice.whole(1, 3) {
            let mut undos = vec![];
            for number in done.into_iter().rev() {
                let by = self.somebody(0);
                let undo = self.song.undo(number, by).unwrap();
                self.note_state();
                assert!(self.states[undo as usize] == self.states[number as usize - 1]);
                undos.push(undo);
            }
            done = undos;
        }
    }

    fn undo(&mut self, number: u64, by: By) -> String {
        if self.song.change(number).is_none() {
            let refusal = self.song.undo(number, by).unwrap_err();
            assert_eq!(
                refusal.wrong,
                format!("{number} isn't a change to the song")
            );
            self.nothing_changed();
            return "undo refused: not a change".into();
        }
        let whole = !self.dice.one_in(4);
        let undone = self.to_undo(number, whole);
        let in_the_way = self.in_the_way(&undone);
        let result = match whole {
            true => self.song.undo(number, by),
            false => self.song.cancel(number, by),
        };
        match result {
            Ok(undo) => {
                assert!(!undone.is_empty(), "{number} was undone already");
                let must: Vec<_> = in_the_way.iter().filter(|(_, must)| **must).collect();
                assert!(must.is_empty(), "undoing {undone:?} lost {must:?}");
                let expected = self.without(&undone);
                self.note_state();
                self.is_exactly(&expected);
                let undoes = self.song.change(undo).unwrap().undoes.iter().copied();
                assert!(undoes.eq(undone.iter().rev().copied()));
                let group = self.group(number);
                if whole {
                    self.ended.insert(group[0]);
                }
                match (whole, group.len()) {
                    (_, 1) => "undone".into(),
                    (true, all) if all > undone.len() => "undone the rest of a group".into(),
                    (true, _) => "undone a group".into(),
                    (false, _) => "undone one of a group".into(),
                }
            }
            Err(refusal) => {
                self.nothing_changed();
                let listed = Refusal::MOST_CAUSES.min(refusal.causes_in_all as usize);
                assert_eq!(refusal.causes.len(), listed);
                let why = match refusal.why {
                    Why::AlreadyUndone => {
                        assert!(undone.is_empty(), "{refusal}");
                        "done"
                    }
                    Why::GoneSince if refusal.field.is_some() => {
                        self.needs_what_is_gone(&refusal, &undone);
                        let must = in_the_way.values().any(|must| *must);
                        assert!(!must, "{refusal}, but really {in_the_way:?}");
                        "what it needs is gone"
                    }
                    Why::ChangedSince | Why::GoneSince | Why::AddedToSince => {
                        assert!(!refusal.causes.is_empty());
                        for cause in &refusal.causes {
                            let change = cause.change.unwrap();
                            assert!(
                                in_the_way.contains_key(&change),
                                "undoing {undone:?} names {cause:?}, but only {in_the_way:?} are in the way\n{refusal}"
                            );
                            let by = &self.song.change(change).unwrap().by;
                            assert_eq!(cause.who.as_ref(), Some(&by.who));
                            // It did it since. An undo of something done since then only put back what
                            // was there.
                            let undid = &self.song.change(change).unwrap().undoes;
                            let new = |old: &u64| {
                                change > *old && (undid.is_empty() || undid.iter().any(|n| n < old))
                            };
                            assert!(undone.iter().any(new), "{change}: {refusal}\n{undone:?}");
                        }
                        match refusal.why {
                            Why::AddedToSince => "added to",
                            Why::GoneSince => "gone",
                            _ => "changed",
                        }
                    }
                    _ => {
                        let must: Vec<_> = in_the_way.iter().filter(|(_, m)| **m).collect();
                        assert!(must.is_empty(), "{refusal}, but really {must:?}");
                        // Going there some other way is refused too, and for the same reason.
                        let mut copy = self.song.records().clone();
                        let facts = self.facts_to(&self.without(&undone));
                        let seen_whole = apply_seen_whole(&copy, facts.clone());
                        assert!(seen_whole.is_err(), "looking at it all: {refusal}");
                        let really = copy.apply(facts).expect_err("it was refused for nothing");
                        assert_eq!(really.why, refusal.why, "{refusal}, but really {really}");
                        assert_ne!(really.wrong, "it isn't as this change expects");
                        // That would have to say who removed it.
                        assert_ne!(refusal.why, Why::NotThere, "{refusal}");
                        // It says whose change made it so.
                        let changes = refusal.causes.iter().filter_map(|c| c.change);
                        let changes: Vec<u64> = changes.collect();
                        if changes.is_empty() {
                            // Such as where something was taken away since: that's nowhere in the song to be named.
                            let (now, then) = (self.song.records(), self.without(&undone));
                            let twice = lets_sound_out_twice(&plain(now), &then, now.nodes());
                            assert!(twice, "{refusal} {undone:?}");
                            return "undo refused: a rack would let sound out twice".into();
                        }
                        let counts = self.counts();
                        for change in changes {
                            assert!(counts[change as usize], "{change} is undone: {refusal}");
                            assert!(!undone.contains(&change), "{change} is this one: {refusal}");
                            // An undo of something done since then only put back what was there.
                            let undid = &self.song.change(change).unwrap().undoes;
                            let nothing_new = undid.iter().all(|n| Some(n) > undone.first());
                            assert!(undid.is_empty() || !nothing_new, "{change}: {refusal}");
                        }
                        self.names_what_helps(
                            &refusal,
                            &undone,
                            self.song.change(number).unwrap().by.clone(),
                        );
                        "it wouldn't be valid"
                    }
                };
                format!("undo refused: {why}")
            }
        }
    }

    /// What these steps moved, of the nodes that this one would be inside with them, up to itself.
    fn moved_into_a_circle(&self, steps: &[Step], id: Id) -> BTreeSet<Id> {
        let mut into: BTreeMap<Id, Option<Id>> = BTreeMap::new();
        for step in steps {
            match step {
                Step::Set { id, field, to } if field == "in" => {
                    into.insert(*id, to.as_ref().and_then(Value::id));
                }
                Step::Make { id, fields } => {
                    let holder = fields.iter().find(|(field, _)| field == "in");
                    into.insert(*id, holder.and_then(|(_, to)| to.id()));
                }
                _ => {}
            }
        }
        let was = |id: Id| self.song.records().get(id)?.get("in")?.id();
        let (mut circle, mut next) = (BTreeSet::new(), Some(id));
        while let Some(one) = next.filter(|one| circle.insert(*one)) {
            next = into.get(&one).copied().unwrap_or_else(|| was(one));
        }
        assert_eq!(next, Some(id), "it isn't inside itself: {steps:?}");
        circle.retain(|one| into.contains_key(one));
        circle
    }

    /// Each change that's named made the thing in the way what it is now, and undoing the first one does something about it.
    fn names_what_helps(&self, refusal: &Refusal, undone: &BTreeSet<u64>, by: By) {
        let after = self.without(undone);
        let own: BTreeSet<Spot> = undone.iter().flat_map(|n| self.spots(*n)).collect();
        for cause in &refusal.causes {
            let (Some(id), Some(change)) = (cause.id, cause.change) else {
                continue; // it was there before the history
            };
            let spots = self.spots(change);
            assert!(spots.contains(&(id, cause.field.clone())), "{cause:?}");
            let then = self.states[change as usize].get(id).map(fields);
            let (then, now) = (then.unwrap(), &after[&id]);
            let same = |field: &str| {
                // What the undo itself puts back isn't that change's doing.
                let by_itself = own.contains(&(id, Some(field.into())));
                by_itself || then.get(field) == now.get(field)
            };
            let as_it_is = match &cause.field {
                Some(field) => same(field),
                // A clip that isn't in the way itself only decides which track its curves are for.
                None if id.kind() == Kind::Clip
                    && refusal.why == Why::NotAllowed
                    && refusal.id != Some(id) =>
                {
                    same("in")
                }
                None => what_decides(id.kind()).iter().all(|field| same(field)),
            };
            assert!(
                as_it_is,
                "undoing {undone:?} names {cause:?}, which left it as {then:?}, and it's {now:?}\n{refusal}"
            );
        }
        let first = refusal.fix.strip_prefix("Undo change ");
        let first = first.and_then(|fix| fix.strip_suffix(" first")?.parse().ok());
        let first: u64 = first.unwrap_or_else(|| panic!("it names no change: {refusal}"));
        assert!(Some(&first) > undone.first(), "{first}: {refusal}");
        let its = refusal.causes.iter().filter(|c| c.change == Some(first));
        let its: Vec<Id> = its.filter_map(|c| c.id).collect();
        let mut copy = self.song.clone();
        // Something else may have to be undone before it.
        if copy.cancel(first, by).is_ok() {
            let differs = |id: &Id| copy.records().get(*id) != self.song.records().get(*id);
            // An undo of several can move something there and back. Without it, the one that put it there can be undone.
            let and_back = |id: &Id| {
                let state = |n: u64| self.states[n as usize].get(*id);
                state(first - 1) == state(first)
            };
            assert!(
                its.iter().any(|id| differs(id) || and_back(id)),
                "undoing {first} does nothing about {its:?}: {refusal}"
            );
        }
    }

    /// Whether a change counts: nothing that counts has undone it. Worked out from nothing.
    fn counts(&self) -> Vec<bool> {
        let mut counts = vec![true; self.states.len()];
        for n in (1..self.states.len()).rev() {
            // Everything newer is settled by now.
            if counts[n] {
                for undone in self.song.change(n as u64).map_or(&[][..], |c| &c.undoes) {
                    counts[*undone as usize] = false;
                }
            }
        }
        counts
    }

    fn group(&self, number: u64) -> Vec<u64> {
        let first = |c: &Change| c.group.as_ref().map(|g| g.first);
        match first(self.song.change(number).unwrap()) {
            Some(group) => {
                let same = self.song.since(0).filter(|c| first(c) == Some(group));
                same.map(|c| c.number).collect()
            }
            None => vec![number],
        }
    }

    fn to_undo(&self, number: u64, whole: bool) -> BTreeSet<u64> {
        let counts = self.counts();
        let all = if whole {
            self.group(number)
        } else {
            vec![number]
        };
        all.into_iter().filter(|n| counts[*n as usize]).collect()
    }

    fn spots(&self, number: u64) -> BTreeSet<Spot> {
        let facts = self.song.change(number).unwrap().facts.iter();
        let spots = facts.map(|fact| match fact {
            Fact::Set { id, field, .. } => (*id, Some(field.to_string())),
            Fact::Made(id, _) | Fact::Gone(id, _) => (*id, None),
        });
        spots.collect()
    }

    /// The changes that still count and stop this undo, and whether they must: later ones that
    /// touched the same thing, and any that made something use what this would remove. A later
    /// change that was undone doesn't count, and nor does its undo.
    fn in_the_way(&self, undone: &BTreeSet<u64>) -> BTreeMap<u64, bool> {
        let counts = self.counts();
        let mut all = BTreeMap::new();
        // What the undo itself makes or removes.
        let spots = undone.iter().flat_map(|n| self.spots(*n));
        let removed: BTreeSet<Id> = spots.filter(|s| s.1.is_none()).map(|s| s.0).collect();
        for old in undone {
            let spots = self.spots(*old);
            // Being removed and brought back leaves a record's fields as they were, so for a field
            // that only matters if it's gone now. Unless a group that was started again brought it back otherwise.
            let gone = |id: Id| self.song.records().get(id).is_none();
            let same = |number: u64| {
                self.spots(number).iter().any(|(id, field)| {
                    let same = |f: &Option<String>| match (f, field) {
                        (Some(ours), None) => {
                            gone(*id) && !removed.contains(id)
                                || self.came_back_other(number, *id, ours)
                        }
                        (Some(ours), Some(theirs)) => ours == theirs,
                        (None, _) => true,
                    };
                    spots.iter().any(|(i, f)| i == id && same(f))
                })
            };
            for new in self.song.since(0) {
                if !counts[new.number as usize] || undone.contains(&new.number) {
                    continue;
                }
                let must = new.number > *old
                    && match &new.undoes[..] {
                        [] => same(new.number),
                        undid => undid.iter().any(|n| n < old && same(*n)),
                    };
                let names = |value: &Value| {
                    let id = value.id();
                    id.is_some_and(|id| spots.contains(&(id, None)))
                };
                let uses = new.facts.iter().any(|fact| match fact {
                    Fact::Made(_, record) => record.fields().any(|(_, value)| names(value)),
                    Fact::Set { now, .. } => now.as_ref().is_some_and(names),
                    Fact::Gone(..) => false,
                });
                if must || uses {
                    *all.entry(new.number).or_default() |= must;
                }
            }
        }
        all
    }

    /// Whether this change brought a record back with something else in this field than it had when it went. Only a group
    /// that's started again does that.
    fn came_back_other(&self, number: u64, id: Id, field: &str) -> bool {
        let made = self.song.change(number).unwrap().facts.iter();
        let made = made.rev().find_map(|fact| match fact {
            Fact::Made(made, record) if *made == id => Some(record),
            _ => None,
        });
        let older = self.song.since(0).filter(|c| c.number < number);
        let went = older.flat_map(|c| &c.facts).filter_map(|fact| match fact {
            Fact::Gone(gone, record) if *gone == id => Some(record),
            _ => None,
        });
        match (made, went.last()) {
            (Some(made), Some(went)) => made.get(field) != went.get(field),
            _ => false,
        }
    }

    /// The song now, with everything these changes touched as it was before the first of them.
    fn without(&self, undone: &BTreeSet<u64>) -> Plain {
        let mut first: BTreeMap<Spot, u64> = BTreeMap::new();
        for number in undone {
            for spot in self.spots(*number) {
                first.entry(spot).or_insert(*number);
            }
        }
        let before = |number: u64| &self.states[number as usize - 1];
        let mut song = plain(self.states.last().unwrap());
        for ((id, field), number) in &first {
            // Whether it's there comes first in the order, before its fields.
            match field {
                None => match before(*number).get(*id) {
                    Some(record) => drop(song.insert(*id, fields(record))),
                    None => drop(song.remove(id)),
                },
                // If it went and was brought back otherwise in between, as it was before it went is what counts.
                Some(_) if first.get(&(*id, None)).is_some_and(|whole| whole < number) => {}
                Some(field) => {
                    let was = before(*number).get(*id).and_then(|r| r.get(field));
                    match (song.get_mut(id), was) {
                        (Some(record), Some(was)) => {
                            record.insert(field.clone(), was.clone());
                        }
                        (Some(record), None) => {
                            record.remove(field);
                        }
                        (None, _) => {}
                    }
                }
            }
        }
        song
    }

    /// What to do to the song now to make it this, worked out without looking at any change.
    fn facts_to(&self, wanted: &Plain) -> Vec<Fact> {
        let now = self.song.records();
        let gone = now.iter().filter(|(id, _)| !wanted.contains_key(id));
        let mut facts: Vec<_> = gone.map(|(id, r)| Fact::Gone(id, r.clone())).collect();
        let known = self.states.iter().flat_map(|s| s.iter());
        let known =
            known.flat_map(|(_, r)| r.fields().map(|(field, _)| (field.to_string(), field)));
        let known: BTreeMap<String, Field> = known.collect();
        for (id, wanted) in wanted {
            // Something that isn't there is made as it last was, and then changed.
            let last = self.states.iter().rev().find_map(|s| s.get(*id)).unwrap();
            if now.get(*id).is_none() {
                facts.push(Fact::Made(*id, last.clone()));
            }
            let last = fields(last);
            let names: BTreeSet<_> = last.keys().chain(wanted.keys()).collect();
            for name in names {
                let (was, now) = (last.get(name).cloned(), wanted.get(name).cloned());
                if was != now {
                    let (id, field) = (*id, known[name]);
                    facts.push(Fact::Set {
                        id,
                        field,
                        was,
                        now,
                    });
                }
            }
        }
        facts
    }

    /// The causes are exactly the things this undo would name that aren't there, each with its name
    /// and the change that removed it.
    fn needs_what_is_gone(&self, refusal: &Refusal, undone: &BTreeSet<u64>) {
        let counts = self.counts();
        let after = self.without(undone);
        let named = after
            .values()
            .flat_map(|r| r.values())
            .filter_map(Value::id);
        let missing: BTreeSet<Id> = named.filter(|id| !after.contains_key(id)).collect();
        assert_eq!(refusal.causes_in_all as usize, missing.len(), "{refusal}");
        let listed: BTreeSet<Id> = refusal.causes.iter().filter_map(|c| c.id).collect();
        assert_eq!(listed.len(), refusal.causes.len());
        assert!(listed.is_subset(&missing), "{refusal}");
        for cause in &refusal.causes {
            let id = cause.id.unwrap();
            // It was still there when this was done, because this stopped naming it.
            let stopped = undone.iter().find(|n| {
                let mut facts = self.song.change(**n).unwrap().facts.iter();
                facts.any(|fact| match fact {
                    Fact::Set { was, .. } => was.as_ref().and_then(Value::id) == Some(id),
                    Fact::Gone(_, record) => record.fields().any(|(_, v)| v.id() == Some(id)),
                    Fact::Made(..) => false,
                })
            });
            let old = *stopped.unwrap();
            // What removed it since then and still counts, besides undos of undos.
            let removed = self.song.since(old).filter(|c| {
                let mut facts = c.facts.iter();
                counts[c.number as usize]
                    && facts.any(|fact| matches!(fact, Fact::Gone(gone, _) if *gone == id))
                    && (c.undoes.is_empty() || c.undoes.iter().any(|n| *n < old))
            });
            let removed: Vec<u64> = removed.map(|c| c.number).collect();
            // After undos of undos of older changes, several can count. It's gone because of the last.
            let last = removed.last().copied();
            assert_eq!(last, cause.change, "{refusal}");
            let last = last.unwrap();
            assert!(self.states[last as usize].get(id).is_none(), "{refusal}");
            let by = &self.song.change(last).unwrap().by;
            assert_eq!(cause.who.as_ref(), Some(&by.who));
            // As it was before that change, which may have renamed it first.
            let before = self.states[last as usize - 1].get(id);
            let name = before.and_then(|r| r.get("name")).and_then(Value::text);
            let called = cause.name.as_deref().unwrap_or("");
            // Long names are cut.
            let start: String = name.unwrap_or("").chars().take(30).collect();
            let shown = match start.trim() {
                "" => "Untitled",
                _ => &start,
            };
            assert!(name.is_none() || called.contains(shown), "{called}");
        }
    }

    fn is_exactly(&self, expected: &Plain) {
        let now = plain(self.song.records());
        if now == *expected {
            return;
        }
        for id in now.keys().chain(expected.keys()) {
            assert_eq!(now.get(id), expected.get(id), "{id}");
        }
    }

    /// Everything that's kept up to date along the way is the same when worked out from nothing.
    fn check_everything(&self) {
        let song = &self.song;
        song.records().check().unwrap();
        let wrong = broken(&plain(song.records()), song.records().nodes());
        assert!(wrong.is_empty(), "{wrong:?}");
        assert!(song.records().lookups_are_right());
        let mut set: BTreeMap<Spot, u64> = BTreeMap::new();
        let mut made = BTreeMap::new();
        // For each record, what really made it, from each change on that made it or brought it back.
        let mut makers: BTreeMap<Id, Vec<(u64, Option<u64>)>> = BTreeMap::new();
        for change in song.since(0) {
            for fact in &change.facts {
                match fact {
                    Fact::Set { id, field, .. } => {
                        set.insert((*id, Some(field.to_string())), change.number);
                    }
                    Fact::Made(id, _) => {
                        made.insert(*id, change.number);
                        // An undo brings back the same one as before the first that it undoes.
                        let removes = |n: &&u64| {
                            let mut facts = song.change(**n).unwrap().facts.iter();
                            facts.any(|fact| matches!(fact, Fact::Gone(gone, _) if gone == id))
                        };
                        let before = change.undoes.iter().filter(removes).min();
                        let all = makers.entry(*id).or_default();
                        let maker = match before {
                            Some(before) => all.iter().rfind(|(n, _)| n < before).and_then(|m| m.1),
                            None => Some(change.number),
                        };
                        all.push((change.number, maker));
                    }
                    Fact::Gone(..) => {}
                }
            }
        }
        for (id, record) in song.records().iter() {
            assert_eq!(song.made_by(id).map(|c| c.number), made.get(&id).copied());
            for (field, _) in record.fields() {
                let field = field.to_string();
                let last = song.last_changed(id, &field).map(|c| c.number);
                let expected = set.get(&(id, Some(field.clone())));
                let maker = makers.get(&id).and_then(|all| all.last()?.1);
                let expected = expected.copied().max(maker);
                assert_eq!(last, expected, "{id}.{field}");
            }
        }
        let counts = self.counts();
        for (n, counts) in counts.iter().enumerate().skip(1) {
            assert_eq!(song.undone_by(n as u64).is_none(), *counts, "change {n}");
        }
        let (who, half) = (&self.people[0], self.newest() / 2);
        let others = song
            .since(0)
            .filter(|c| c.number > half && c.by.who != *who);
        assert!(song.others_since(who, half).eq(others));
    }
}

/// The fields that say which place something has, or where a cable goes: what puts it in the way of something else.
fn what_decides(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Tempo | Kind::Signature => &["at"],
        Kind::Note => &["in", "at", "pitch"],
        Kind::Point => &["in", "at"],
        Kind::Clip => &["in", "row", "at", "for"],
        Kind::Curve => &["in", "node", "setting"],
        Kind::Entry => &["in", "set.at"],
        Kind::Cable => &["from", "tap", "to", "into"],
        _ => &[],
    }
}

fn fields(record: &Record) -> BTreeMap<String, Value> {
    let fields = record.fields();
    fields.map(|(f, v)| (f.to_string(), v.clone())).collect()
}

fn plain(records: &Records) -> Plain {
    let all = records.iter();
    all.map(|(id, record)| (id, fields(record))).collect()
}
