//! Real racks, saved in a folder of the test's own and heard through a song that nobody keeps.
use super::*;
use crate::racks::tests::Place as Folders;
use crate::racks::{RackToSave, Racks};
use crate::recordings::{Find, Reader};
use crate::{Moves, SOUND_FILES, ready_sounds, test_song};
use link::{Dawai, add_node, add_saved, add_sound};
use song::Place;
use stage::Ask;

const SECOND: usize = 48_000;

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

fn empty() -> OpenSong {
    OpenSong::new(Song::new(translator::nodes()), Moves::Steps)
}

/// A rack with these sounds beside each other, and these after them. `level`: of what makes them.
fn rack(sounds: &[&str], level: Option<f64>, after: &[&str]) -> RackToSave {
    let mut song = Song::new(translator::nodes());
    let mut draft = song.draft();
    let track = add_sound(&mut draft, ready_sounds(), Of::Sound(sounds[0]), None);
    let track = track.ok().unwrap();
    for more in &sounds[1..] {
        add_node(&mut draft, more, Place::In(track)).ok().unwrap();
    }
    for effect in after {
        add_node(&mut draft, effect, Place::In(track)).ok().unwrap();
    }
    let nodes: Vec<Id> = draft.records().naming_of(track, Kind::Node).collect();
    let own = |id: &Id| draft.records().get(*id).unwrap().get("own").is_some();
    let nodes: Vec<Id> = nodes.into_iter().filter(|id| !own(id)).collect();
    let rack = draft.group(&nodes, "Loud").unwrap();
    if let Some(level) = level {
        let all: Vec<Id> = draft.records().of(Kind::Node).map(|(id, _)| id).collect();
        for id in all {
            let is = draft.records().value(id, "is").unwrap();
            if sounds.contains(&is.text().unwrap()) {
                draft.step(Step::set(id, "set.level", level)).unwrap();
            }
        }
    }
    let steps = draft.done().0;
    song.edit(steps, by()).unwrap();
    RackToSave::new(song.records(), None, rack, None).unwrap()
}

/// Each is saved, by the numbers from 1 on.
fn with(all: Vec<RackToSave>) -> (Folders, Racks, crate::folder::Folder) {
    let folders = Folders::new();
    let (racks, own) = folders.starts();
    for one in all {
        racks.save(one).unwrap();
    }
    (folders, racks, own)
}

fn press(open: &mut OpenSong, note: u64, rack: u64, pitch: Option<u8>) {
    let sound = TryInFolder {
        sound: rack,
        pitch,
        velocity: 100,
    };
    Dawai::try_rack(open, (1, note), sound).unwrap();
}

