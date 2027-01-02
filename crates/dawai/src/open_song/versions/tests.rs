//! What's heard as a version is opened while the song plays.
use super::common::{Desk, by};
use super::{plays, *};
use song::Part;
use song::saving::{MadeVersion, ReadVersion};

const SECOND: usize = 48_000;

/// A chord that's held all the time and rings on in an echo, and beside it another track with one long note, which goes to the
/// final mix or nowhere. That note too.
fn two_tracks(is_heard: bool) -> (Song, Id) {
    let mut desk = Desk::default();
    let mut all = vec![];
    for name in ["Chord", "Other"] {
        let track = desk.track(name);
        let voices = desk.node(track, "notes", &[]);
        let saw = desk.node(voices, "saw", &[("level", (-20.0).into())]);
        desk.cable(saw, voices);
        let mute = desk.song.records().own_node(track, Part::Mute).unwrap();
        if name == "Chord" {
            let echo = desk.node(track, "echo", &[]);
            desk.cable(voices, echo);
            desk.cable(echo, mute);
        } else {
            desk.cable(voices, mute);
        }
        let clip = desk.clip(track, 0.0, 64.0, 64.0, 0.0);
        all.push((track, clip));
    }
    let chord = [48, 55, 64].map(|pitch| (0.0, 60.0, pitch, 90));
    desk.notes(all[0].1, &chord);
    let note = desk.notes(all[1].1, &[(0.0, 60.0, 36, 120)])[0];
    if !is_heard {
        goes_nowhere(&mut desk, all[1].0);
    }
    (desk.song, note)
}

/// Nothing of this track gets to the final mix any more.
fn goes_nowhere(desk: &mut Desk, track: Id) {
    let out = desk.song.records().naming_of(track, Kind::Cable);
    let main = out.filter(|cable| {
        let to = desk.song.records().get(*cable).unwrap().get("to");
        to == Some(&Id::MAIN.into())
    });
    let gone = main.map(Step::Remove).collect();
    desk.edit(gone);
}

fn loud(sound: &[[f32; 2]]) -> f32 {
    let all: f32 = sound.iter().map(|[left, _]| left * left).sum();
    (all / sound.len() as f32).sqrt()
}

/// The chord is the same in both versions, so it goes on sample for sample, and so does its echo. Only the other track begins
/// afresh, and its long note is heard at once.
#[test]
fn what_is_the_same_in_a_version_plays_on_untouched() {
    for is_heard in [false, true] {
        let (song, note) = two_tracks(is_heard);
        let version = ReadVersion {
            number: 1,
            name: None,
            song: song.records().clone(),
        };
        let mut all = [(); 3].map(|()| OpenSong::new(song.clone(), Moves::Steps));
        let [opens, stays, always] = &mut all;
        for open in [&mut *opens, &mut *stays] {
            let gone = vec![Step::Remove(note)];
            open.edit(gone, Ask::person(by())).unwrap();
        }
        for open in [&mut *opens, &mut *stays, &mut *always] {
            open.play().unwrap();
            plays(open, SECOND + 77);
        }
        let made = MadeVersion {
            version: 2,
            same: false,
        };
        let upto = opens.newest();
        let ask = Ask::person(by());
        let opened = opens.opens_version(&version, made, upto, ask, None);
        opened.unwrap().unwrap();
        let [opened, stayed, always] = all.each_mut().map(|open| plays(open, SECOND));
        assert!(loud(&stayed) > 0.001, "the chord is heard");
        assert_eq!(opened == stayed, !is_heard);
        if is_heard {
            // From the first tenth of a second on it's as loud as where it was never gone.
            for (opened, always) in opened.chunks(4_800).zip(always.chunks(4_800)) {
                let louder = loud(opened) / loud(always);
                assert!((0.7..1.4).contains(&louder), "{louder}");
            }
        }
    }
}

/// A Follow outside the box opens the filter in it, in the version only. That makes it another patch. In an edit the chord would
/// go on in the old one, with the filter shut, until its next note. When a version is opened, the version is heard at once.
#[test]
fn a_held_note_gets_the_patch_it_has_in_the_version() {
    let mut desk = Desk::default();
    let mut all = vec![];
    for name in ["Chord", "Other"] {
        let track = desk.track(name);
        let voices = desk.node(track, "notes", &[]);
        let saw = desk.node(voices, "saw", &[("level", (-20.0).into())]);
        let filter = desk.node(voices, "filter", &[("cutoff", 50.0.into())]);
        desk.join(saw, "after", filter, "sound", None);
        desk.cable(filter, voices);
        let mute = desk.song.records().own_node(track, Part::Mute).unwrap();
        desk.cable(voices, mute);
        let clip = desk.clip(track, 0.0, 64.0, 64.0, 0.0);
        desk.notes(clip, &[(0.0, 60.0, 48, 90)]);
        all.push((track, filter));
    }
    let [(chord, filter), (other, _)] = all[..] else {
        panic!("it's two");
    };
    goes_nowhere(&mut desk, other);
    let follow = desk.node(chord, "follow", &[("gain", 48.0.into())]);
    desk.join(other, "after", follow, "trigger", None);
    let cable = desk.moves(follow, filter, "cutoff", 72.0);
    let version = ReadVersion {
        number: 1,
        name: None,
        song: desk.song.records().clone(),
    };
    let mut all = [(); 3].map(|()| OpenSong::new(desk.song.clone(), Moves::Steps));
    for open in &mut all[..2] {
        let gone = vec![Step::Remove(cable)];
        open.edit(gone, Ask::person(by())).unwrap();
    }
    for open in &mut all {
        open.play().unwrap();
        plays(open, SECOND + 77);
    }
    let made = MadeVersion {
        version: 2,
        same: false,
    };
    let upto = all[0].newest();
    let ask = Ask::person(by());
    let opened = all[0].opens_version(&version, made, upto, ask, None);
    opened.unwrap().unwrap();
    let [opened, stayed, always] = all.each_mut().map(|open| plays(open, SECOND));
    assert!(loud(&stayed) < 0.5 * loud(&always), "the filter is shut");
    for (opened, always) in opened.chunks(4_800).zip(always.chunks(4_800)) {
        let louder = loud(opened) / loud(always);
        assert!((0.7..1.4).contains(&louder), "{louder}");
    }
}
