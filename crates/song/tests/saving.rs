//! Whatever is saved opens again as exactly the same song, wherever saving was stopped.
//!
//! For the two tests that go through whole songs in full, `-- --ignored in_full`:
//! `SAVING_SESSIONS=300 SAVING_EVERY=1` for more songs, and a crash at every byte. `SAVING_SEED=12` to start from one that
//! failed. `SAVING_MADE=1` to have them all begin with a song that was made before it was saved, not only every second one.
//! `SAVING_EVERY=97 SAVING_ENDS=1` for the same songs as at every byte, much sooner: at every byte near where a line or a
//! file begins or ends, and one in 97 between. With `SAVING_EVERY=1`, `SAVING_PARTS=40 SAVING_PART=0` is only the first
//! of 40 parts of the crashes, so that a run of hours can go on where it was stopped. The parts together are the whole, and
//! every part also has the two crashes that leave an end of a file empty, or only its second half.
//! `SAVING_VERSIONS=1` also makes versions of the songs and opens some of them, and looks after each crash whether they're
//! there and as they were.
//! `SAVING_VERSIONS=2` does that with half of the songs.
//! `SAVING_AS=1` also has each song go on in a new folder now and then, as "Save as" does, and looks whether both are whole at that
//! moment. The crashes after it are in the new one. `SAVING_AS=2` does that with half of the songs.
use common::disk::{Failed, Left, Pretend, Says};
use common::{all_nodes, by, make, nodes_with_a_final_mix, nodes_with_a_macro, set};
use song::random::{Dice, allowed};
use song::saving::testing::{Steps, made_before};
use song::saving::{Disk, Trouble, Versions};
use song::*;
use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;
use time::Ticks;

#[path = "saving/beside.rs"]
mod beside;
mod common;
#[path = "saving/inside.rs"]
mod inside;
#[path = "saving/real.rs"]
mod real;
#[path = "saving/save_as.rs"]
mod save_as;
#[path = "saving/versions.rs"]
mod versions;

fn asked(name: &str, usual: u64) -> u64 {
    let given = std::env::var(name).ok();
    given.map_or(usual, |n| n.parse().expect("a number"))
}

const PEOPLE: [&str; 3] = ["person", "agent 1", "agent 2"];

/// Everything someone could notice about a song and its history.
fn is_same(ours: &Song, theirs: &Song) {
    for (id, record) in ours.records().iter() {
        assert_eq!(Some(record), theirs.records().get(id), "{id}");
    }
    assert_eq!(ours.records().len(), theirs.records().len());
    assert!(theirs.records().lookups_are_right());
    assert!(ours.since(0).eq(theirs.since(0)), "the history is another");
    let both = [ours, theirs];
    for change in ours.since(0) {
        let undone = both.map(|song| song.undone_by(change.number));
        assert_eq!(undone[0], undone[1], "{}", change.number);
    }
    for who in PEOPLE.map(Who::new) {
        for group in ["fills", "intro"] {
            assert_eq!(ours.group(&who, group), theirs.group(&who, group));
        }
    }
    let number = |change: Option<&Change>| change.map(|c| c.number);
    for (id, record) in ours.records().iter() {
        let made = both.map(|song| number(song.made_by(id)));
        assert_eq!(made[0], made[1], "{id}");
        for (field, _) in record.fields() {
            let last = both.map(|song| number(song.last_changed(id, &field.to_string())));
            assert_eq!(last[0], last[1], "{id}.{field}");
        }
    }
}

/// Everyone who has worked on it gets a name, if they haven't got one.
fn name_everyone(song: &Song, people: &mut People) {
    for change in song.since(0) {
        let who = &change.by.who;
        let name = format!("{who} by name");
        match who.is_person() {
            true => people.person(who, &name),
            false => people.agent(who, &name),
        }
        .unwrap();
    }
}

/// Undoing any one change does the same to both, or is refused for the same reason.
fn undoes_the_same(ours: &Song, theirs: &Song) {
    for change in ours.since(0) {
        let [ours, theirs] = [ours, theirs].map(|song| {
            let mut song = song.clone();
            let undone = song.undo(change.number, by("person")).map(drop);
            (undone, song)
        });
        assert_eq!(ours.0, theirs.0);
        assert!(ours.1.records() == theirs.1.records());
    }
}

/// Someone at work on a song that's being saved.
struct Work {
    dice: Dice,
    song: Song,
    /// The song after each change, by its number, and before the first.
    states: Vec<(u64, Song)>,
    /// What nobody can make again, although nothing says any more that it was there: given out before the history.
    gone: Vec<Id>,
    /// The song's file in each version that was made, by its number less one.
    versions: Vec<Vec<u8>>,
    makes_versions: bool,
    saves_as: bool,
    saves: usize,
}

impl Work {
    fn new(seed: u64) -> Work {
        let song = Song::new(match seed.is_multiple_of(2) {
            true => nodes_with_a_final_mix(),
            false => nodes_with_a_macro(),
        });
        Work {
            dice: Dice::new(seed.wrapping_mul(0xd1342543de82ef95)),
            states: vec![(0, song.clone())],
            song,
            gone: vec![],
            versions: vec![],
            makes_versions: with_versions(seed),
            saves_as: with_save_as(seed),
            saves: 0,
        }
    }

    /// The same, with a song that was already made before anyone saved it, such as First song. Its history starts after
    /// that.
    fn on_a_made_song(seed: u64, most: i64) -> Work {
        let mut work = Work::new(seed);
        let [unused, removed] = [(); 2].map(|()| work.song.new_id(Kind::Section));
        let steps = [make(removed, "name=Gone at=0q"), Step::Remove(removed)];
        for step in steps {
            let done = work.song.edit(vec![step], by("person")).unwrap();
            work.states.push((done.unwrap(), work.song.clone()));
        }
        // Edits, groups, undos and cues.
        for _ in 0..work.dice.whole(1, most) {
            work.work();
        }
        let (song, last) = made_before(work.song);
        // An undo can have brought it back.
        let gone = [unused, removed]
            .into_iter()
            .filter(|id| song.records().get(*id).is_none());
        let gone = gone.collect();
        Work {
            dice: work.dice,
            states: vec![(last, song.clone())],
            song,
            gone,
            versions: vec![],
            makes_versions: work.makes_versions,
            saves_as: work.saves_as,
            saves: 0,
        }
    }

    /// The last change in this song, which can be the one its history starts after.
    fn last(&self, song: &Song) -> u64 {
        let last = song.since(0).next_back();
        last.map_or(self.states[0].0, |change| change.number)
    }

    /// One edit, undo or cue.
    fn work(&mut self) {
        let by = by(self.dice.pick(PEOPLE).unwrap());
        let newest = self.newest() as i64;
        let done = match self.dice.whole(1, 8) {
            1 | 2 if newest > 0 => {
                let number = self.dice.whole(1, newest) as u64;
                match self.dice.one_in(3) {
                    true => self.song.cancel(number, by).ok(),
                    false => self.song.undo(number, by).ok(),
                }
            }
            // Looked for ahead, as below: several at once, as when all agents are stopped.
            3 if newest > 4 && self.dice.clone().whole(1, 2) == 1 => {
                let numbers: Vec<u64> = (newest as u64 - 4..=newest as u64).collect();
                self.song.cancel_all(&numbers, by).unwrap().undo
            }
            3 => {
                self.song.new_number();
                None
            }
            _ => self.edit(by),
        };
        if let Some(number) = done {
            self.states.push((number, self.song.clone()));
        }
    }

    fn edit(&mut self, by: By) -> Option<u64> {
        let mut steps = allowed(&mut self.song, &mut self.dice);
        if self.dice.one_in(3) {
            steps.splice(0..0, a_detour(&self.song, &mut self.dice));
        }
        let player = self.song.records().of(Kind::Player).next();
        let player = player.map(|(id, _)| id);
        let by = By {
            player,
            title: self.dice.one_in(3).then(|| "\"mine\"\n→ \\ é".into()),
            date: -5,
            bar: self.dice.whole(-3, 90),
            ..by
        };
        let group = [None, Some("fills"), Some("intro")];
        let group = self.dice.pick(group).unwrap();
        // Looked for ahead, so all the rest of the song stays as it was. The bars needn't be ones that these steps move.
        let mut ahead = self.dice.clone();
        let moved = (0..ahead.whole(-9, 2)).map(|_| {
            let bars = ahead.whole(-4, 4);
            MovedBars {
                at: Ticks(ahead.whole(0, 99) * 1_280),
                by: Ticks(bars * 3_840),
                bar: ahead.whole(1, 99),
                bars,
            }
        });
        let done = self
            .song
            .edit_as(None, moved.collect(), &[], group, steps, by);
        done.unwrap()
    }

    /// The song just after this change.
    fn after(&self, number: u64) -> &Song {
        let found = self.states.iter().find(|(n, _)| *n == number);
        &found.expect("a change there was").1
    }

    fn newest(&self) -> u64 {
        self.states.last().unwrap().0
    }

