//! What's saved beside the song: its recordings.
use crate::common::by;
use crate::common::disk::{Left, Pretend};
use crate::open;
use song::saving::Ending;
use song::saving::testing::Steps;
use song::*;

fn new_song() -> (Song, Steps<Pretend>) {
    let song = Song::new(crate::common::all_nodes());
    let steps = Steps::make(Pretend::default(), &song).unwrap();
    (song, steps)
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
