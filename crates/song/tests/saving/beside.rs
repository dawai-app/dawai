//! What's saved beside the song: its people, and its recordings.
use crate::common::by;
use crate::common::disk::{Left, Pretend};
use crate::{lines, open, rename, spoil};
use song::saving::testing::Steps;
use song::saving::{Disk, Ending};
use song::*;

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
    people.agent(&one, "Juniper", 1).unwrap();
    people.rename_agent(&one, "Moss").unwrap();
    people.rename_agent(&one, "Bassist").unwrap();
    people.agent(&two, "Fern", 1).unwrap();
    rename(&mut song, "One");
    let step = Step::set(Id::SONG, "name", "Two");
    song.edit(vec![step], by("agent 1")).unwrap();
    people.has_seen(&two, song.next_number());
    let people = people.clone();
    (song.clone(), people, steps.close(&song).unwrap())
}

#[test]
fn everyone_is_there_again() {
    let (song, people, disk) = with_people();
    let (_, steps, notes) = open(disk).unwrap();
    assert_eq!(notes, Vec::<String>::new());
    assert_eq!(steps.people, people);
    let one = steps.people.agent_called("Juniper").unwrap();
    assert_eq!((&*one.name, one.not_seen), ("Bassist", 1));
    assert_eq!(one.before, ["Juniper", "Moss"]);
    let two = steps.people.agent_called("Fern").unwrap();
    assert_eq!(two.not_seen, song.next_number());
}

/// The song opens all the same. Whoever changed it is there by their id, and what isn't known counts as not seen.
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
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("names"), "{notes:?}");
        let kept = "people-unread-1.json";
        assert_eq!(steps.disk().has(kept), old.is_some());
        if let Some(old) = old {
            assert_eq!(*steps.disk().file(kept), old);
        }
        let [anna, one] = ["person", "agent 1"].map(Who::new);
        assert_eq!(steps.people.all().len(), 2);
        assert_eq!(steps.people.get(&anna).unwrap().name, "person");
        // It comes back, and isn't taken for someone new who has seen everything.
        let next = opened.next_number();
        steps.people.agent(&one, "Bassist", next).unwrap();
        let back = steps.people.get(&one).unwrap();
        assert_eq!((back.not_seen, back.before.len()), (1, 0));
        let people = steps.people.clone();
        let (_, steps, notes) = open(steps.close(&opened).unwrap()).unwrap();
        assert_eq!(notes, Vec::<String>::new());
        assert_eq!(steps.people, people);
    }
}

/// Whoever is only in a part of the history that can't be kept is still known, so nobody gets their id.
#[test]
fn whoever_was_in_a_lost_part_is_still_there() {
    let (_, _, mut disk) = with_people();
    spoil(&mut disk, 2);
    disk.remove(PEOPLE);
    let (song, steps, notes) = open(disk).unwrap();
    assert_eq!((song.since(0).count(), notes.len()), (0, 2), "{notes:?}");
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
        assert_eq!(notes, Vec::<String>::new());
        let name = steps.people.get(&anna).map(|anna| &*anna.name);
        assert!(name == Some("Anna") || (name.is_none() && n + 1 < written));
        assert!(name.is_some() || song.since(0).count() == 0);
    });
}

/// The edit that puts a recording in the song.
fn use_it(song: &mut Song, file: &str) -> Id {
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
    let bytes = 0..(5u32 << 19) + 3;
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
    let last = song.next_number();
    assert!(steps.put_back(&file, b"a take").unwrap());
    assert_eq!(*steps.disk().file(&path), b"a take");
    assert_eq!(song.next_number(), last);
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

/// The song after so many days, opened and closed.
fn days_later(disk: Pretend, days: u64) -> Pretend {
    let day = disk.day + days;
    let (song, steps, _) = open(Pretend { day, ..disk }).unwrap();
    steps.close(&song).unwrap()
}

/// dawai crashed before the edit that uses it. It may be the only copy, so there's a week to get it back.
#[test]
fn a_take_that_nothing_uses_stays_for_a_week() {
    let (_, mut steps) = new_song();
    let take = steps.add_sample(b"a take", Ending::Wav).unwrap();
    let disk = days_later(steps.disk().clone(), 1);
    assert_eq!(samples(&disk), [&*take]);
    let disk = days_later(disk, 6);
    assert_eq!(samples(&disk), [&*take]);
    let disk = days_later(disk, 1);
    assert_eq!(samples(&disk), Vec::<String>::new());
}

/// A song with a recording in it, one that only its history has, one for each way a change can name it, and one that
/// nobody uses.
fn with_samples() -> (Song, Steps<Pretend>, [String; 4]) {
    let (mut song, mut steps) = new_song();
    let mut add = |what: &[u8]| steps.add_sample(what, Ending::Wav).unwrap();
    let [now, replaced, gone, unused] =
        [&b"now"[..], b"replaced", b"gone", b"unused"].map(&mut add);
    let first = use_it(&mut song, &replaced);
    let step = Step::set(first, "file", now.clone());
    song.edit(vec![step], by("person")).unwrap();
    let second = use_it(&mut song, &gone);
    song.edit(vec![Step::Remove(second)], by("person")).unwrap();
    steps.add(&song).unwrap();
    (song, steps, [now, replaced, gone, unused])
}

#[test]
fn a_recording_only_goes_when_nothing_uses_it() {
    let (song, mut steps, [now, replaced, gone, unused]) = with_samples();
    // Neither of these is ours to remove. And a crash left half of one.
    let theirs = [format!("{}.wav", &unused[..63]), "notes.txt".into()];
    let half = "coming-in.new".to_string();
    let mut disk = steps.disk().clone();
    for name in theirs.iter().chain([&half]) {
        disk.write(&format!("samples/{name}"), b"?").unwrap();
    }
    // Whether the last changes are in the song's own file or only in the history.
    steps.write_song().unwrap();
    for mut disk in [disk.clone(), days_later(disk, 0)] {
        assert_eq!(samples(&disk).len(), 7);
        disk = days_later(disk, 400);
        let mut left = vec![now.clone(), replaced.clone(), gone.clone()];
        left.extend(theirs.clone());
        left.sort();
        assert_eq!(samples(&disk), left);
        let (mut opened, ..) = open(disk).unwrap();
        crate::is_same(&song, &opened);
        // What undoing brings back has its recording.
        let last = song.since(0).next_back().unwrap().number;
        opened.undo(last, by("person")).unwrap();
        assert_eq!(opened.records().of(Kind::Sample).count(), 2);
    }
}

/// Then it can't be known what's used, or another dawai may be bringing one in.
#[test]
fn nothing_goes_when_it_isnt_certain() {
    let (_, mut steps, _) = with_samples();
    steps.write_song().unwrap();
    let mut disk = steps.disk().clone();
    disk.day = 400;
    let nodes = crate::common::all_nodes;
    let there = Steps::open_unprotected(disk.clone(), nodes()).unwrap();
    assert_eq!(samples(&there).len(), 4);

    // Only its newest part can be read, or nothing at all, now and any later time.
    for lines in [&[1][..], &[3], &[1, 2, 3, 4]] {
        let mut disk = disk.clone();
        for line in lines {
            spoil(&mut disk, *line);
        }
        let disk = days_later(days_later(disk, 0), 400);
        assert_eq!(samples(&disk).len(), 4, "{lines:?}");
    }
    let mut lost = disk;
    lost.remove("history.jsonl");
    assert_eq!(samples(&days_later(lost, 0)).len(), 4);
}