    /// Saves in the ways the program does. What fails is tried again a few times.
    fn save(&mut self, steps: &mut Steps<Pretend>) {
        let (more, whole) = (self.dice.one_in(6), self.dice.one_in(4));
        let handed = self.newest();
        for tries in 0.. {
            let mut result = Ok(());
            for step in 0..3 {
                steps.disk().says = Says {
                    saved: 0,
                    handed,
                    given: steps.aside(),
                    versions: self.versions.len(),
                };
                steps.disk().says.saved = steps.saved();
                name_everyone(&self.song, &mut steps.people);
                result = result.and_then(|()| match step {
                    0 => steps.write_people().and_then(|()| steps.add(&self.song)),
                    1 if whole => steps.write_song(),
                    2 if more => steps.set_aside(),
                    _ => Ok(()),
                });
            }
            match result {
                Ok(()) => break,
                Err(e) => assert!(tries < 8, "{e}"),
            }
        }
        // Without the dice, so a song is the same with versions and without until one is opened. Three are enough: with more
        // of them each opening takes longer, and nothing else happens. By counting the saves, every song gets to both, with some
        // work between.
        self.saves += 1;
        if self.makes_versions && self.versions.len() < 3 && self.saves.is_multiple_of(3) {
            self.makes_a_version(steps);
        } else if self.makes_versions && self.saves % 3 == 1 && !self.versions.is_empty() {
            self.opens_a_version(steps, handed % self.versions.len() as u64 + 1);
        }
        if self.saves_as && self.saves.is_multiple_of(4) {
            self.goes_on_elsewhere(steps);
        }
    }

    /// "Save as": the song goes on in a new folder, and more is done to it in the middle of that. If the disk says no the old one goes on
    /// as if nothing had been, and it's tried again.
    fn goes_on_elsewhere(&mut self, steps: &mut Steps<Pretend>) {
        for tries in 0.. {
            assert!(tries < 8, "it fails again and again");
            let empty = steps.disk().another();
            let half = steps.half(empty, &self.song);
            let Ok(mut half) = half else {
                steps.disk().has_failed_elsewhere();
                continue;
            };
            let counts = half.disk().clone();
            steps.disk().counts_on(&counts);
            if tries == 0 {
                self.work();
            }
            self.saves_all(steps);
            let counts = steps.disk().clone();
            half.disk().counts_on(&counts);
            let went = steps.catches_up(&mut half, &self.song);
            let counts = half.disk().clone();
            steps.disk().counts_on(&counts);
            let Ok(left_out) = went else {
                continue;
            };
            assert_eq!(left_out, [""; 0]);
            self.are_both_whole(steps, &mut half);
            // What a crash could have left of the old one until then is still looked at.
            half.disk().moments = steps.disk().moments.take();
            half.disk().says = Says {
                saved: half.saved(),
                handed: self.newest(),
                given: half.aside(),
                versions: self.versions.len(),
            };
            let old = std::mem::replace(steps, half);
            // Closing that one can fail, and that's no loss.
            let _ = old.close(&self.song);
            return;
        }
    }

    fn saves_all(&mut self, steps: &mut Steps<Pretend>) {
        for tries in 0.. {
            steps.disk().says = Says {
                saved: steps.saved(),
                handed: self.newest(),
                given: steps.aside(),
                versions: self.versions.len(),
            };
            name_everyone(&self.song, &mut steps.people);
            match steps.write_people().and_then(|()| steps.add(&self.song)) {
                Ok(()) => return,
                Err(e) => assert!(tries < 8, "{e}"),
            }
        }
    }

    /// Right as the new one gets its name: whatever a crash leaves of it, it's all there, and so is the old one.
    fn are_both_whole(&self, old: &mut Steps<Pretend>, new: &mut Steps<Pretend>) {
        let nodes = self.song.records().nodes().clone();
        let moment = new.disk().moment();
        assert_eq!(moment.ways(), 1, "a name isn't on the disk yet");
        assert_eq!(moment.unsure(), 0, "something isn't on the disk yet");
        let opens = |disk: Pretend| {
            let (song, steps, notes) = Steps::open(disk, nodes.clone()).unwrap();
            assert!(notes.is_empty(), "{notes:?}");
            is_same(&self.song, &song);
            steps
        };
        let mut new = opens(moment.crash(0, Left::Part(0)));
        // The old one is on its disk too, up to this very change. Only what a step that failed has left behind may be unsure, and
        // nothing reads that.
        let has_failed = !old.disk().failed.is_empty();
        let moment = old.disk().moment();
        let (ways, unsure) = (moment.ways(), moment.unsure());
        assert!(has_failed || (ways, unsure) == (1, 0), "{ways} {unsure}");
        self.is_like(&mut new, opens(moment.killed()));
        for way in 0..ways {
            for left in BTreeSet::from([0, unsure / 2, unsure]) {
                self.is_like(&mut new, opens(moment.crash(way, Left::Part(left))));
            }
        }
    }

    /// Who was there, what was done beside it, and the versions.
    fn is_like(&self, new: &mut Steps<Pretend>, mut old: Steps<Pretend>) {
        assert!(new.people == old.people);
        let lines = |steps: &Steps<Pretend>| {
            let all = steps.beside.lines();
            all.map(|(_, line)| line.clone()).collect::<Vec<_>>()
        };
        assert_eq!(lines(new), lines(&old));
        let (ours, theirs) = (new.versions().unwrap(), old.versions().unwrap());
        assert_eq!((&ours.all, ours.on), (&theirs.all, theirs.on));
        for (number, its) in (1..).zip(&self.versions) {
            let file = new.disk().file(&format!("versions/{number}/song.jsonl"));
            assert!(file == its, "{number}");
        }
    }

    /// The song becomes this one, and the line that says so is saved.
    fn opens_a_version(&mut self, steps: &mut Steps<Pretend>, number: u64) {
        let version = steps.read_version(number).unwrap();
        let became = self.song.becomes(&version.song, "opened it", by("person"));
        let Some(change) = became.unwrap() else {
            return;
        };
        self.states.push((change, self.song.clone()));
        name_everyone(&self.song, &mut steps.people);
        steps.beside.add(versions::opened_line(number, change));
        for tries in 0.. {
            steps.disk().says = Says {
                saved: steps.saved(),
                handed: change,
                given: steps.aside(),
                versions: self.versions.len(),
            };
            let went = steps.write_people().and_then(|()| steps.add(&self.song));
            match went.and_then(|()| steps.write_beside()) {
                Ok(()) => break,
                Err(e) => assert!(tries < 8, "{e}"),
            }
        }
        let on = steps.versions().unwrap().on.unwrap();
        assert_eq!((on.version, on.changed), (number, false));
    }

    fn makes_a_version(&mut self, steps: &mut Steps<Pretend>) {
        for tries in 0.. {
            steps.disk().says.saved = steps.saved();
            match steps.make_version(&versions::new(None)) {
                // It can be there although the last step failed, and then asking again says so.
                Ok(made) if made.same && made.version <= self.versions.len() as u64 => break,
                Ok(made) => {
                    assert!(!made.same || tries > 0, "{made:?}");
                    assert_eq!(made.version, self.versions.len() as u64 + 1);
                    self.has_a_version(steps);
                    break;
                }
                Err(e) => assert!(tries < 8, "{e:?}"),
            }
        }
        steps.disk().says.versions = self.versions.len();
    }

    /// The newest one on the disk is the song as it is now.
    fn has_a_version(&mut self, steps: &mut Steps<Pretend>) {
        let number = self.versions.len() + 1;
        let file = steps.disk().file(&format!("versions/{number}/song.jsonl"));
        let file = file.clone();
        let nodes = self.song.records().nodes().clone();
        assert!(versions::song_in(&file, nodes) == *self.song.records());
        self.versions.push(file);
    }
}

/// Sets a field to something it can't be, on the way back to what it was. The change has both.
fn a_detour(song: &Song, dice: &mut Dice) -> Vec<Step> {
    let odd: [Value; 9] = [
        "t3".into(),
        "".into(),
        Id::MAIN.into(),
        time::Ticks(-7).into(),
        time::Ticks((1 << 60) + 1).into(),
        i64::MIN.into(),
        f64::NEG_INFINITY.into(),
        true.into(),
        1e-300.into(),
    ];
    let odd = dice.pick(odd).unwrap();
    // A time, a number, a count, a record, a text and an order.
    let fields = [
        (Kind::Tempo, "at"),
        (Kind::Tempo, "bpm"),
        (Kind::Signature, "top"),
        (Kind::Cable, "to"),
        (Kind::Track, "name"),
        (Kind::Track, "order"),
    ];
    let (kind, field) = dice.pick(fields).unwrap();
    let (id, record) = song.records().of(kind).next().unwrap();
    let back = record.get(field).unwrap().clone();
    vec![Step::set(id, field, odd), Step::set(id, field, back)]
}

/// Opens what a crash left, and looks whether it's what it should be.
fn opens(work: &Work, says: Says, disk: Pretend, torn: bool) {
    let nodes = work.song.records().nodes().clone();
    let recording = disk.recording();
    let (mut song, mut steps, notes) = Steps::open(recording, nodes.clone()).unwrap();
    let last = work.last(&song);
    let fits = (says.saved..=says.handed).contains(&last);
    assert!(fits, "it has {last}: {says:?}");
    is_same(work.after(last), &song);
    // Something that's written out of order leaves more than half a line, and that's told.
    assert!(notes.is_empty() || torn, "{notes:?}");
    // Every version that it's said to have, and perhaps one more, each just as it was made.
    let Versions { all, on, .. } = steps.versions().unwrap();
    let fits = (says.versions..=work.versions.len()).contains(&all.len());
    assert!(fits, "{} versions: {says:?}", all.len());
    for (one, number) in all.iter().rev().zip(1..) {
        assert_eq!((one.number, one.cant), (number, None));
        let file = steps.disk().file(&format!("versions/{number}/song.jsonl"));
        assert!(*file == work.versions[number as usize - 1], "{number}");
    }
    // No work is ever taken for being in a version that hasn't got it.
    if let Some(on) = on.filter(|on| !on.changed) {
        let its = steps.read_version(on.version).unwrap();
        let more = song.clone().becomes(&its.song, "opened it", by("person"));
        assert_eq!(more, Ok(None), "{}", on.version);
    }
    // Nobody's change is there without their name.
    for change in song.since(0) {
        let person = steps.people.get(&change.by.who).unwrap();
        assert_ne!(person.name, person.who.id());
    }
    // Nothing from before its history can be undone, or made again.
    for id in &work.gone {
        let refusal = song.edit(vec![make(*id, "name=Gone at=0q")], by("person"));
        let wrong = refusal.unwrap_err().wrong;
        assert!(wrong.contains("used before"), "{wrong}");
        let refusal = song.undo(work.states[0].0, by("person"));
        let wrong = refusal.unwrap_err().wrong;
        assert!(wrong.contains("too old"), "{wrong}");
    }
    // No number is given out twice.
    let given = (song.new_number(), song.new_id(Kind::Note).number());
    assert!(given.0 > says.given.0 && given.1 > says.given.1, "{says:?}");

    // A crash while it's being opened does no harm either.
    for moment in steps.disk().moments.take().unwrap() {
        for way in 0..moment.ways() {
            for left in [Left::Part(0), Left::Part(moment.unsure() / 2)] {
                let (again, ..) = Steps::open(moment.crash(way, left), nodes.clone()).unwrap();
                assert!(again.records() == song.records());
                assert!(again.since(0).eq(song.since(0)));
            }
        }
    }
    // And it goes on from there.
    let step = Step::set(Id::SONG, "name", "Afterwards");
    song.edit(vec![step], by("person")).unwrap();
    steps.add(&song).unwrap();
    let (again, _, notes) = Steps::open(steps.disk().clone(), nodes).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    is_same(&song, &again);
}

