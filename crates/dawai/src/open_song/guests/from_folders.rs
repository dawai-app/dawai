//! A person hears a sound that lies in one of their folders. The files are real ones in a made-up folder, and a disk that hangs is
//! the library's pretend one. What's read of them is tested in `browser/hears`.
use super::*;
use crate::Moves;
use crate::browser::tests::{finds, on, reads};
use crate::library::Library;
use crate::library::tests::{Place, tree, until};
use crate::picked::Picked;
use link::Dawai;
use sound_files::float_wav;
use stage::{Ask, When};
use std::time::Duration;

const RATE: u32 = 8_000;
const SECOND: usize = 48_000;

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

fn empty() -> OpenSong {
    OpenSong::new(Song::new(translator::nodes()), Moves::Steps)
}

fn press(open: &mut OpenSong, note: u64, sound: u64) {
    let sound = TryInFolder {
        sound,
        pitch: None,
        velocity: 100,
    };
    Dawai::try_in_folder(open, (1, note), sound).unwrap();
}

/// What came of the next one, once that's known.
fn answer(open: &mut OpenSong) -> TriedInFolder {
    for _ in 0..30_000 {
        let mut all = Dawai::tried_in_folder(open);
        if let Some(one) = all.pop() {
            assert!(all.is_empty(), "each is answered by itself");
            return one;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("it's never answered");
}

fn plays(open: &mut OpenSong, samples: usize) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    let took = open.go_on(samples, |piece| sound.extend_from_slice(piece));
    took.unwrap();
    sound
}

fn loudest(sound: &[[f32; 2]]) -> f32 {
    let all = sound.as_flattened().iter();
    all.fold(0.0, |most, x| x.abs().max(most))
}

fn tone(seconds: u32) -> Vec<[f32; 2]> {
    let all = 0..seconds * RATE;
    all.map(|i| [0.5 * (i as f32 * 0.3).sin(); 2]).collect()
}

/// A folder with these files, each a tone of so many seconds, and what has read it. Gives their numbers too.
fn files(all: &[(&str, u32)]) -> (Place, Arc<Browser>, Vec<u64>) {
    let place = Place::new();
    for (name, seconds) in all {
        let file = float_wav(&tone(*seconds), RATE).unwrap();
        std::fs::write(place.sounds().join(name), file).unwrap();
    }
    let picked = Picked::holds(&[&place.sounds()]);
    let browser = Browser::new(picked, Library::start().unwrap());
    reads(&browser, 1);
    let numbers = all.iter().map(|(name, _)| {
        let found = finds(&browser, name);
        found.sounds[0].number
    });
    let numbers = numbers.collect();
    (place, browser, numbers)
}

#[test]
fn it_sounds_as_a_recording_of_the_song_that_is_tried() {
    let (place, browser, numbers) = files(&[("tone.wav", 3)]);
    let before = tree(&place.sounds()).0;
    for playing in [false, true] {
        let [mut open, mut has] = [empty(), empty()];
        open.has_folders(browser.clone());
        // The same one, that's in the song already.
        let (sample, steps) = has.make_steps(|song| {
            let mut draft = song.draft();
            let sample = draft.add_sample(AddSample {
                name: "Tone".into(),
                of: Recording {
                    file: "tone.wav".into(),
                    source: None,
                    rate: RATE.into(),
                    frames: i64::from(3 * RATE),
                    channels: 2,
                },
                root: None,
                beats: None,
                loops: None,
            });
            (sample.unwrap(), draft.done().0)
        });
        has.edit(steps, Ask::person(by())).unwrap();
        has.loaded(vec![("tone.wav", RATE, tone(3))]);
        if playing {
            for each in [&mut open, &mut has] {
                each.play_aloud().unwrap();
                plays(each, 1_000);
            }
        }
        let log = open.stage.log_since(0).count();
        press(&mut open, 1, numbers[0]);
        assert_eq!(answer(&mut open), ((1, 1), Ok(None)));
        let sound = TrySound {
            of: Of::Recording(sample),
            pitch: None,
            velocity: 100,
        };
        assert_eq!(Dawai::try_sound(&mut has, (1, 1), sound), Ok(None));
        let [ours, right] = [&mut open, &mut has].map(|each| plays(each, SECOND));
        assert!(loudest(&right) > 0.01);
        assert!(ours == right, "playing: {playing}");

        for each in [&mut open, &mut has] {
            Dawai::let_go_note(each, (1, 1));
            plays(each, SECOND);
        }
        assert_eq!(loudest(&plays(&mut open, 4_800)), 0.0, "it's let go");
        // It's read already, so it comes at once.
        press(&mut open, 2, numbers[0]);
        assert_eq!(Dawai::tried_in_folder(&mut open), [((1, 2), Ok(None))]);
        assert!(loudest(&plays(&mut open, SECOND)) > 0.01);
        // The song knows nothing of any of it.
        let song = open.stage.song();
        assert_eq!(song.since(0).count(), 0);
        assert_eq!(song.records().of(Kind::Sample).count(), 0);
        assert_eq!(open.stage.log_since(0).count(), log);
    }
    assert_eq!(tree(&place.sounds()).0, before);
}

#[test]
fn its_memory_goes_by_itself() {
    let (_place, browser, numbers) = files(&[("one.wav", 1), ("other.wav", 1)]);
    let its_sound = |open: &OpenSong, number| -> Weak<[[f32; 2]]> {
        let read = open.guests.has_read(number).expect("it's there");
        Arc::downgrade(&read.sound.sound())
    };
    for playing in [false, true] {
        let mut open = empty();
        open.has_folders(browser.clone());
        if playing {
            open.play_aloud().unwrap();
        }
        // As the song's thread does, whatever is asked.
        let goes_on = |open: &mut OpenSong, seconds: usize| {
            for _ in 0..seconds {
                plays(open, SECOND);
                open.read_soon();
            }
        };
        press(&mut open, 1, numbers[0]);
        assert_eq!(answer(&mut open).1, Ok(None));
        let one = its_sound(&open, numbers[0]);
        goes_on(&mut open, 12);
        assert!(one.strong_count() > 0, "its key is down");
        Dawai::let_go_note(&mut open, (1, 1));
        goes_on(&mut open, 9);
        assert!(one.strong_count() > 0, "it could still ring");
        // It's in the first plan without it for its end, and in the second it's gone.
        goes_on(&mut open, 6);
        until("it's freed", || one.strong_count() == 0);
        assert!(open.guests.now.is_none());

        // Another one takes its place.
        press(&mut open, 2, numbers[0]);
        assert_eq!(answer(&mut open).1, Ok(None));
        let one = its_sound(&open, numbers[0]);
        goes_on(&mut open, 1);
        press(&mut open, 3, numbers[1]);
        assert_eq!(answer(&mut open).1, Ok(None));
        goes_on(&mut open, 4);
        until("the first is freed", || one.strong_count() == 0);
    }
}

#[test]
fn a_disk_that_hangs_holds_up_nothing() {
    let (browser, tries) = on(&["/half"]);
    reads(&browser, 1);
    let sound = finds(&browser, "").sounds[0].number;
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    open.has_folders(browser);
    press(&mut open, 1, sound);
    until("it's stuck", || tries.disk.stuck() == 1);
    open.play_aloud().unwrap();
    assert!(loudest(&plays(&mut open, SECOND)) > 0.01);
    let (_, steps) = open.make_steps(|song| song.new_track("More", 1, 9.0));
    let ask = Ask::agent(By::new(&Who::new("a1"), 0, 1)).at(When::Now);
    open.edit(steps, ask).unwrap();
    plays(&mut open, SECOND);
    assert_eq!(Dawai::tried_in_folder(&mut open), []);
    // Nor does a pause, and that ends the wait for the sound.
    open.pause().unwrap();
    let not_heard = Ok(Some(Silent::NotLoaded));
    assert_eq!(answer(&mut open), ((1, 1), not_heard));

    press(&mut open, 2, sound);
    assert_eq!(Dawai::tried_in_folder(&mut open), []);
    tries.passes(11);
    let (which, no) = answer(&mut open);
    let wrong = no.unwrap_err().wrong;
    assert_eq!(which, (1, 2));
    assert_eq!(wrong, "The disk with that sound isn't answering");
    assert_eq!(tries.disk.stuck(), 1, "the other one didn't touch it");
    assert!(!tries.log().contains('/'), "{}", tries.log());
    tries.disk.lets_go();
}

/// Whichever way it's over before it has been read.
#[test]
fn a_key_that_is_up_before_it_is_read_is_never_heard() {
    type Ends = fn(&mut OpenSong);
    let ends: [(&str, Ends); 4] = [
        ("let go", |open| Dawai::let_go_note(open, (1, 1))),
        ("its window goes", |open| Dawai::lets_go_of_notes(open, 1)),
        ("a pause", |open| open.pause().unwrap()),
        ("silence", |open| open.silence()),
    ];
    let (_place, browser, numbers) = files(&[("one.wav", 1), ("other.wav", 1)]);
    let not_heard = Ok(Some(Silent::NotLoaded));
    for (which, ends) in ends {
        let mut open = empty();
        open.has_folders(browser.clone());
        press(&mut open, 1, numbers[0]);
        ends(&mut open);
        let went = Dawai::tried_in_folder(&mut open);
        assert_eq!(went, [((1, 1), not_heard.clone())], "{which}");
        assert!(open.guests.reads.is_none() && open.guests.now.is_none());
        assert_eq!(loudest(&plays(&mut open, 4_800)), 0.0, "{which}");
    }
    // Another is pressed: only that one is heard.
    let mut open = empty();
    open.has_folders(browser);
    press(&mut open, 1, numbers[0]);
    press(&mut open, 2, numbers[1]);
    let went = Dawai::tried_in_folder(&mut open);
    assert_eq!(went[0], ((1, 1), not_heard));
    if went.len() == 1 {
        assert_eq!(answer(&mut open), ((1, 2), Ok(None)));
    }
    assert!(open.guests.has_read(numbers[1]).is_some());
    assert!(loudest(&plays(&mut open, SECOND)) > 0.01);
}
