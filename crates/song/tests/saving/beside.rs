//! What's saved beside the song: its people, its recordings, and the lines for History that are no change.
use crate::common::by;
use crate::common::disk::{Left, Pretend};
use crate::{is_same, lines, open, rename, spoil};
use song::saving::testing::Steps;
use song::saving::{Beside, BesideLine, Did, Disk, Ending};
use song::*;
use time::Ticks;

const PEOPLE: &str = "people.json";

fn new_song() -> (Song, Steps<Pretend>) {
    let song = Song::new(crate::common::all_nodes());
    let steps = Steps::make(Pretend::default(), &song).unwrap();
    (song, steps)
}

/// A song that three have worked on, closed.
fn with_people() -> (Song, People, Pretend) {
    let (mut song, mut steps) = new_song();
    let [anna, one, two] = ["person", "agent 1", "agent 2"].map(Who::new);
    let people = &mut steps.people;
    people.person(&anna, "Anna \"A\" \\ é\n").unwrap();
    people.agent(&one, "Juniper").unwrap();
    people.rename_agent(&one, "Moss").unwrap();
    people.rename_agent(&one, "Bassist").unwrap();
    people.agent(&two, "Fern").unwrap();
    rename(&mut song, "One");
    let step = Step::set(Id::SONG, "name", "Two");
    song.edit(vec![step], by("agent 1")).unwrap();
    people.has_seen(&two, 3, 1);
    let people = people.clone();
    (song.clone(), people, steps.close(&song).unwrap())
}

#[test]
fn everyone_is_there_again() {
    let (_, people, disk) = with_people();
    let (_, steps, notes) = open(disk).unwrap();
    assert_eq!(notes, []);
    assert_eq!(steps.people, people);
    let one = steps.people.agent_called("Juniper").unwrap();
    assert_eq!((&*one.name, one.not_seen), ("Bassist", 0));
    assert_eq!(one.before, ["Juniper", "Moss"]);
    let two = steps.people.agent_called("Fern").unwrap();
    assert_eq!((two.not_seen, two.unknown_up_to), (3, 1));
}

/// The song opens all the same. Whoever changed it is there by their id, and what they had seen isn't known.
#[test]
fn lost_people_dont_stop_the_song() {
    let (song, _, disk) = with_people();
    let spoils: [fn(&mut Pretend); 4] = [
        |disk| disk.remove(PEOPLE),
        |disk| disk.file(PEOPLE).clear(),
        |disk| disk.file(PEOPLE).truncate(60),
        // Someone is in it twice.
        |disk| {
            let mut all = lines(disk, PEOPLE);
            all[2] = [&all[1][..], &all[1]].concat();
            *disk.file(PEOPLE) = all.concat();
        },
    ];
    for spoil in spoils {
        let mut disk = disk.clone();
        spoil(&mut disk);
        let old = disk.has(PEOPLE).then(|| disk.file(PEOPLE).clone());
        let (opened, mut steps, notes) = open(disk).unwrap();
        crate::is_same(&song, &opened);
        // A song from before there were people has no such file, and nothing is wrong with it.
        assert_eq!(notes.len(), usize::from(old.is_some()), "{notes:?}");
        assert!(notes.iter().all(|note| note.says.contains("who worked on")));
        assert_eq!(steps.people.unnamed().count(), 2);
        let kept = "people-unread-1.json";
        assert_eq!(steps.disk().has(kept), old.is_some());
        if let Some(old) = old {
            assert_eq!(*steps.disk().file(kept), old);
        }
        let [anna, one] = ["person", "agent 1"].map(Who::new);
        assert_eq!(steps.people.all().len(), 2);
        assert_eq!(steps.people.get(&anna).unwrap().name, "person");
        // It comes back, and isn't taken for someone who has seen everything.
        steps.people.agent(&one, "Bassist").unwrap();
        let back = steps.people.get(&one).unwrap();
        assert_eq!((back.not_seen, back.before.len()), (0, 0));
        let people = steps.people.clone();
        let (_, steps, notes) = open(steps.close(&opened).unwrap()).unwrap();
        assert_eq!(notes, []);
        assert_eq!(steps.people, people);
    }
}