/// The program is killed, and opens the song again. Then the power goes, at any moment: nothing it has said is saved may
/// be lost, although it was the one before it that wrote that.
fn killed_and_then_a_crash(work: &Work, disk: Pretend) -> usize {
    let nodes = work.song.records().nodes().clone();
    let (mut song, mut steps, _) = Steps::open(disk.recording(), nodes.clone()).unwrap();
    let saved = steps.saved();
    let before = song.clone();
    steps.disk().says.saved = saved;
    steps.write_song().unwrap();
    let last = rename(&mut song, "Afterwards");
    steps.add(&song).unwrap();
    steps.disk().says.saved = last;
    steps.write_song().unwrap();
    let mut count = 0;
    for moment in steps.disk().moments.take().unwrap() {
        for way in 0..moment.ways() {
            for left in [Left::Part(0), Left::Part(moment.unsure() / 2)] {
                let (found, _, notes) =
                    Steps::open(moment.crash(way, left), nodes.clone()).unwrap();
                assert!(notes.is_empty(), "{notes:?}");
                let newest = work.last(&found);
                assert!(newest >= moment.says.saved, "{newest}: {:?}", moment.says);
                let same = [&before, &song].map(|s| s.records() == found.records());
                assert!(newest < saved || same[0] || same[1]);
                count += 1;
            }
        }
    }
    count
}

/// Which bytes a crash stops at, of so many that weren't synced. One in so many, from this one on, and always none, all
/// but one, and all of them. And all that are within 8 of one of these ends.
fn stops(unsure: usize, every: usize, from: usize, ends: &BTreeSet<usize>) -> BTreeSet<usize> {
    let mut stops: BTreeSet<usize> = (from..unsure).step_by(every).collect();
    stops.extend([0, unsure.saturating_sub(1), unsure]);
    for end in ends {
        stops.extend(end.saturating_sub(8)..=(end + 8).min(unsure));
    }
    stops
}

/// Whether versions are made of this song: of none, of each, or of four in every eight, so that a song of each sort is there
/// with them and without.
fn with_versions(seed: u64) -> bool {
    match asked("SAVING_VERSIONS", 0) {
        0 => false,
        1 => true,
        2 => seed / 4 % 2 == 1,
        other => panic!("SAVING_VERSIONS can't be {other}"),
    }
}

/// The same for "Save as": two in every four of them, so that it's with versions and without.
fn with_save_as(seed: u64) -> bool {
    match asked("SAVING_AS", 0) {
        0 => false,
        1 => true,
        2 => seed / 2 % 2 == 1,
        other => panic!("SAVING_AS can't be {other}"),
    }
}

fn near_ends() -> bool {
    asked("SAVING_ENDS", 0) == 1
}

/// Every place a crash could stop this disk at, or one byte in so many.
fn crash_everywhere(work: &Work, disk: &mut Pretend, every: usize) -> Count {
    let mut count = Count::default();
    let parts = asked("SAVING_PARTS", 1) as usize;
    let part = asked("SAVING_PART", 0) as usize;
    assert!(part < parts, "the first part is 0");
    for (n, moment) in disk.moments.take().unwrap().into_iter().enumerate() {
        if n % (every / 300 + 1) == 0 && n % parts == part {
            count.crashes += killed_and_then_a_crash(work, moment.killed());
        }
        let unsure = moment.unsure();
        let ends = match near_ends() {
            true => moment.ends(),
            false => BTreeSet::new(),
        };
        // From another byte each time.
        let mut bytes = stops(unsure, every, count.crashes % every, &ends);
        if every == 1 {
            // Inside a long row of equal ones it's the same wherever a crash comes, and there can be a million. Another
            // file may have the end of a line there.
            let some = stops(unsure, 97, 0, &moment.ends());
            for row in moment.equal() {
                bytes.retain(|n| !row.contains(n) || some.contains(n));
            }
        }
        count.left_out += (unsure + 1 - bytes.len()) * moment.ways();
        bytes.retain(|byte| byte % parts == part);
        let mut left: Vec<_> = bytes.iter().map(|n| (Left::Part(*n), false)).collect();
        // In every part: a run takes one part, and these are among the likeliest crashes.
        if unsure > 0 {
            left.extend([(Left::Empty, true), (Left::SecondHalf, true)]);
        }
        for (left, torn) in left {
            for way in 0..moment.ways() {
                opens(work, moment.says, moment.crash(way, left), torn);
                count.crashes += 1;
            }
        }
    }
    count
}

/// What went on in some sessions.
#[derive(Default)]
struct Count {
    crashes: usize,
    /// At the bytes that were passed over. With the crashes, as many as at every byte.
    left_out: usize,
    failed: Failed,
}

impl Count {
    fn add(&mut self, more: Count) {
        self.crashes += more.crashes;
        self.left_out += more.left_out;
        for (what, times) in more.failed {
            *self.failed.entry(what).or_default() += times;
        }
    }
}

/// Works on a song, saves it in between, closes it and opens it again, twice.
///
/// `fails` is which steps of the disk fail, after the one it's given. The work goes on until the first of them has come,
/// or a short song would never see it.
fn session(seed: u64, every: usize, fails: impl Fn(usize) -> Range<usize>) -> Count {
    // Every second one, with either set of nodes.
    let made = seed % 4 > 1 || asked("SAVING_MADE", 0) == 1;
    let mut work = match made {
        // Longer ones take too long for the full check.
        true => Work::on_a_made_song(seed, if every == 1 || near_ends() { 200 } else { 20 }),
        false => Work::new(seed),
    };
    let mut disk = on_a_disk(&work);
    let mut count = Count::default();
    for _ in 0..2 {
        let round = round(&mut work, &mut disk, every, &fails, 60);
        let any = !fails(0).is_empty();
        assert_eq!(!round.failed.is_empty(), any, "whether a step failed");
        count.add(round);
    }
    count
}

/// A new song only gets its folder's name once it's all there, so a crash before that leaves no song.
fn on_a_disk(work: &Work) -> Pretend {
    let mut steps = Steps::make(Pretend::default(), &work.song).unwrap();
    steps.disk().clone()
}

/// Opens it, saves it six times or until something has failed, but `most` times at most, and closes it.
fn round(
    work: &mut Work,
    disk: &mut Pretend,
    every: usize,
    fails: impl Fn(usize) -> Range<usize>,
    most: usize,
) -> Count {
    let newest = work.newest();
    disk.moments = Some(vec![]);
    disk.failed.clear();
    disk.says = Says {
        saved: newest,
        handed: newest,
        given: (newest, 0),
        versions: work.versions.len(),
    };
    let nodes = work.song.records().nodes().clone();
    let (song, mut steps, notes) = Steps::open(std::mem::take(disk), nodes).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    is_same(&work.song, &song);
    undoes_the_same(&work.song, &song);
    work.song = song;
    let fails = fails(steps.disk().steps());
    steps.disk().fails = fails.clone();
    for saves in 0..most {
        if saves >= 6 && (fails.is_empty() || steps.disk().steps() > fails.start) {
            break;
        }
        for _ in 0..work.dice.whole(1, 3) {
            work.work();
        }
        work.save(&mut steps);
    }
    steps.disk().fails = 0..0;
    let failed = steps.disk().failed.clone();
    // Nothing more is given out after this, so it can say exactly how far they got.
    let mut next = work.song.clone();
    steps.disk().says = Says {
        saved: steps.saved(),
        handed: work.newest(),
        given: (next.new_number() - 1, next.new_id(Kind::Note).number() - 1),
        versions: work.versions.len(),
    };
    *disk = steps.close(&work.song).unwrap();
    Count {
        failed,
        ..crash_everywhere(work, disk, every)
    }
}

fn sessions(every: usize, usual: Range<u64>, fails: fn(u64, usize) -> Range<usize>) {
    let every = asked("SAVING_EVERY", every as u64) as usize;
    let whole = every == 1 || asked("SAVING_PARTS", 1) == 1;
    assert!(whole, "further apart, the parts would leave some out");
    let first = asked("SAVING_SEED", usual.start);
    let end = first + asked("SAVING_SESSIONS", usual.end - usual.start);
    let next = AtomicU64::new(first);
    let count = at_once(|| {
        let mut count = Count::default();
        loop {
            let seed = next.fetch_add(1, Ordering::Relaxed);
            if seed >= end {
                return count;
            }
            let began = Instant::now();
            let run = || session(seed, every, |step| fails(seed, step));
            let Ok(more) = std::panic::catch_unwind(run) else {
                next.store(end, Ordering::Relaxed); // the others can stop
                panic!("run it again with {}", again(seed, every));
            };
            println!(
                "song {seed}, {} versions: {} crashes in {:.0} s",
                if with_versions(seed) {
                    "with"
                } else {
                    "without"
                },
                more.crashes,
                began.elapsed().as_secs_f64()
            );
            count.add(more);
        }
    });
    println!(
        "{} crashes, {} left out, and failed: {:?}",
        count.crashes, count.left_out, count.failed
    );
}