/// What came of the next one, once that's known.
fn answer(open: &mut OpenSong) -> link::TriedInFolder {
    for _ in 0..30_000 {
        if let Some(one) = Dawai::tried_in_folder(open).pop() {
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

fn loud(sound: &[[f32; 2]]) -> f64 {
    let loud = measure::loudest_moment(RATE, sound).unwrap();
    loud.expect("it's heard")
}

/// What stands at the top is about what dawai's own sounds do, on the same press.
#[test]
fn a_rack_may_be_about_as_loud_as_the_loudest_of_dawais_own_sounds() {
    let listed = SOUNDS.iter().filter(|sound| sound.sort != Sort::Effect);
    let files = SOUND_FILES.iter().map(|(id, _)| *id);
    let (mut loudest, mut most) = (f64::NEG_INFINITY, 0f32);
    for id in listed.map(|sound| sound.id).chain(files) {
        let mut open = empty();
        let sound = TrySound {
            of: Of::Sound(id),
            pitch: None,
            velocity: 100,
        };
        Dawai::try_sound(&mut open, (1, 1), sound).unwrap();
        let heard = plays(&mut open, SECOND);
        println!("{id}: {:.1} LUFS, {:.3}", loud(&heard), highest(&heard));
        loudest = loudest.max(loud(&heard));
        most = most.max(highest(&heard));
    }
    // At -19.8 and 0.33.
    let near = LOUDEST..LOUDEST + 1.0;
    assert!(near.contains(&loudest), "{loudest}");
    assert!((HIGHEST / 2.0..=HIGHEST).contains(&most), "{most}");
}

#[test]
fn it_goes_by_what_the_ear_hears_and_by_the_highest_sample_and_only_down() {
    let is = |loud, highest, lower: f32| {
        let by = turned_down(loud, highest);
        assert!((by - lower).abs() < 1e-3, "{loud:?}, {highest}: {by}");
    };
    is(Some(LOUDEST), HIGHEST, 1.0);
    is(Some(LOUDEST - 30.0), 0.01, 1.0);
    is(Some(LOUDEST + 20.0), 0.4, 0.1);
    // A short knock.
    is(Some(LOUDEST - 10.0), 4.0 * HIGHEST, 0.25);
    is(None, 0.0, 1.0);
}

#[test]
fn a_very_loud_rack_is_no_louder_than_dawais_own_sounds() {
    let (_folders, racks, _own) = with(vec![
        rack(&["saw", "tone", "saw"], Some(6.0), &["drive", "limiter"]),
        // One that takes a while to get loud.
        rack(&["saw", "noise"], Some(6.0), &["echo", "room"]),
    ]);
    let mut open = empty();
    open.has_racks(racks);
    for number in 1..=2 {
        press(&mut open, number, number, None);
        assert_eq!(answer(&mut open), ((1, number), Ok(None)));
        let heard = plays(&mut open, 20 * SECOND);
        let (is, most) = (loud(&heard), highest(&heard));
        assert!(
            is <= LOUDEST + 0.1 && most <= HIGHEST * 1.01,
            "{number}: {is}, {most}"
        );
        assert!(
            is > LOUDEST - 1.0 || most > HIGHEST * 0.9,
            "{number}: {is}, {most}"
        );
        Dawai::let_go_note(&mut open, (1, number));
        plays(&mut open, SECOND);
    }
}

#[test]
fn one_that_isnt_loud_is_heard_as_it_is_once_its_added() {
    let quiet = || rack(&["saw", "tone"], Some(-30.0), &["filter", "echo"]);
    let (_folders, racks, _own) = with(vec![quiet()]);
    let saved = racks.list().unwrap().unwrap()[0].rack.clone().unwrap();
    let mut tried = empty();
    tried.has_racks(racks);
    press(&mut tried, 1, 1, Some(50));
    assert_eq!(answer(&mut tried).1, Ok(None));

    let mut added = empty();
    let (track, steps) = added.make_steps(|song| {
        let mut draft = song.draft();
        let one = BroughtRack {
            number: 1,
            rack: saved,
            instead: None,
        };
        let (rack, _) = add_saved(&mut draft, &one, None).ok().unwrap();
        let track = draft.records().get(rack).unwrap().owner().unwrap();
        (track, draft.done().0)
    });
    added.edit(steps, Ask::person(by())).unwrap();
    let note = What::Note {
        track,
        pitch: 50,
        velocity: 100,
        long: Ticks::from_quarters(16.0),
    };
    let render = added.to_hear_in(added.stage.song().records().clone(), note);
    let mut rendering = render.begin().unwrap();
    let mut is = vec![];
    while let Some([_, track]) = rendering.next() {
        is.extend_from_slice(track);
    }
    let [a, b] = [plays(&mut tried, 4 * SECOND), is[..4 * SECOND].to_vec()].map(|x| loud(&x));
    assert!((a - b).abs() < 0.3, "{a} and {b}");
}

#[test]
fn what_plays_goes_on_and_the_song_has_nothing_of_it() {
    let (_folders, racks, _own) = with(vec![rack(&["saw"], None, &["limiter"])]);
    let song = test_song(1).unwrap();
    let [mut with, mut without] = [song.clone(), song].map(|x| OpenSong::new(x, Moves::Steps));
    with.has_racks(racks);
    for each in [&mut with, &mut without] {
        each.play_aloud().unwrap();
        plays(each, 10_000);
    }
    press(&mut with, 1, 1, None);
    assert_eq!(answer(&mut with).1, Ok(None));
    let apart = |a: &[[f32; 2]], b: &[[f32; 2]]| {
        let pairs = a.as_flattened().iter().zip(b.as_flattened());
        pairs.fold(0f32, |most, (a, b)| most.max((a - b).abs()))
    };
    let [a, b] = [&mut with, &mut without].map(|each| plays(each, SECOND));
    assert!(apart(&a, &b) > 0.01, "it's heard");
    Dawai::let_go_note(&mut with, (1, 1));
    let [a, b] = [&mut with, &mut without].map(|each| {
        plays(each, 2 * SECOND);
        plays(each, SECOND)
    });
    assert!(highest(&b) > 0.01 && apart(&a, &b) < 1e-4);
    assert!(with.stage.song().records() == without.stage.song().records());
    let edits = [&with, &without].map(|each| each.stage.song().since(0).count());
    assert_eq!(edits[0], edits[1]);
    assert_eq!(with.how_are_you().off, []);
}

#[test]
fn it_says_why_one_isnt_heard_and_remembers_one_that_was() {
    let echo = {
        let mut song = Song::new(translator::nodes());
        let mut draft = song.draft();
        let track = add_sound(&mut draft, ready_sounds(), Of::Sound("saw"), None);
        let place = Place::In(track.ok().unwrap());
        let echo = add_node(&mut draft, "echo", place).ok().unwrap();
        let rack = draft.group(&[echo], "Echo").unwrap();
        let steps = draft.done().0;
        song.edit(steps, by()).unwrap();
        RackToSave::new(song.records(), None, rack, None).unwrap()
    };
    let (_folders, racks, _own) = with(vec![rack(&["saw"], None, &[]), echo]);
    let mut open = empty();
    open.has_racks(racks.clone());
    press(&mut open, 1, 2, None);
    let no = answer(&mut open).1.unwrap_err();
    assert_eq!(no.wrong, "This rack makes no sound by itself");

    // Its key is up, or another is pressed, before it's there.
    let not_loaded = Ok(Some(Silent::NotLoaded));
    press(&mut open, 2, 1, None);
    Dawai::let_go_note(&mut open, (1, 2));
    assert_eq!(answer(&mut open), ((1, 2), not_loaded));
    assert_eq!(highest(&plays(&mut open, SECOND)), 0.0);

    press(&mut open, 3, 1, None);
    assert_eq!(answer(&mut open).1, Ok(None));
    assert!(highest(&plays(&mut open, SECOND)) > 0.01);
    let waveforms = Dawai::waveforms(&mut open);
    let [((1, 3), waveform)] = &waveforms[..] else {
        panic!("it has one waveform")
    };
    assert!(waveform.seconds > 7.9 && waveform.parts.len() == 120);
    // The second time it's there at once.
    press(&mut open, 4, 1, None);
    assert_eq!(Dawai::tried_in_folder(&mut open), [((1, 4), Ok(None))]);
    assert_eq!(Dawai::waveforms(&mut open).len(), 1);
    // On another key it's another note.
    press(&mut open, 5, 1, Some(40));
    assert_eq!(Dawai::tried_in_folder(&mut open), []);
    assert_eq!(answer(&mut open), ((1, 5), Ok(None)));

    racks.remove(1).unwrap();
    press(&mut open, 6, 1, None);
    let no = answer(&mut open).1.unwrap_err();
    assert_eq!(no.wrong, "This rack isn't in the browser any more");
}

/// Its thread may be starved, but what's asked for then never comes late.
#[test]
fn what_takes_too_long_is_refused() {
    let (_folders, racks, _own) = with(vec![rack(&["saw"], None, &[])]);
    let comes = racks.comes(1).unwrap();
    let of = WhichNote {
        rack: 1,
        pitch: None,
        velocity: 100,
        tempo: 120.0,
    };
    let no = make(&comes, of, &translator::nodes(), None, &|| false);
    assert_eq!(no.err(), Some(too_long()));
}

/// Also while its key is down: a recording of the song is never silent for it.
#[test]
fn a_note_makes_way_when_a_recording_needs_its_memory() {
    for playing in [false, true] {
        let (_folders, racks, _own) = with(vec![rack(&["saw"], None, &[])]);
        // A note of 8 seconds takes some 3 MB.
        let memory = Memory::new(8_000_000);
        let reader = Reader::start(memory.clone(), Find::once(|_| Ok(None))).unwrap();
        let mut open = empty().read_by(reader);
        open.has_racks(racks);
        if playing {
            open.play_aloud().unwrap();
        }
        press(&mut open, 1, 1, None);
        assert_eq!(answer(&mut open).1, Ok(None));
        plays(&mut open, SECOND);
        open.read_soon();
        assert!(memory.used() > 3_000_000);
        let its = memory.clone();
        let taker = std::thread::spawn(move || its.take("song.wav", 1_000_000, false));
        while !taker.is_finished() {
            // As the song's thread does.
            plays(&mut open, 2_400);
            open.read_soon();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(taker.join().unwrap(), Ok(true));
        assert_eq!(memory.used(), 8_000_000);
        // It would have to be made again, and there's no room for that now.
        press(&mut open, 2, 1, None);
        assert_eq!(answer(&mut open).1, Err(cant_hear(CantHear::NoMemory)));
    }
}