/// Whether this is in any file on the disk, whatever the file is called.
fn is_anywhere(disk: &mut Pretend, text: &str) -> bool {
    disk.files("").iter().any(|name| {
        let all = String::from_utf8_lossy(disk.file(name)).into_owned();
        all.contains(text)
    })
}

/// They may not want it passed on. An agent's go on working, and so does the name of anyone else.
#[test]
fn a_persons_old_name_goes_when_the_song_is_opened() {
    let (song, _, mut disk) = with_people();
    let ben = r#""before":["Old Ben"],"is":"person"},"#;
    let ben = format!("{{\"id\":\"person\",\"name\":\"Ben\",{ben}");
    let mut all = lines(&mut disk, PEOPLE);
    all[1] = [ben.as_bytes(), b"\n"].concat(); // as an older dawai left it
    *disk.file(PEOPLE) = all.concat();
    assert!(is_anywhere(&mut disk, "Old Ben"));
    let (opened, mut steps, notes) = open(disk).unwrap();
    assert_eq!(notes, []);
    is_same(&song, &opened);
    assert!(!is_anywhere(steps.disk(), "Old Ben"));
    assert_eq!(steps.people.get(&Who::new("person")).unwrap().name, "Ben");
    let one = steps.people.agent_called("Juniper").unwrap();
    assert_eq!(one.before, ["Juniper", "Moss"]);
}

/// Also what's in a list that can't be read, one that was kept beside it before, and one that a crash left half written. Wherever
/// a crash comes, the song opens, and then it's gone.
#[test]
fn once_a_person_is_renamed_no_damaged_list_has_their_old_name() {
    const OLD: &str = "Old Ana";
    let (song, _, mut disk) = with_people();
    let damaged = format!("{{\"id\":\"person\",\"name\":\"{OLD}\",?");
    *disk.file(PEOPLE) = damaged.clone().into_bytes();
    for name in [
        "people.json.new",
        "people-unread-1.json",
        "people-unread-12.json",
        "people-unread-2.json.new",
        "people-unread-mine.json",
    ] {
        let text = match name {
            "people-unread-mine.json" => "someone put it there",
            _ => &damaged,
        };
        disk.write(name, text.as_bytes()).unwrap();
        disk.sync(name).unwrap();
    }
    disk.sync_names("").unwrap();

    // For anyone else all is as it was.
    let (_, mut steps, _) = open(disk.clone()).unwrap();
    assert!(steps.disk().has("people-unread-12.json"));
    assert!(is_anywhere(steps.disk(), OLD));

    let renamed = |disk| Steps::open_as(disk, crate::common::all_nodes(), true).unwrap();
    let (opened, mut steps, notes) = renamed(disk.recording());
    is_same(&song, &opened);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].says.contains("is removed"), "{notes:?}");
    assert!(!is_anywhere(steps.disk(), OLD));
    assert!(steps.disk().has("people-unread-mine.json"));
    let mut looked = 0;
    crashes(&mut steps, |_, disk| {
        let (opened, mut steps, _) = renamed(disk);
        is_same(&song, &opened);
        assert!(!is_anywhere(steps.disk(), OLD));
        looked += 1;
    });
    assert!(looked > 10, "{looked}");
}

/// Whoever is only in a part of the history that can't be kept is still known, so nobody gets their id.
#[test]
fn whoever_was_in_a_lost_part_is_still_there() {
    let (_, _, mut disk) = with_people();
    spoil(&mut disk, 2);
    disk.remove(PEOPLE);
    let (song, steps, notes) = open(disk).unwrap();
    assert_eq!((song.since(0).count(), notes.len()), (0, 1), "{notes:?}");
    assert!(steps.people.get(&Who::new("person")).is_some());
}