/// What to give checks/deep/song-saving to have this song again, with the same crashes.
fn again(seed: u64, every: usize) -> String {
    let (parts, part) = (asked("SAVING_PARTS", 1), asked("SAVING_PART", 0));
    let mut all = format!(
        "SAVING_SEED={seed} SAVING_SESSIONS=1 SAVING_PARTS={parts} SAVING_PART={part} SAVING_EVERY={every}"
    );
    for name in ["SAVING_ENDS", "SAVING_MADE"] {
        if asked(name, 0) == 1 {
            all += &format!(" {name}=1");
        }
    }
    all += &format!(" SAVING_VERSIONS={}", u8::from(with_versions(seed)));
    all += &format!(" SAVING_AS={}", u8::from(with_save_as(seed)));
    all
}

/// Has this done on a few threads.
fn at_once(work: impl Fn() -> Count + Sync) -> Count {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    let mut count = Count::default();
    std::thread::scope(|scope| {
        let all: Vec<_> = (0..threads).map(|_| scope.spawn(&work)).collect();
        for one in all {
            count.add(one.join().expect("it went well"));
        }
    });
    count
}

/// Two files at once: a new one with lines of 20 and 30 bytes, and one that had a line of 10 and gets one of 40.
#[test]
fn a_crash_stops_near_every_end_of_a_line() {
    let line = |long: usize| [&vec![b'a'; long - 1][..], b"\n"].concat();
    let mut disk = Pretend::default();
    disk.write("old", &line(10)).unwrap();
    disk.sync("old").unwrap();
    disk.sync_names("").unwrap();
    let mut disk = disk.recording();
    disk.write("new", &[line(20), line(30)].concat()).unwrap();
    disk.add("old", 10, &line(40)).unwrap();
    let moment = disk.moments.as_mut().unwrap().pop().unwrap();
    assert_eq!(moment.unsure(), 50);
    assert_eq!(moment.ends(), BTreeSet::from([0, 20, 40, 50]));
    let near: BTreeSet<_> = (0..=8).chain(12..=28).chain(32..=50).collect();
    assert_eq!(stops(50, 97, 60, &moment.ends()), near);
    assert!(moment.equal().is_empty());
    // Further apart, there's one in so many between.
    let far: BTreeSet<_> = (0..=8).chain([102, 199]).chain(292..=300).collect();
    assert_eq!(stops(300, 97, 5, &BTreeSet::from([0, 300])), far);
    // All but the first and the last 100 of 499 equal ones.
    disk.write("new", &line(500)).unwrap();
    let moment = disk.moments.unwrap().pop().unwrap();
    assert_eq!(moment.equal(), [101..399]);
}

/// A short song that's worked on from the start. In full it's two longer ones.
#[test]
fn a_crash_anywhere_leaves_the_song_whole() {
    let mut work = Work::new(SHORT);
    let mut disk = on_a_disk(&work);
    let count = round(&mut work, &mut disk, 20_000, |_| 0..0, 6);
    println!("{} crashes", count.crashes);
}

/// The same, and the song goes on in another folder, with what's done meanwhile.
#[test]
fn a_crash_after_the_song_went_on_elsewhere_leaves_it_whole() {
    for makes_versions in [false, true] {
        let mut work = Work {
            makes_versions,
            saves_as: true,
            ..Work::new(SHORT)
        };
        let mut disk = on_a_disk(&work);
        let count = round(&mut work, &mut disk, 20_000, |_| 0..0, 6);
        println!("{} crashes", count.crashes);
    }
}

/// Song 7 was made before it was saved, and song 8 wasn't. It doesn't begin at song 1, because that has a player with 100,000
/// letters of code and takes five times as long as these. checks/deep/song-saving has every song from 1 on.
#[test]
#[ignore = "takes seconds: checks/full/tests-in-full runs it"]
fn a_crash_anywhere_leaves_the_song_whole_in_full() {
    sessions(997, 7..9, |_, _| 0..0);
}

/// The disk says no when a change is in the history and has to be made certain. It's tried again, and a crash is still no
/// trouble. It's a short song that was made before it was saved. In full it's three longer ones, with other failures.
#[test]
fn a_disk_that_fails_loses_nothing() {
    let mut work = Work::on_a_made_song(SHORT, 5);
    let mut disk = on_a_disk(&work);
    let count = round(&mut work, &mut disk, 20_000, |step| step + 7..step + 8, 60);
    assert_eq!(count.failed, Failed::from([("sync", 1)]));
    println!("{} crashes, and failed: {:?}", count.crashes, count.failed);
}

/// The disk says no to one step, or to a few in a row.
///
/// It begins at song 8 because songs 3 and 6 take long: each has a player with 100,000 letters of code, and opening them
/// again reads it all. checks/deep/song-saving has every song from 1 on.
#[test]
#[ignore = "takes seconds: checks/full/tests-in-full runs it"]
fn a_disk_that_fails_loses_nothing_in_full() {
    sessions(1_999, 8..11, |seed, step| {
        // 12, 15 and 18 steps in, five times in a row, once and twice.
        let from = step + (seed as usize + 36) * 3 % 40;
        from..from + 1 + (seed as usize + 36) % 5
    });
}

/// Every step of a short song in turn, alone and with the two after it, so that none is left to luck.
#[test]
#[ignore = "checks/deep/song-saving runs it"]
fn whichever_step_fails_nothing_is_lost_all_of_it() {
    for is_made in [false, true] {
        let mut count = Count::default();
        for long in [1, 3] {
            // The first step at which nothing fails any more, because the song has no more of them.
            let (next, end) = (AtomicUsize::new(0), AtomicUsize::new(usize::MAX));
            count.add(at_once(|| {
                let mut count = Count::default();
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    if at >= end.load(Ordering::Relaxed) {
                        return count;
                    }
                    let mut work = match is_made {
                        true => Work::on_a_made_song(SHORT, 5),
                        false => Work::new(SHORT),
                    };
                    let mut disk = on_a_disk(&work);
                    let fails = |step| step + at..step + at + long;
                    let round = round(&mut work, &mut disk, 1_999, fails, 6);
                    if round.failed.is_empty() {
                        end.fetch_min(at, Ordering::Relaxed);
                    }
                    count.add(round);
                }
            }));
        }
        println!("{} crashes, and failed: {:?}", count.crashes, count.failed);
        for what in ["write", "add", "sync", "rename", "remove", "sync_names"] {
            assert!(count.failed.contains_key(what), "no {what} ever failed");
        }
    }
}

/// A short song in which everything is saved in every way there is, which the test above makes sure of.
const SHORT: u64 = 2;

/// A song with so many changes, closed.
fn closed(changes: usize) -> (Work, Pretend) {
    let mut work = Work::new(3);
    let steps = Steps::make(Pretend::default(), &work.song).unwrap();
    while work.states.len() <= changes {
        work.work();
    }
    let disk = steps.close(&work.song).unwrap();
    (work, disk)
}

type Opened = (Song, Steps<Pretend>, Vec<song::saving::Note>);

fn open(disk: Pretend) -> Result<Opened, String> {
    Steps::open(disk, all_nodes())
}

fn rename(song: &mut Song, name: &str) -> u64 {
    let step = Step::set(Id::SONG, "name", name);
    song.edit(vec![step], by("person")).unwrap().unwrap()
}

#[test]
fn a_full_disk_leaves_what_was_there() {
    let (work, disk) = closed(5);
    let before = work.newest();
    for room in (0..4_000).step_by(131) {
        let (mut song, mut steps, _) = open(disk.clone()).unwrap();
        rename(&mut song, "Bridge");
        let used = steps.disk().used();
        steps.disk().room = Some(used + room);
        let done = steps.add(&song).and_then(|()| steps.write_song());
        // Whether it fit or not, the song opens.
        let (found, ..) = open(steps.disk().with_room()).unwrap();
        if steps.saved() > before {
            assert!(found.records() == song.records());
        } else {
            assert!(done.is_err());
            is_same(work.after(before), &found);
        }
        // Once there's room, it's saved after all.
        steps.disk().room = None;
        let (found, ..) = open(steps.close(&song).unwrap()).unwrap();
        is_same(&song, &found);
    }
}

/// The whole song doesn't fit a second time, but one more edit does. The song's own file only makes opening quick.
#[test]
fn a_nearly_full_disk_still_takes_edits() {
    let (_, disk) = closed(5);
    let (mut song, mut steps, _) = open(disk).unwrap();
    let more = steps.disk().file("song.jsonl").len() - 1;
    let used = steps.disk().used();
    steps.disk().room = Some(used + more);
    for name in ["One", "Two", "Three", "Four"] {
        let change = rename(&mut song, name);
        steps.add(&song).unwrap();
        assert_eq!(steps.saved(), change);
        steps.write_song().unwrap_err();
    }
    let (found, _, notes) = open(steps.disk().with_room()).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    is_same(&song, &found);
}