#[test]
fn newer_people_are_refused() {
    let (_, _, disk) = with_people();
    for (from, to) in [
        ("\"version\":1", "\"version\":2"),
        ("\"is\":\"person\"", "\"is\":\"choir\""),
        ("\"before\":", "\"plays\":\"bass\",\"before\":"),
    ] {
        let mut disk = disk.clone();
        let text = String::from_utf8(disk.file(PEOPLE).clone()).unwrap();
        assert!(text.contains(from), "{text}");
        *disk.file(PEOPLE) = text.replacen(from, to, 1).into_bytes();
        let why = open(disk).err().expect("it's refused");
        assert!(why.contains("newer"), "{why}");
    }
}

/// Every way a crash can leave the disk, from the first moment that's been kept.
fn crashes(steps: &mut Steps<Pretend>, mut look: impl FnMut(usize, Pretend)) {
    let moments = steps.disk().moments.take().unwrap();
    for (n, moment) in moments.iter().enumerate() {
        look(n, moment.killed());
        for way in 0..moment.ways() {
            for left in [Left::Part(0), Left::Part(moment.unsure()), Left::Empty] {
                look(n, moment.crash(way, left));
            }
        }
    }
}

/// How many moments have been kept.
fn moments(steps: &mut Steps<Pretend>) -> usize {
    steps.disk().moments.as_ref().unwrap().len()
}

#[test]
fn someone_new_is_there_before_their_first_change() {
    let (mut song, mut steps) = new_song();
    steps.disk().moments = Some(vec![]);
    let anna = Who::new("person");
    steps.people.person(&anna, "Anna").unwrap();
    steps.write_people().unwrap();
    let written = moments(&mut steps);
    rename(&mut song, "One");
    steps.add(&song).unwrap();
    crashes(&mut steps, |n, disk| {
        let (song, steps, notes) = open(disk).unwrap();
        assert_eq!(notes, []);
        let name = steps.people.get(&anna).map(|anna| &*anna.name);
        assert!(name == Some("Anna") || (name.is_none() && n + 1 < written));
        assert!(name.is_some() || song.since(0).count() == 0);
    });
}

/// The edit that puts a recording in the song.
pub fn use_it(song: &mut Song, file: &str) -> Id {
    let id = song.new_id(Kind::Sample);
    let fields = [
        ("name", Value::from("Take")),
        ("file", file.into()),
        ("rate", 48_000i64.into()),
        ("frames", 100i64.into()),
        ("channels", 2i64.into()),
    ];
    let made = vec![Step::make(id, fields)];
    song.edit(made, by("person")).unwrap();
    id
}

fn samples(disk: &Pretend) -> Vec<String> {
    disk.files("samples")
}

/// Longer than one piece, and not the same all over.
fn long_take() -> Vec<u8> {
    let bytes = 0..(1u32 << 20) + 3;
    bytes
        .map(|n| (n.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect()
}

#[test]
fn the_same_recording_is_there_once() {
    let (_, mut steps) = new_song();
    let take = long_take();
    let wav = steps.add_sample(&take, Ending::Wav).unwrap();
    assert!(wav.len() == 68 && wav.ends_with(".wav"), "{wav}");
    let path = format!("samples/{wav}");
    assert!(*steps.disk().file(&path) == take);
    // Whatever it's said to be the second time. And it mends one that something has changed.
    steps.disk().file(&path)[7] ^= 1;
    assert_eq!(steps.add_sample(&take, Ending::Flac).unwrap(), wav);
    assert!(*steps.disk().file(&path) == take);
    let other = steps.add_sample(&take[1..], Ending::Wav).unwrap();
    assert_ne!(other, wav);
    let nothing = steps.add_sample(b"", Ending::Mp3).unwrap();
    assert_eq!(samples(steps.disk()).len(), 3);
    assert!(steps.disk().file(&format!("samples/{nothing}")).is_empty());
}

#[test]
fn a_missing_recording_goes_back_by_itself() {
    let (mut song, mut steps) = new_song();
    let file = steps.add_sample(b"a take", Ending::Aiff).unwrap();
    use_it(&mut song, &file);
    steps.add(&song).unwrap();
    let path = format!("samples/{file}");
    steps.disk().remove(&path);
    assert!(!steps.put_back(&file, b"another take").unwrap());
    assert_eq!(samples(steps.disk()), Vec::<String>::new());
    assert!(steps.put_back(&file, b"a take").unwrap());
    assert_eq!(*steps.disk().file(&path), b"a take");
}

/// Once it's said to be there it stays, and before that there's never half of one under its name.
#[test]
fn a_crash_leaves_a_whole_recording_or_none() {
    let (mut song, mut steps) = new_song();
    let take = long_take();
    steps.disk().moments = Some(vec![]);
    let file = steps.add_sample(&take, Ending::Wav).unwrap();
    let added = moments(&mut steps);
    let sample = use_it(&mut song, &file);
    steps.add(&song).unwrap();
    crashes(&mut steps, |n, disk| {
        let (song, mut steps, _) = open(disk).unwrap();
        let there = samples(steps.disk()).contains(&file);
        assert!(there || n + 1 < added);
        assert!(there || song.records().get(sample).is_none());
        if there {
            assert!(*steps.disk().file(&format!("samples/{file}")) == take);
        }
        // It can be put in again after any of these.
        assert_eq!(steps.add_sample(&take, Ending::Wav).unwrap(), file);
    });
}

/// The last thing done is to have its name on disk. If that fails nobody is told the name, so it goes again.
#[test]
fn a_recording_whose_name_isnt_sure_leaves_nothing() {
    let (_, mut steps) = new_song();
    let before = steps.disk().steps();
    steps.add_sample(b"a take", Ending::Wav).unwrap();
    let last = steps.disk().steps() - before - 1;
    let (_, mut steps) = new_song();
    let last = steps.disk().steps() + last;
    steps.disk().fails = last..last + 1;
    steps.add_sample(b"a take", Ending::Wav).unwrap_err();
    assert_eq!(samples(steps.disk()), [""; 0]);
    // One that was there before stays.
    steps.add_sample(b"a take", Ending::Wav).unwrap();
    let before = steps.disk().steps();
    steps.add_sample(b"a take", Ending::Wav).unwrap();
    let after = steps.disk().steps();
    let last = after + (after - before) - 1;
    steps.disk().fails = last..last + 1;
    steps.add_sample(b"a take", Ending::Wav).unwrap_err();
    assert_eq!(samples(steps.disk()).len(), 1);
}

#[test]
fn a_recording_that_doesnt_fit_leaves_nothing() {
    let (_, mut steps) = new_song();
    let (used, take) = (steps.disk().used(), long_take());
    for room in [0, 100, take.len() - 1] {
        steps.disk().room = Some(used + room);
        steps.add_sample(&take, Ending::Wav).unwrap_err();
        assert_eq!(steps.disk().used(), used);
    }
    steps.disk().room = Some(used + take.len());
    steps.add_sample(&take, Ending::Wav).unwrap();
}

/// Only the words of a larger action are kept, so an undo has them again after the song was closed.
#[test]
fn an_undo_says_which_larger_action_it_undid_after_opening_again() {
    let (mut song, mut steps) = new_song();
    let mut draft = song.draft();
    let track = AddTrack {
        name: "Bass".into(),
        ..AddTrack::default()
    };
    let track = draft.add_track(track).unwrap();
    let clip = NewClip {
        name: "Line".into(),
        repeats: Ticks::from_quarters(4.0),
        from: Ticks(0),
        notes: vec![],
        curves: vec![],
        signature: None,
        to: ClipAt::Song {
            track,
            at: Ticks(0),
            long: Some(Ticks::from_quarters(16.0)),
        },
    };
    let clip = draft.put_clip(clip).unwrap().clip;
    let made = draft.done().0;
    song.edit(made, by("person")).unwrap();
    let mut draft = song.draft();
    draft.split_clip(clip, Ticks::from_quarters(8.0)).unwrap();
    let (split, outcome) = draft.done();
    let deed = outcome.deed.as_ref();
    let number = song.edit_as(deed, vec![], &[], None, split, by("person"));
    let number = number.unwrap().unwrap();
    steps.add(&song).unwrap();
    let (mut song, ..) = open(steps.close(&song).unwrap()).unwrap();
    let undo = song.undo(number, by("person")).unwrap();
    let title = &song.change(undo).unwrap().title;
    assert_eq!(title, r#"undid: split "Line" on Bass at bar 3"#);
}

/// A new agent comes and then gets another name, and a crash stops at every byte of that.
#[test]
fn a_new_agent_and_a_new_name_at_every_byte() {
    let (song, before, disk) = with_people();
    let (_, mut steps, _) = open(disk).unwrap();
    // What there is to find, and from which on it's certain.
    let mut states = vec![before];
    steps.disk().moments = Some(vec![]);
    steps.disk().says.saved = 0;
    let new = Who::new("agent 3");
    steps.people.agent(&new, "Moss").unwrap_err(); // it's an old name of someone's
    steps.people.agent(&new, "Lichen, \"L\" \\ é\n").unwrap();
    states.push(steps.people.clone());
    steps.write_people().unwrap();
    steps.disk().says.saved = 1;
    steps.people.rename_agent(&new, "Clover").unwrap();
    states.push(steps.people.clone());
    steps.write_people().unwrap();
    steps.disk().says.saved = 2;
    // So that there's a moment after it too.
    steps.people.has_seen(&new, 3, 1);
    states.push(steps.people.clone());
    steps.write_people().unwrap();

    let mut found = [0; 4];
    for moment in steps.disk().moments.take().unwrap() {
        let all = (0..=moment.unsure()).map(Left::Part);
        for left in all.chain([Left::Empty, Left::SecondHalf]) {
            for way in 0..moment.ways() {
                let (again, mut steps, notes) = open(moment.crash(way, left)).unwrap();
                assert_eq!(notes, []);
                crate::is_same(&song, &again);
                let state = states.iter().position(|people| *people == steps.people);
                let state = state.expect("people as they were at one time");
                assert!(
                    state as u64 >= moment.says.saved,
                    "{state}: {:?}",
                    moment.says
                );
                found[state] += 1;
                // It goes on from there.
                let next = Who::new("agent 4");
                steps.people.agent(&next, "Fig").unwrap();
                steps.write_people().unwrap();
                let people = steps.people.clone();
                let (_, steps, notes) = open(steps.disk().clone()).unwrap();
                assert!(notes.is_empty() && steps.people == people);
            }
        }
    }
    assert!(found.iter().all(|times| *times > 0), "{found:?}");
}

/// Which bars an edit moved is kept with it, for whoever goes by bar numbers. Undoing it has them the other way round, last first.
#[test]
fn the_bars_that_a_change_moved_are_saved_with_it() {
    let bar = |n: i64| Ticks((n - 1) * 3_840);
    let moved = |at, by: i64| MovedBars {
        at: bar(at),
        by: Ticks(by * 3_840),
        bar: at,
        bars: by,
    };
    let (mut song, mut steps) = new_song();
    let mut draft = song.draft();
    let part = vec![("name", "Part".into())];
    draft.put_mark(Kind::Section, bar(30), part).unwrap();
    let made = draft.done().0;
    song.edit(made, by("person")).unwrap();
    // Puts bars in at each place, or takes them out.
    let edit = |song: &mut Song, group: &str, again: bool, all: &[(i64, i64)]| {
        let who = by("person");
        let mut draft = match again {
            true => song.draft_again(&who.who, group).unwrap(),
            false => song.draft(),
        };
        for (at, count) in all {
            let end = bar(at + count.abs());
            match count {
                ..0 => draft.remove_bars(bar(*at), end, &[]).unwrap(),
                _ => {
                    let long = Ticks(end.0 - bar(*at).0);
                    draft.insert_bars(bar(*at), long, &[]).unwrap();
                }
            }
        }
        let (steps, outcome) = draft.done();
        let moved = outcome.moved_bars;
        let done = match again {
            true => song.edit_again(group, steps, moved, who),
            false => song.edit_as(outcome.deed.as_ref(), moved, &[], Some(group), steps, who),
        };
        done.unwrap()
    };
    let mut should = vec![vec![]];
    let undo = |song: &mut Song| {
        let last = song.since(0).next_back().unwrap().number;
        song.undo(last, by("person")).unwrap();
    };
    // Two places in one edit, more in the same group, all of it undone, and back again.
    edit(&mut song, "one", false, &[(17, 4), (5, -2)]);
    should.push(vec![moved(17, 4), moved(5, -2)]);
    edit(&mut song, "one", false, &[(3, 1)]);
    should.push(vec![moved(3, 1)]);
    undo(&mut song);
    should.push(vec![moved(3, -1), moved(5, 2), moved(17, -4)]);
    undo(&mut song);
    should.push(vec![moved(17, 4), moved(5, -2), moved(3, 1)]);
    // A group that's started again: with eight in place of four, with four again, and with none.
    edit(&mut song, "two", false, &[(17, 4)]);
    should.push(vec![moved(17, 4)]);
    for (all, says) in [
        (vec![(17, 8)], vec![moved(17, -4), moved(17, 8)]),
        (vec![(17, 4)], vec![moved(17, -8), moved(17, 4)]),
        (vec![], vec![moved(17, -4)]),
    ] {
        let before = song.records().clone();
        edit(&mut song, "two", true, &all).expect("it's another");
        should.push(says);
        // With the same again there's nothing to change, so nobody is told anything.
        assert_eq!(edit(&mut song, "two", true, &all), None);
        let mut back = song.clone();
        let number = back.since(0).next_back().unwrap().number;
        back.cancel(number, by("person")).unwrap();
        assert!(before == *back.records());
        let said = back.since(0).next_back().unwrap().moved_bars.clone();
        let mut other_way: Vec<_> = should
            .last()
            .unwrap()
            .iter()
            .map(|one| one.back())
            .collect();
        other_way.reverse();
        assert_eq!(said, other_way);
    }
    // Only the name of something else is changed: what the group put in goes out and comes back, and that's no news.
    edit(&mut song, "three", false, &[(17, 4)]);
    should.push(vec![moved(17, 4)]);
    let who = by("person");
    let mut draft = song.draft_again(&who.who, "three").unwrap();
    draft.insert_bars(bar(17), bar(5), &[]).unwrap();
    draft.step(Step::set(Id::SONG, "name", "Rain")).unwrap();
    let (again, outcome) = draft.done();
    let number = song.edit_again("three", again, outcome.moved_bars, who);
    assert!(number.unwrap().is_some());
    should.push(vec![]);

    let says = |song: &Song| -> Vec<Vec<MovedBars>> {
        song.since(0)
            .map(|change| change.moved_bars.clone())
            .collect()
    };
    assert_eq!(says(&song), should);
    steps.add(&song).unwrap();
    let mut disk = steps.close(&song).unwrap();
    let history = disk.read("history.jsonl").unwrap().unwrap();
    let history = String::from_utf8(history).unwrap();
    // In no other line, so an older dawai reads all of those as ever.
    let have = history.lines().filter(|line| line.contains("moved_bars"));
    let some = should.iter().filter(|moved| !moved.is_empty()).count();
    assert_eq!(have.count(), some);
    let (opened, ..) = open(disk).unwrap();
    is_same(&song, &opened);
    assert_eq!(says(&opened), should);
}

const BESIDE: &str = "beside.jsonl";
const UNREAD: &str = "beside-unread-1.jsonl";

/// This agent saved a rack after this change.
fn saved_rack(after: u64, who: &str, rack: &str) -> BesideLine {
    BesideLine {
        after,
        date: 1_798_453_200_000,
        who: Who::new(who),
        name: Some("Moss".into()),
        did: Did::SavedRack(rack.into()),
    }
}

fn racks(beside: &Beside) -> Vec<&str> {
    let lines = beside.lines().map(|(_, line)| match &line.did {
        Did::SavedRack(rack) => &**rack,
        other => panic!("it's {other:?}"),
    });
    lines.collect()
}

/// A song with two changes and a line after the first, closed.
fn with_a_line() -> (Song, Pretend) {
    let (mut song, mut steps) = new_song();
    let one = rename(&mut song, "One");
    steps.beside.add(saved_rack(one, "a7", "Growl 2"));
    rename(&mut song, "Two");
    (song.clone(), steps.close(&song).unwrap())
}

#[test]
fn a_line_that_is_no_change_is_there_again() {
    let (song, mut disk) = with_a_line();
    let file = "{\"dawai\":\"beside\",\"version\":1}\n{\"after\":1,\"date\":1798453200000,\"who\":\"a7\",\"name\":\"Moss\",\"saved_rack\":\"Growl 2\"}\n";
    assert_eq!(String::from_utf8_lossy(disk.file(BESIDE)), file);
    assert_eq!(lines(&mut disk, "history.jsonl").len(), 3);
    let (opened, mut steps, notes) = open(disk).unwrap();
    is_same(&song, &opened);
    assert_eq!(notes, []);
    let there: Vec<_> = steps.beside.lines().collect();
    assert_eq!(there, [(1, &saved_rack(1, "a7", "Growl 2"))]);

    // A person's name is never in it: they can change it, and then the old one mustn't stay.
    steps.beside.add(saved_rack(2, "p1", "A \"B\" \\ é\n"));
    steps.write_beside().unwrap();
    let (_, steps, _) = open(steps.close(&opened).unwrap()).unwrap();
    let names = steps.beside.lines().map(|(_, line)| line.name.is_some());
    assert_eq!(names.collect::<Vec<_>>(), [true, false]);
    assert_eq!(racks(&steps.beside), ["Growl 2", "A \"B\" \\ é\n"]);
}

#[test]
fn a_song_without_such_lines_has_no_file_for_them() {
    let (mut song, steps) = new_song();
    rename(&mut song, "One");
    let disk = steps.close(&song).unwrap();
    assert!(!disk.has(BESIDE));
    let (song, steps, notes) = open(disk).unwrap();
    assert_eq!(notes, []);
    assert!(!steps.close(&song).unwrap().has(BESIDE));
}

/// They stay in their places, as they were written, and count towards how many are kept.
#[test]
fn a_kind_of_line_that_isnt_known_is_kept_and_not_shown() {
    let (_, mut disk) = with_a_line();
    let newer = [
        r#"{"after":1, "date":5,"who":"a7","did":{"some":["thing"]}}"#,
        r#"{"after":1,"date":5,"who":"a7","saved_rack":"Dust","in":"t4"}"#,
        r#"{"saved_rack":7}"#,
    ];
    for line in newer {
        disk.file(BESIDE).extend([line.as_bytes(), b"\n"].concat());
    }
    let before = disk.file(BESIDE).clone();
    let (song, mut steps, notes) = open(disk).unwrap();
    assert_eq!(notes, []);
    assert_eq!(racks(&steps.beside), ["Growl 2"]);
    steps.beside.add(saved_rack(2, "a7", "Last"));
    let mut disk = steps.close(&song).unwrap();
    assert!(disk.file(BESIDE).starts_with(&before));
    let (song, mut steps, _) = open(disk).unwrap();
    assert_eq!(racks(&steps.beside), ["Growl 2", "Last"]);
    for n in 0..197 {
        steps.beside.add(saved_rack(2, "a7", &n.to_string()));
    }
    let mut disk = steps.close(&song).unwrap();
    let all = lines(&mut disk, BESIDE);
    assert_eq!(all.len(), 201);
    // The two oldest went.
    assert!(all[1].starts_with(newer[1].as_bytes()), "{:?}", all[1]);
    let (_, steps, _) = open(disk).unwrap();
    assert_eq!(racks(&steps.beside).len(), 198);
}

/// Damaged, cut off anywhere, or something else altogether.
#[test]
fn whatever_is_in_the_file_the_song_opens() {
    let (song, mut disk) = with_a_line();
    let whole = disk.file(BESIDE).clone();
    let first = whole.iter().position(|byte| *byte == b'\n').unwrap() + 1;
    let mut spoiled: Vec<Vec<u8>> = (0..whole.len())
        .filter(|end| *end != first) // that's a file without lines
        .map(|end| whole[..end].to_vec())
        .collect();
    let with = |line: &[u8]| [&whole, line, b"\n"].concat();
    spoiled.extend([
        with(b"\xff\xfe"),
        with(b"[1]"),
        with("[".repeat(100_000).as_bytes()),
        b"\n\n".to_vec(),
        b"{\"dawai\":\"people\",\"version\":1,\"people\":[]}\n".to_vec(),
        vec![0; 4_096],
    ]);
    for spoiled in spoiled {
        let mut disk = disk.clone();
        *disk.file(BESIDE) = spoiled.clone();
        let history = disk.file("history.jsonl").clone();
        let (opened, mut steps, notes) = open(disk).unwrap();
        is_same(&song, &opened);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].says.contains(BESIDE), "{notes:?}");
        assert_eq!(racks(&steps.beside), [""; 0]);
        // It's put aside, and the next line goes in a new one.
        assert_eq!(*steps.disk().file(UNREAD), spoiled);
        assert_eq!(*steps.disk().file("history.jsonl"), history);
        steps.beside.add(saved_rack(2, "a7", "Dust"));
        let (_, steps, notes) = open(steps.close(&opened).unwrap()).unwrap();
        assert_eq!(notes, []);
        assert_eq!(racks(&steps.beside), ["Dust"]);
    }
}

#[test]
fn a_file_from_a_newer_dawai_is_left_alone() {
    let (_, mut disk) = with_a_line();
    for newer in [
        "{\"dawai\":\"beside\",\"version\":2}\nwhatever it is, also without an end",
        "{\"dawai\":\"beside\",\"version\":1,\"more\":true}\n{\"after\":1}\n",
    ] {
        *disk.file(BESIDE) = newer.as_bytes().to_vec();
        let (mut song, mut steps, notes) = open(disk.clone()).unwrap();
        assert_eq!(notes, []);
        assert_eq!(racks(&steps.beside), [""; 0]);
        rename(&mut song, "Three");
        // It's shown for as long as the song is open.
        steps.beside.add(saved_rack(3, "a7", "Dust"));
        assert_eq!(racks(&steps.beside), ["Dust"]);
        let mut disk = steps.close(&song).unwrap();
        assert_eq!(*disk.file(BESIDE), newer.as_bytes());
        assert!(!disk.has(UNREAD));
    }
}

/// After a crash it's the old file or the new one, and nothing is wrong with the song.
#[test]
fn a_crash_leaves_the_lines_from_before_or_after() {
    let (song, disk) = with_a_line();
    let (_, mut steps, _) = open(disk).unwrap();
    steps.disk().moments = Some(vec![]);
    steps.beside.add(saved_rack(2, "a7", "Dust"));
    steps.write_beside().unwrap();
    let moments = steps.disk().moments.take().unwrap();
    assert!(moments.len() >= 4, "{}", moments.len());
    let mut seen = [0; 2];
    for moment in moments {
        for way in 0..moment.ways() {
            for left in [Left::Part(0), Left::Part(50), Left::Empty, Left::SecondHalf] {
                let (opened, steps, notes) = open(moment.crash(way, left)).unwrap();
                is_same(&song, &opened);
                assert_eq!(notes, []);
                let racks = racks(&steps.beside);
                assert_eq!(racks[0], "Growl 2");
                seen[racks.len() - 1] += 1;
            }
        }
    }
    assert!(seen.iter().all(|times| *times > 0), "{seen:?}");
}