/// After a crash the history is written anew, because its last changes may not be on the disk yet. There's no room for that
/// here, and still the song opens and can be changed.
#[test]
fn a_song_opens_after_a_crash_on_a_nearly_full_disk() {
    let mut song = Song::new(all_nodes());
    let mut steps = Steps::make(Pretend::default(), &song).unwrap();
    for name in ["One", "Two", "Three", "Four"] {
        rename(&mut song, name);
    }
    steps.add(&song).unwrap();
    let mut disk = steps.disk().clone();
    let before = disk.file("history.jsonl").clone();
    disk.room = Some(disk.used() + before.len() - 1);
    disk.clone().write("try", &before).unwrap_err();
    let (mut found, mut steps, notes) = open(disk).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    is_same(&song, &found);
    let last = rename(&mut found, "Five");
    steps.add(&found).unwrap();
    assert_eq!(steps.saved(), last);
    let (again, _, notes) = open(steps.disk().with_room()).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    is_same(&found, &again);
}

#[test]
fn a_song_without_its_first_limiter_opens_without_it() {
    let squash = |song: &Song| {
        let mut nodes = song.records().of(Kind::Node);
        let squash = nodes.find(|(_, node)| node.get("is") == Some(&"squash".into()));
        squash.map(|(id, _)| id)
    };
    // One that was taken out.
    let mut song = Song::new(nodes_with_a_final_mix());
    let mut steps = Steps::make(Pretend::default(), &song).unwrap();
    let id = squash(&song).unwrap();
    let out = song.edit(vec![Step::Remove(id)], by("person")).unwrap();
    steps.add(&song).unwrap();
    let crashed = steps.disk().clone();
    for disk in [crashed, steps.close(&song).unwrap()] {
        let (mut opened, ..) = Steps::open(disk, nodes_with_a_final_mix()).unwrap();
        is_same(&song, &opened);
        assert_eq!(squash(&opened), None);
        // It can still be brought back.
        opened.undo(out.unwrap(), by("person")).unwrap();
        assert_eq!(squash(&opened), Some(id));
    }
    // And one that never had it, although new ones do now.
    let song = Song::new(all_nodes());
    let steps = Steps::make(Pretend::default(), &song).unwrap();
    let disk = steps.close(&song).unwrap();
    let (opened, ..) = Steps::open(disk, nodes_with_a_final_mix()).unwrap();
    is_same(&song, &opened);
}

/// None can be put there any more, but no song is refused for it.
#[test]
fn a_song_with_a_source_on_its_final_mix_opens_and_lets_it_go() {
    let mut song = Song::new(nodes_with_a_final_mix());
    let mut steps = Steps::make(Pretend::default(), &song).unwrap();
    let (tape, cable) = (song.new_id(Kind::Node), song.new_id(Kind::Cable));
    let mute = song.records().own_node(Id::MAIN, Part::Mute).unwrap();
    let old = vec![
        make(tape, "in=main is=tape name=Tape on=yes"),
        make(cable, &format!("from={tape} to={mute} into=sound")),
    ];
    song.edit(old, by("person")).unwrap();
    steps.add(&song).unwrap();
    let disk = steps.close(&song).unwrap();
    let (mut opened, _, notes) = Steps::open(disk, nodes_with_a_final_mix()).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    is_same(&song, &opened);
    // It can still be turned and renamed.
    let turned = vec![
        Step::set(tape, "set.level", -6.0),
        Step::set(tape, "name", "Old"),
    ];
    opened.edit(turned, by("person")).unwrap();
    let before = opened.records().clone();
    let mut draft = opened.draft();
    draft.take_out(tape).unwrap();
    let out = draft.done().0;
    let out = opened.edit(out, by("person")).unwrap().unwrap();
    assert!(opened.records().get(tape).is_none());
    // Nor is an undo refused that brings it back.
    opened.undo(out, by("person")).unwrap();
    assert!(before == *opened.records());
}

/// The lines of a file, each with its end.
fn lines(disk: &mut Pretend, name: &str) -> Vec<Vec<u8>> {
    let all = disk.file(name).split_inclusive(|byte| *byte == b'\n');
    all.map(<[u8]>::to_vec).collect()
}

const HISTORY: &str = "history.jsonl";
const UNREAD: &str = "history-unread-1.jsonl";

/// Makes one line of the history something that can't be read.
fn spoil(disk: &mut Pretend, line: usize) {
    let mut all = lines(disk, HISTORY);
    all[line][0] = b'?';
    *disk.file(HISTORY) = all.concat();
}

#[test]
fn a_history_that_cant_be_read_doesnt_stop_the_song() {
    let (work, disk) = closed(8);
    let spoils: [fn(&mut Pretend); 4] = [
        |disk| disk.remove(HISTORY),
        |disk| disk.file(HISTORY).clear(),
        |disk| *disk.file(HISTORY) = b"\x00\xff rubbish\n\n{}".to_vec(),
        // It ends too soon, so the song has changes that aren't in it.
        |disk| *disk.file(HISTORY) = lines(disk, HISTORY)[..4].concat(),
    ];
    for spoil in spoils {
        let mut disk = disk.clone();
        spoil(&mut disk);
        let old = disk.has(HISTORY).then(|| disk.file(HISTORY).clone());
        let (mut song, mut steps, notes) = open(disk).unwrap();
        assert!(song.records() == work.song.records());
        assert_eq!(song.since(0).count(), 0);
        assert_eq!(notes.len(), 1);
        assert!(notes[0].says.contains("history can't be read"), "{notes:?}");
        assert_eq!(notes[0].trouble, Trouble::HistoryLost);
        // What was there isn't thrown away.
        assert_eq!(steps.disk().has(UNREAD), old.is_some());
        if let Some(old) = old {
            assert_eq!(*steps.disk().file(UNREAD), old);
        }
        // Undoing something old says why it can't be.
        let refusal = song.undo(1, by("person")).unwrap_err();
        assert!(refusal.wrong.contains("too old"), "{refusal}");
        // From here on there's a history again, and no more to say.
        let change = rename(&mut song, "Another");
        let (mut song, _, notes) = open(steps.close(&song).unwrap()).unwrap();
        assert_eq!(notes, []);
        song.undo(change, by("person")).unwrap();
        assert!(song.records() == work.song.records());
    }
}

/// Everything done after a spoiled line can still be undone just as before, except what needs what's lost.
#[test]
fn the_newest_part_of_a_broken_history_is_kept() {
    let (work, disk) = closed(14);
    for spoiled in 1..=14 {
        let mut disk = disk.clone();
        spoil(&mut disk, spoiled);
        let lost = work.states[spoiled].0;
        let (song, _, notes) = open(disk).unwrap();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(song.records() == work.song.records());
        assert!(song.since(0).eq(work.song.since(lost)), "{spoiled}");
        for change in work.song.since(0) {
            let n = change.number;
            let undo = |song: &Song| {
                let mut song = song.clone();
                let undone = song.undo(n, by("person"));
                undone.map(|_| song.records().clone())
            };
            let too_old = n <= lost || change.group.as_ref().is_some_and(|g| g.first <= lost);
            match (undo(&work.song), undo(&song)) {
                (_, Err(refusal)) if too_old => {
                    assert!(refusal.wrong.contains("too old"), "{refusal}");
                }
                (Ok(before), Ok(now)) => assert!(before == now, "{n}"),
                (Err(before), Err(now)) => assert_eq!(before.why, now.why),
                (before, now) => panic!("{n}: {:?}, {:?}", before.err(), now.err()),
            }
        }
    }
}

/// Changes that came after the song was last written are only in the history. A broken line before them doesn't lose them.
#[test]
fn what_came_after_a_broken_line_isnt_lost() {
    let (work, disk) = closed(6);
    let (mut song, mut steps, _) = open(disk).unwrap();
    assert!(song.records() == work.song.records());
    for name in ["One", "Two", "Three"] {
        rename(&mut song, name);
    }
    steps.add(&song).unwrap();
    // The first line says what the file is. Then come six changes that are in the song, and three that aren't.
    for (spoiled, name) in [(3, "Three"), (6, "Three"), (8, "One"), (9, "Two")] {
        let mut disk = steps.disk().clone();
        spoil(&mut disk, spoiled);
        let (song, mut steps, notes) = open(disk).unwrap();
        assert_eq!(song.records().name(Id::SONG), Some(name), "{notes:?}");
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(steps.disk().has(UNREAD));
    }
}

/// Each line can be read, but one doesn't say what this song had then. So it isn't known what undoing it would do.
#[test]
fn a_history_that_isnt_this_songs_is_noticed() {
    let mut song = Song::new(all_nodes());
    let steps = Steps::make(Pretend::default(), &song).unwrap();
    let changes = ["One", "Two", "Three"].map(|name| rename(&mut song, name));
    let mut disk = steps.close(&song).unwrap();
    let mut all = lines(&mut disk, HISTORY);
    let other = String::from_utf8(all[1].clone()).unwrap();
    all[1] = other
        .replace("\"now\":\"One\"", "\"now\":\"Uno\"")
        .into_bytes();
    *disk.file(HISTORY) = all.concat();
    let (opened, _, notes) = open(disk).unwrap();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(opened.records() == song.records());
    assert!(opened.since(0).eq(song.since(changes[0])));
}

/// A line is gone without a trace. The next would fit, but without what came before it's not what anyone had.
#[test]
fn nothing_is_done_after_a_gap() {
    let mut song = Song::new(all_nodes());
    let mut steps = Steps::make(Pretend::default(), &song).unwrap();
    let at = 1_798_032_720_000;
    let one = vec![Step::set(Id::SONG, "name", "One")];
    song.edit(one, By::new(&Who::new("person"), at, 1)).unwrap();
    rename(&mut song, "Two");
    let step = Step::set(Id::MAIN, "colour", 5i64);
    song.edit(vec![step], by("person")).unwrap();
    steps.add(&song).unwrap();
    let mut disk = steps.disk().clone();
    let mut all = lines(&mut disk, HISTORY);
    all.remove(2);
    *disk.file(HISTORY) = all.concat();
    let (opened, _, notes) = open(disk).unwrap();
    assert_eq!(notes.len(), 1, "{notes:?}");
    // And it's known when the last one that's there was made.
    assert_eq!(notes[0].trouble, Trouble::EndLost { after: Some(at) });
    assert_eq!(opened.records().name(Id::SONG), Some("One"));
    let colour = |song: &Song| song.records().value(Id::MAIN, "colour");
    assert_eq!(colour(&opened), colour(&Song::new(all_nodes())));
}

#[test]
fn a_song_from_a_newer_dawai_is_refused() {
    let (_, disk) = closed(3);
    let refused = |name: &str, from: &str, to: &str| {
        let mut disk = disk.clone();
        let text = String::from_utf8(disk.file(name).clone()).unwrap();
        assert!(text.contains(from), "{text}");
        *disk.file(name) = text.replacen(from, to, 1).into_bytes();
        open(disk).err().expect("it's refused")
    };
    for name in ["song.jsonl", HISTORY] {
        let why = refused(name, "\"version\":1", "\"version\":2");
        assert!(why.contains("newer dawai"), "{why}");
    }
    for (from, to) in [
        ("\"kind\":\"tempo\"", "\"kind\":\"swing\""),
        ("\"bpm\":", "\"beats\":"),
        ("\"records\":", "\"colours\":3,\"records\":"),
        ("\"is\":\"hush\"", "\"is\":\"hum\""),
        ("\"loop\":", "\"goes_round\":"),
    ] {
        let why = refused("song.jsonl", from, to);
        assert!(why.contains("a newer one"), "{why}");
    }
    // Losing its last line would leave a song that's fine by itself, but not this one.
    let mut cut = disk.clone();
    let all = lines(&mut cut, "song.jsonl");
    *cut.file("song.jsonl") = all[..all.len() - 1].concat();
    let why = open(cut).err().unwrap();
    assert!(why.contains("records, and has"), "{why}");
}

/// What a newer dawai made since the song was last written is only in the history. Opening without it would lose it.
#[test]
fn something_newer_in_the_history_is_refused_if_the_song_hasnt_got_it() {
    let mut song = Song::new(all_nodes());
    let mut steps = Steps::make(Pretend::default(), &song).unwrap();
    let node = song.new_id(Kind::Node);
    let made = make(node, "in=main is=wobbler name=W on=yes set.speed=5.0");
    song.edit(vec![made], by("person")).unwrap();
    song.edit(vec![Step::Remove(node)], by("person")).unwrap();
    rename(&mut song, "One");
    steps.add(&song).unwrap();
    let not_yet = steps.disk().clone();
    let written = steps.close(&song).unwrap();
    for (from, to) in [
        ("\"wobbler\"", "\"warbler\""),
        ("\"speed\"", "\"spin\""),
        ("\"kind\":\"node\"", "\"kind\":\"nook\""),
        ("\"did\":", "\"why\":3,\"did\":"),
    ] {
        let newer = |disk: &Pretend| {
            let mut disk = disk.clone();
            let text = String::from_utf8(disk.file(HISTORY).clone()).unwrap();
            assert!(text.contains(from), "{text}");
            *disk.file(HISTORY) = text.replace(from, to).into_bytes();
            open(disk)
        };
        let why = newer(&not_yet).err().expect("it's refused");
        assert!(why.contains("a newer one"), "{why}");
        // Once the song itself has what came of it, that's only a part of the history that can't be read.
        let (opened, _, notes) = newer(&written).unwrap();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(opened.records() == song.records());
    }
}

/// Puts a field that nobody knows in these lines of the history.
fn put_something_new(disk: &mut Pretend, new: &[usize]) {
    let mut all = lines(disk, HISTORY);
    for line in new {
        let text = String::from_utf8(all[*line].clone()).unwrap();
        let with = text.replacen("\"did\":", "\"why\":3,\"did\":", 1);
        assert_ne!(with, text);
        all[*line] = with.into_bytes();
    }
    *disk.file(HISTORY) = all.concat();
}

/// The song has the change already, so all that's lost is undoing it and what came before. It can be the very last one.
#[test]
fn something_newer_that_the_song_has_doesnt_stop_it() {
    let (work, disk) = closed(8);
    // The first line says what the file is. The last of them is the song's last change.
    for new in [&[8][..], &[7, 8], &[5], &[1, 2, 3, 4, 5, 6, 7, 8]] {
        let mut disk = disk.clone();
        put_something_new(&mut disk, new);
        let old = disk.file(HISTORY).clone();
        let (mut song, mut steps, notes) = open(disk).unwrap();
        assert!(song.records() == work.song.records());
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].says.contains("oldest part"), "{notes:?}");
        assert_eq!(notes[0].trouble, Trouble::OldestLost);
        assert_eq!(*steps.disk().file(UNREAD), old);
        let lost = work.states[*new.last().unwrap()].0;
        assert!(song.since(0).eq(work.song.since(lost)), "{new:?}");
        for number in [lost, work.states[1].0] {
            let refusal = song.undo(number, by("person")).unwrap_err();
            assert!(refusal.wrong.contains("too old"), "{refusal}");
        }

        // It goes on from there like any other.
        let change = rename(&mut song, "Another");
        assert!(change > work.newest());
        let (mut again, mut steps, notes) = open(steps.close(&song).unwrap()).unwrap();
        assert_eq!(notes, []);
        is_same(&song, &again);
        assert_eq!(*steps.disk().file(UNREAD), old);
        again.undo(change, by("person")).unwrap();
        assert!(again.records() == work.song.records());
    }
}

/// What came after the song's last change is only in the history. If any of that is newer, opening would lose it.
#[test]
fn something_newer_that_the_song_hasnt_got_is_refused() {
    let (_, disk) = closed(6);
    let (mut song, mut steps, _) = open(disk).unwrap();
    for name in ["One", "Two"] {
        rename(&mut song, name);
    }
    steps.add(&song).unwrap();
    // Lines 7 and 8 aren't in the song. Its own last change can be newer as well, or damaged.
    for new in [&[7][..], &[8], &[7, 8], &[6, 7], &[6, 8]] {
        for spoiled in [None, Some(6)] {
            let mut disk = steps.disk().clone();
            put_something_new(&mut disk, new);
            if let Some(line) = spoiled {
                spoil(&mut disk, line);
            }
            let why = open(disk).err().expect("it's refused");
            assert!(why.contains("a newer one"), "{new:?}: {why}");
        }
    }
    // If only the last change that it has is newer, what came after is done as ever.
    let mut disk = steps.disk().clone();
    put_something_new(&mut disk, &[6]);
    let (opened, _, notes) = open(disk).unwrap();
    assert!(opened.records() == song.records());
    assert_eq!(notes.len(), 1, "{notes:?}");
}

/// The song's last change can't be read at all. A newer line before it says by its number that the song has it.
#[test]
fn a_damaged_line_has_no_place_and_a_newer_one_has() {
    let (work, disk) = closed(6);
    let last_line = |changes: [(&str, &str); 2]| {
        let mut disk = disk.clone();
        let mut all = lines(&mut disk, HISTORY);
        let mut text = String::from_utf8(all[6].clone()).unwrap();
        for (from, to) in changes {
            assert!(text.contains(from), "{text}");
            text = text.replacen(from, to, 1);
        }
        all[6] = text.into_bytes();
        *disk.file(HISTORY) = all.concat();
        disk
    };
    let mut older = disk.clone();
    put_something_new(&mut older, &[5]);
    spoil(&mut older, 6);
    // Its date is wrong too, so it's damaged. What it says of its number doesn't count.
    let damaged = last_line([
        ("\"did\":", "\"why\":3,\"did\":"),
        ("\"date\":", "\"date\":\"?\",\"was\":"),
    ]);
    for disk in [older, damaged] {
        let (song, _, notes) = open(disk).unwrap();
        assert!(song.records() == work.song.records());
        assert_eq!(song.since(0).count(), 0);
        assert!(notes[0].says.contains("history can't be read"), "{notes:?}");
    }
    // Something newer in its group, and no number that can be read: it may have come later.
    let group = "\"group\":{\"first\":1,\"name\":\"fills\",\"place\":1,\"why\":3},\"undoes\":";
    let unknown = last_line([("\"edit\":", "\"edits\":"), ("\"undoes\":", group)]);
    let why = open(unknown).err().expect("it's refused");
    assert!(why.contains("a newer one"), "{why}");
}

/// Some programs write a number without its point.
#[test]
fn a_whole_number_is_taken_where_only_a_number_fits() {
    let mut song = Song::new(all_nodes());
    let steps = Steps::make(Pretend::default(), &song).unwrap();
    let [node, hand] = [(); 2].map(|()| song.new_id(Kind::Node));
    let cable = song.new_id(Kind::Cable);
    let (curve, point) = (song.new_id(Kind::Curve), song.new_id(Kind::Point));
    let made = vec![
        make(
            node,
            "in=main is=wobbler name=W on=yes set.speed=800.0 set.count=4",
        ),
        make(hand, "in=main is=hand name=H on=yes"),
        make(
            cable,
            &format!("from={hand} to={node} into=speed amount=7.0"),
        ),
        make(curve, &format!("node={node} setting=depth")),
        make(point, &format!("in={curve} at=0q value=50.0 then=hold")),
    ];
    song.edit(made, by("person")).unwrap();
    let mut disk = steps.close(&song).unwrap();
    let text = String::from_utf8(disk.file("song.jsonl").clone()).unwrap();
    for number in [
        "\"speed\":800",
        "\"amount\":7",
        "\"value\":50",
        "\"bpm\":120",
    ] {
        let whole = text.replace(&format!("{number}.0"), number);
        assert_ne!(whole, text, "{number}");
        *disk.file("song.jsonl") = whole.into_bytes();
        let (opened, _, notes) = open(disk.clone()).unwrap();
        assert_eq!(notes, []);
        is_same(&song, &opened);
    }
}

/// The largest id in the song and its history.
fn largest_id(song: &Song) -> u64 {
    let ids = song.records().iter().map(|(id, _)| id);
    let facts = song.since(0).flat_map(|c| &c.facts);
    let ids = ids.chain(facts.map(Fact::id)).map(Id::number);
    ids.max().unwrap()
}

#[test]
fn lost_numbers_go_on_far_from_the_largest() {
    let (work, mut disk) = closed(6);
    let largest = largest_id(&work.song);
    disk.remove("numbers.json");
    let (mut song, ..) = open(disk).unwrap();
    assert_eq!(song.new_number(), work.newest() + 1_000_001);
    assert_eq!(song.new_id(Kind::Note).number(), largest + 1_000_001);
}

/// An older one was put back, such as from a backup. What the song and its history have used isn't given out again.
#[test]
fn numbers_that_are_behind_go_on_from_the_largest() {
    let (work, mut disk) = closed(6);
    let largest = largest_id(&work.song);
    let old = "{\"dawai\":\"numbers\",\"version\":1,\"changes\":1,\"ids\":1}\n";
    *disk.file("numbers.json") = old.into();
    let (mut song, _, notes) = open(disk).unwrap();
    assert_eq!(notes, []);
    assert_eq!(song.new_number(), work.newest() + 1);
    assert_eq!(song.new_id(Kind::Note).number(), largest + 1);
}

/// Nothing says any more that there was something with this id. It still can't be made again: someone may remember it.
#[test]
fn an_id_from_a_lost_history_isnt_used_again() {
    let mut song = Song::new(all_nodes());
    let steps = Steps::make(Pretend::default(), &song).unwrap();
    let hand = song.new_id(Kind::Node);
    let made = || vec![make(hand, "in=main is=hand name=H on=yes")];
    song.edit(made(), by("person")).unwrap();
    song.edit(vec![Step::Remove(hand)], by("person")).unwrap();
    let mut disk = steps.close(&song).unwrap();
    disk.remove(HISTORY);
    let (mut opened, ..) = open(disk).unwrap();
    let refusal = opened.edit(made(), by("person")).unwrap_err();
    assert!(refusal.wrong.contains("used before"), "{refusal}");
}

/// A private try keeps the ids of what it would make, also while its song is closed. Whoever has it tells the song, which then takes
/// those, once each, and no other old ones.
#[test]
fn an_id_that_was_given_out_and_never_used_can_still_be_made() {
    let mut song = Song::new(all_nodes());
    let steps = Steps::make(Pretend::default(), &song).unwrap();
    let [tried, other] = [Kind::Node; 2].map(|kind| song.new_id(kind));
    let hand = |id| vec![make(id, "in=main is=hand name=H on=yes")];
    let (mut opened, mut steps, _) = open(steps.close(&song).unwrap()).unwrap();
    rename(&mut opened, "Newer");
    let refused = |song: &mut Song, id| {
        let refusal = song.edit(hand(id), by("person")).unwrap_err();
        assert!(refusal.wrong.contains("used before"), "{refusal}");
    };
    refused(&mut opened, tried);
    opened.can_still_make([tried]);
    refused(&mut opened, other);
    let made = opened.edit(hand(tried), by("person")).unwrap().unwrap();
    steps.add(&opened).unwrap();

    let (mut again, ..) = open(steps.close(&opened).unwrap()).unwrap();
    is_same(&opened, &again);
    assert!(again.records().get(tried).is_some());
    again.undo(made, by("person")).unwrap();
    assert!(again.records().get(tried).is_none());
    // Now it has been used, whatever anyone says.
    again.can_still_make([tried]);
    refused(&mut again, tried);
}

/// A song that was put aside goes on once its folder is opened again, and what's done then is saved there.
#[test]
fn a_song_from_before_goes_on_as_the_one_thats_opened() {
    let mut ours = Song::new(all_nodes());
    let mut steps = Steps::make(Pretend::default(), &ours).unwrap();
    rename(&mut ours, "One");
    steps.add(&ours).unwrap();
    let older = steps.close(&ours).unwrap();
    let (mut ours, mut steps, _) = open(older.clone()).unwrap();
    let tried = ours.new_id(Kind::Node);
    let undone = rename(&mut ours, "Two");
    // Such as a landing: it's in no change, and nobody may get it again.
    let number = ours.new_number();
    steps.add(&ours).unwrap();
    let disk = steps.close(&ours).unwrap();
    let (opened, mut steps, _) = open(disk).unwrap();

    // Nothing of these is the same, and then it stays as it was.
    let (old, ..) = open(older).unwrap();
    let mut another = old.clone();
    rename(&mut another, "Three");
    let mut newer = opened.clone();
    rename(&mut newer, "Two again");
    for other in [&old, &another, &newer, &opened.without_history()] {
        let mut stays = ours.clone();
        assert!(!stays.goes_on_as(other));
        is_same(&stays, &ours);
        assert_eq!(stays.new_number(), number + 1);
    }

    assert!(ours.goes_on_as(&opened));
    is_same(&ours, &opened);
    assert_eq!(
        ours.clone().new_id(Kind::Node),
        opened.clone().new_id(Kind::Node)
    );
    ours.can_still_make([tried]);
    let hand = make(tried, "in=main is=hand name=H on=yes");
    let made = ours.edit(vec![hand], by("person")).unwrap().unwrap();
    assert!(made > number);
    ours.undo(undone, by("person")).unwrap();
    steps.add(&ours).unwrap();
    let (again, ..) = open(steps.close(&ours).unwrap()).unwrap();
    is_same(&ours, &again);
}

/// Once it's closed, the numbers go on where they were.
#[test]
fn numbers_only_jump_after_a_crash() {
    let mut song = Song::new(all_nodes());
    let mut steps = Steps::make(Pretend::default(), &song).unwrap();
    let last = song.new_id(Kind::Note).number();
    song.edit(vec![set("song", "name", "One")], by("person"))
        .unwrap();
    steps.add(&song).unwrap();
    let crashed = steps.disk().clone();
    let (mut opened, ..) = open(steps.close(&song).unwrap()).unwrap();
    assert_eq!(opened.new_id(Kind::Note).number(), last + 1);
    assert_eq!(opened.new_number(), 2);
    let (mut opened, ..) = open(crashed).unwrap();
    assert!(opened.new_id(Kind::Note).number() > last + 50_000);
}

/// Two nodes and a macro on a track.
fn on_a_track() -> (Song, [Id; 4]) {
    let mut song = Song::new(nodes_with_a_macro());
    let mut draft = song.draft();
    let track = draft.add_track(AddTrack {
        name: "Bass".into(),
        ..AddTrack::default()
    });
    let track = track.unwrap();
    let nodes = ["wobbler", "wobbler", "hand"].map(|is| {
        let node = common::desk::node(Place::In(track), is, "Device");
        draft.add_node(node).unwrap().node
    });
    draft.step(Step::set(nodes[2], "set.value", 30.0)).unwrap();
    let steps = draft.done().0;
    song.edit(steps, by("person")).unwrap();
    (song, [track, nodes[0], nodes[1], nodes[2]])
}

fn saved(song: &Song) -> Pretend {
    let steps = Steps::make(Pretend::default(), &Song::new(nodes_with_a_macro()));
    steps.unwrap().close(song).unwrap()
}

fn does(song: &mut Song, act: impl FnOnce(&mut SongDraft) -> Result<(), Refusal>) {
    let mut draft = song.draft();
    act(&mut draft).unwrap();
    let steps = draft.done().0;
    song.edit(steps, by("person")).unwrap();
}

#[test]
fn a_song_without_a_rack_is_saved_as_before_there_were_any() {
    let (mut song, [track, one, _, knob]) = on_a_track();
    let records = |disk: &mut Pretend| lines(disk, "song.jsonl").split_off(1).concat();
    let text = String::from_utf8(records(&mut saved(&song))).unwrap();
    // As the last dawai without racks wrote them.
    let node = |id, is| {
        format!(
            r#"{{"id":"{id}","kind":"node","in":"{track}","is":"{is}","name":"Device","on":true"#
        )
    };
    for line in [
        format!(r#"{{"id":"{track}","kind":"track","name":"Bass","colour":1,"order":1.0}}"#),
        format!("{}}}", node(one, "wobbler")),
        format!(r#"{},"set":{{"value":30.0}}}}"#, node(knob, "hand")),
    ] {
        assert!(text.lines().any(|its| its == line), "{line}\n{text}");
    }
    assert!(!text.contains("\"rack\"") && !text.contains("pinned"));
    // One that had a rack is the same again.
    does(&mut song, |draft| {
        let rack = draft.group(&[one], "Growl")?;
        draft.step(Step::set(knob, "rack", rack))
    });
    let rack = song.records().of(Kind::Rack).next().unwrap().0;
    assert_ne!(records(&mut saved(&song)), text.as_bytes());
    does(&mut song, |draft| {
        draft.step(Step::clear(knob, "rack"))?;
        draft.ungroup(rack)
    });
    assert_eq!(records(&mut saved(&song)), text.as_bytes());
}

/// For a dawai from before there were racks, each new word is one that it doesn't know.
#[test]
fn a_song_with_a_rack_is_refused_by_an_older_dawai_until_the_rack_is_gone() {
    let (mut song, [_, one, two, knob]) = on_a_track();
    does(&mut song, |draft| {
        let rack = draft.group(&[one, two], "Growl")?;
        draft.step(Step::set(knob, "rack", rack))?;
        draft.step(Step::set(knob, "pinned", true))
    });
    let disk = saved(&song);
    let (opened, _, notes) = Steps::open(disk.clone(), nodes_with_a_macro()).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    is_same(&song, &opened);

    let unknown = [
        ("\"kind\":\"rack\"", "\"kind\":\"shelf\""),
        ("\"id\":\"k", "\"id\":\"q"),
        ("\"rack\":\"k", "\"shelf\":\"k"),
        ("\"pinned\":", "\"nailed\":"),
    ];
    let as_an_older_one = |disk: &Pretend, change: &[(&str, &str)]| {
        let mut disk = disk.clone();
        for name in ["song.jsonl", HISTORY] {
            let mut text = String::from_utf8(disk.file(name).clone()).unwrap();
            for (from, to) in change {
                text = text.replace(from, to);
            }
            *disk.file(name) = text.into_bytes();
        }
        Steps::open(disk, nodes_with_a_macro())
    };
    for one in unknown {
        let why = as_an_older_one(&disk, &[one]);
        let why = why.err().expect("it's refused");
        assert!(why.contains("a newer one"), "{one:?}: {why}");
    }
    let rack = song.records().of(Kind::Rack).next().unwrap().0;
    does(&mut song, |draft| draft.take_out_rack(rack));
    rename(&mut song, "Without racks");
    let (opened, _, notes) = as_an_older_one(&saved(&song), &unknown).unwrap();
    assert!(opened.records() == song.records());
    // All it lost is undoing what came before.
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].trouble, Trouble::OldestLost);
}

#[test]
fn only_a_rack_that_is_off_says_so_in_the_file() {
    let (mut song, [track, one, _, _]) = on_a_track();
    does(&mut song, |draft| draft.group(&[one], "Growl").map(drop));
    let rack = song.records().of(Kind::Rack).next().unwrap().0;
    let records = |song: &Song| lines(&mut saved(song), "song.jsonl").split_off(1);
    let on = records(&song);
    does(&mut song, |draft| draft.switch_rack(rack, false));
    let off = records(&song);
    let new: Vec<_> = off.iter().filter(|line| !on.contains(line)).collect();
    let says = format!(
        "{{\"id\":\"{rack}\",\"kind\":\"rack\",\"in\":\"{track}\",\"name\":\"Growl\",\"on\":false}}\n"
    );
    assert_eq!(new, [says.as_bytes()]);
    assert_eq!(on.len(), off.len());
    let (opened, _, notes) = Steps::open(saved(&song), nodes_with_a_macro()).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    is_same(&song, &opened);
    does(&mut song, |draft| draft.switch_rack(rack, true));
    assert_eq!(records(&song), on);
}

/// Edits can't make one. But if the rule was ever another, the song still has to open, and go on.
#[test]
fn a_song_where_a_rack_that_is_off_lets_sound_out_twice_still_opens() {
    let (mut song, [track, one, two, _]) = on_a_track();
    let mut tape = None;
    does(&mut song, |draft| {
        let added = draft.add_node(common::desk::node(Place::In(track), "tape", "Tape"))?;
        tape = Some(added.node);
        draft.group(&[one], "Growl").map(drop)
    });
    let tape = tape.unwrap();
    let wire = |draft: &mut SongDraft, from: Id, to: Id| {
        let id = draft.new_id(Kind::Cable);
        let fields = [
            ("from", Value::Id(from)),
            ("to", to.into()),
            ("into", "sound".into()),
        ];
        draft.step(Step::make(id, fields))
    };
    does(&mut song, |draft| wire(draft, tape, two));
    let rack = song.records().of(Kind::Rack).next().unwrap().0;
    let refused = |song: &mut Song| {
        let off = Step::set(rack, "on", false);
        song.edit(vec![off], by("person")).unwrap_err()
    };
    assert!(refused(&mut song).wrong.contains("twice"));

    let mut disk = saved(&song);
    let text = String::from_utf8(disk.file("song.jsonl").clone()).unwrap();
    let its = "\"name\":\"Growl\"";
    assert_eq!(text.matches(its).count(), 1);
    *disk.file("song.jsonl") = text
        .replace(its, &format!("{its},\"on\":false"))
        .into_bytes();
    let (mut opened, steps, _) = Steps::open(disk, nodes_with_a_macro()).unwrap();
    assert_eq!(opened.records().value(rack, "on"), Some(false.into()));
    // An edit of the sound there, saved and opened once more.
    does(&mut opened, |draft| {
        let other = draft.add_node(common::desk::node(Place::In(track), "wobbler", "Other"));
        other.map(drop)
    });
    let (mut again, ..) = Steps::open(steps.close(&opened).unwrap(), nodes_with_a_macro()).unwrap();
    is_same(&opened, &again);
    does(&mut again, |draft| draft.switch_rack(rack, true));
    assert!(refused(&mut again).wrong.contains("twice"));
}

/// The song's own line and the line of its history, as dawai wrote them before a song's end could be set.
#[test]
fn a_song_without_an_end_is_saved_as_before_it_could_be_set() {
    let (mut song, _) = on_a_track();
    rename(&mut song, "Night Bus");
    let text = |song: &Song| {
        let records = lines(&mut saved(song), "song.jsonl").split_off(1);
        String::from_utf8(records.concat()).unwrap()
    };
    let before = text(&song);
    let own = r#"{"id":"song","kind":"song","name":"Night Bus"}"#;
    assert_eq!(before.lines().next(), Some(own), "{before}");
    // One that had an end is the same again.
    let end = Step::set(Id::SONG, "end", Ticks::from_quarters(256.0));
    does(&mut song, |draft| draft.step(end));
    let own = r#"{"id":"song","kind":"song","name":"Night Bus","end":256}"#;
    assert_eq!(text(&song).lines().next(), Some(own));
    does(&mut song, |draft| draft.step(Step::clear(Id::SONG, "end")));
    assert_eq!(text(&song), before);
}

/// It's there again after a crash that comes before the song itself is written, and it can be undone then.
#[test]
fn an_end_that_is_set_is_there_again_and_an_older_dawai_refuses_it_until_it_is_gone() {
    let (mut song, _) = on_a_track();
    let new = Song::new(nodes_with_a_macro());
    let mut steps = Steps::make(Pretend::default(), &new).unwrap();
    let end = Ticks::from_quarters(256.0);
    does(&mut song, |draft| {
        draft.step(Step::set(Id::SONG, "end", end))
    });
    steps.add(&song).unwrap();
    let crashed = steps.disk().clone();
    let open = |disk: Pretend| Steps::open(disk, nodes_with_a_macro());
    let (mut opened, ..) = open(crashed).unwrap();
    is_same(&song, &opened);
    assert_eq!(opened.records().set_end(), Some(end));
    let last = opened.since(0).next_back().unwrap().number;
    opened.undo(last, by("person")).unwrap();
    assert_eq!(opened.records().set_end(), None);

    // For a dawai from before, it's a word that it doesn't know.
    let older = |disk: &Pretend| {
        let mut disk = disk.clone();
        for name in ["song.jsonl", HISTORY] {
            let text = String::from_utf8(disk.file(name).clone()).unwrap();
            let text = text.replace("\"end\"", "\"stops\"");
            *disk.file(name) = text.into_bytes();
        }
        open(disk)
    };
    let why = older(&saved(&song)).err().expect("it's refused");
    assert!(why.contains("a newer one"), "{why}");
    does(&mut song, |draft| draft.step(Step::clear(Id::SONG, "end")));
    rename(&mut song, "Without an end");
    let (opened, ..) = older(&saved(&song)).unwrap();
    assert!(opened.records() == song.records());
}

/// Until #1524 a swap could be undone under a cable made for the new node, also if that had the setting in another unit. Such songs
/// still open. Here the two units are only different once it's opened.
#[test]
fn a_song_where_a_swap_was_undone_under_a_cable_still_opens() {
    let nodes = |unit| {
        let number = |low, high| Hold::Number { low, high };
        let steps = Some(number(-120.0, 120.0));
        let depth = common::setting("depth", number(0.0, 100.0), 0.0, steps);
        let drive = NodeInfo {
            id: "drive",
            settings: vec![common::in_unit(unit, unit, depth)],
            ..NodeInfo::default()
        };
        std::sync::Arc::new(common::with_tracks(vec![drive]))
    };
    let mut song = Song::new(nodes(""));
    let (track, steps) = song.new_track("Bass", 1, 1.0);
    song.edit(steps, by("person")).unwrap();
    let ids = [Kind::Node, Kind::Node, Kind::Cable].map(|kind| song.new_id(kind));
    let [node, hand, cable] = ids;
    let made = [(node, "drive"), (hand, "hand")].map(|(id, is)| {
        let fields = [
            ("in", track.into()),
            ("is", is.into()),
            ("name", is.into()),
            ("on", true.into()),
        ];
        Step::make(id, fields)
    });
    song.edit(made.to_vec(), by("person")).unwrap();
    let swap = vec![Step::set(node, "is", "sway")];
    let swap = song.edit(swap, by("agent")).unwrap().unwrap();
    let ends = [
        ("from", hand.into()),
        ("to", node.into()),
        ("into", "depth".into()),
        ("amount", 36.0.into()),
    ];
    song.edit(vec![Step::make(cable, ends)], by("person"))
        .unwrap();
    let undo = song.undo(swap, by("person")).unwrap();

    let steps = Steps::make(Pretend::default(), &Song::new(nodes("")));
    let disk = steps.unwrap().close(&song).unwrap();
    let (mut opened, _, notes) = Steps::open(disk, nodes("dB")).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    is_same(&song, &opened);
    // The swap can come back, and from then on it's asked.
    opened.undo(undo, by("person")).unwrap();
    assert!(opened.undo(swap, by("person")).is_err());
}
