//! The sounds and effects a window can give a track, with the real nodes. Those that are one node are in
//! crates/link/src/sounds.rs. The others are files in `sounds`, and every one of those is tried here, so a new one needs no test.
mod common;

use common::{Dawai, Place, window_secret};
use dawai::{FIRST, Moves, OpenSong, RATE, SOUND_FILES, What, first_song, ready_sounds};
use link::{NotAdded, Of, SOUNDS, Sort, add_sound, use_sound};
use measure::{Meter, Numbers};
use nodes as _; // so that this test program has them too
use serde_json::{Value as Json, json};
use song::saving::{Sound as Ready, SoundSort};
use song::{
    AddNode, AddSample, AddSend, By, ClipAt, Id, Kind, NewClip, NewNote, Part, Place as Where,
    Recording, Song, SongDraft, Step, Who, Why,
};
use stage::Ask;
use stage::levels::{self, Fits, ToFit};
use std::time::{Duration, Instant};
use time::Ticks;

#[path = "../../link/tests/common/window.rs"]
mod window;
use window::Window;

/// A song with nothing in it.
fn empty() -> OpenSong {
    OpenSong::new(Song::new(translator::nodes()), Moves::Steps)
}

fn ask() -> Ask {
    Ask::person(By::new(&Who::new("p1"), 0, 1))
}

/// Puts an edit together as a window's is, and does it. Gives the number it has.
fn does<T>(open: &mut OpenSong, make: impl FnOnce(&mut SongDraft) -> T) -> (T, u64) {
    let mut make = Some(make);
    let (made, steps) = open.make_steps(|song| {
        let mut draft = song.draft();
        let made = (make.take().expect("once"))(&mut draft);
        (made, draft.done().0)
    });
    let asked = open.edit(steps, ask()).expect("what's made is valid");
    (made, asked.map_or(0, |asked| asked.number))
}

fn gives(open: &mut OpenSong, of: Of, to: Option<Id>) -> (Id, u64) {
    does(open, |draft| {
        add_sound(draft, ready_sounds(), of, to)
            .ok()
            .expect("it's added")
    })
}

/// How loud this sound begins in the place of the one on this track, however slow this computer is.
fn measures(open: &mut OpenSong, of: Of, track: Id) -> Fits {
    let old = open.stage().song().records().clone();
    let Some(begins) = Fits::begins(&old, track) else {
        return Fits::Reckoned;
    };
    let steps = open.make_steps(|song| {
        let mut draft = song.draft();
        let used = use_sound(&mut draft, ready_sounds(), of, track, begins);
        assert!(used.is_ok());
        draft.done().0
    });
    let most = Duration::from_secs(600);
    let to_fit = ToFit {
        track,
        old,
        steps,
        begins,
    };
    let measuring = link::Dawai::fits(open, to_fit, Instant::now() + most).unwrap();
    let fits = measuring.waits(most).unwrap();
    assert_ne!(fits, Fits::Reckoned, "it was measured");
    fits
}

/// In place of the sound that's on the track.
fn uses(open: &mut OpenSong, of: Of, track: Id) -> u64 {
    let fits = measures(open, of, track);
    let used = |draft: &mut SongDraft| use_sound(draft, ready_sounds(), of, track, fits).ok();
    let (used, number) = does(open, used);
    assert_eq!(used, Some(track));
    number
}

fn new_track(open: &mut OpenSong, name: &str) -> Id {
    let add = song::AddTrack {
        name: name.into(),
        ..song::AddTrack::default()
    };
    does(open, |draft| draft.add_track(add).unwrap()).0
}

fn new_node(open: &mut OpenSong, track: Id, is: &str) -> Id {
    let add = AddNode {
        place: Where::In(track),
        is: is.into(),
        name: is.into(),
        box_name: "Box".into(),
        set: vec![],
    };
    does(open, |draft| draft.add_node(add).unwrap().node).0
}

/// What each node on the track is and is called, but for its own four. Sorted.
fn on(open: &OpenSong, track: Id) -> Vec<(String, String)> {
    let records = open.stage().song().records();
    let mut all: Vec<_> = records
        .of(Kind::Node)
        .filter(|(id, node)| records.track_of(*id) == Some(track) && node.get("own").is_none())
        .map(|(id, node)| {
            let is = node.get("is").and_then(|is| is.text()).unwrap();
            (is.to_string(), records.name(id).unwrap().to_string())
        })
        .collect();
    all.sort();
    all
}

/// The one node of this kind on the track.
fn the(open: &OpenSong, track: Id, is: &str) -> Id {
    let records = open.stage().song().records();
    let mut found = records.of(Kind::Node).filter(|(id, node)| {
        node.get("is").and_then(|is| is.text()) == Some(is) && records.track_of(*id) == Some(track)
    });
    found.next().expect(is).0
}

fn setting(open: &OpenSong, node: Id, name: &str) -> Option<song::Value> {
    let records = open.stage().song().records();
    records.value(node, &format!("set.{name}"))
}

/// The lines of one of a node's lists, as their values.
fn lines(open: &OpenSong, node: Id, field: &str) -> Vec<song::Value> {
    let records = open.stage().song().records();
    let all = records.naming_of(node, Kind::Entry);
    all.filter_map(|line| records.value(line, field)).collect()
}

fn name(open: &OpenSong, id: Id) -> String {
    open.stage().song().records().name(id).unwrap().into()
}

fn all_of(sort: Sort) -> impl Iterator<Item = &'static link::Sound> {
    SOUNDS.iter().filter(move |sound| sound.sort == sort)
}

/// The instruments and drums.
fn makes_sound() -> impl Iterator<Item = &'static link::Sound> {
    SOUNDS.iter().filter(|sound| sound.sort != Sort::Effect)
}

/// Why it isn't added. Nothing is.
fn refused(open: &mut OpenSong, to: Id) -> (Why, String) {
    let before = open.stage().song().records().clone();
    let (why, _) = does(open, |draft| {
        match add_sound(draft, ready_sounds(), Of::Sound("saw"), Some(to)) {
            Err(NotAdded::Here(not)) => (not.why, not.wrong),
            Err(NotAdded::Song(no)) => (no.why, no.wrong),
            _ => panic!("it isn't refused"),
        }
    });
    assert!(*open.stage().song().records() == before);
    why
}

#[test]
fn each_sound_goes_on_a_new_track_and_on_an_empty_one() {
    for sound in makes_sound() {
        let mut open = empty();
        let (new, _) = gives(&mut open, Of::Sound(sound.id), None);
        assert_eq!(name(&open, new), sound.name);
        let empty = new_track(&mut open, "Mine");
        gives(&mut open, Of::Sound(sound.id), Some(empty));
        for track in [new, empty] {
            let all = on(&open, track);
            let is: Vec<&str> = all.iter().map(|(is, _)| is.as_str()).collect();
            let mut want = ["notes", sound.id];
            want.sort();
            assert_eq!(is, want);
            let around = the(&open, track, "notes");
            assert_eq!(name(&open, around), sound.name);
            assert!(setting(&open, the(&open, track, sound.id), "level").is_some());
            let drum = sound.sort == Sort::Drum;
            assert_eq!(lines(&open, around, "set.name").len(), usize::from(drum));
        }
        // Another one of the same gets the next number.
        let (next, _) = gives(&mut open, Of::Sound(sound.id), None);
        assert_eq!(name(&open, next), format!("{} 2", sound.name));
    }
}

#[test]
fn a_track_with_a_sound_is_never_changed() {
    let mut open = empty();
    let (saw, _) = gives(&mut open, Of::Sound("saw"), None);
    assert_eq!(
        refused(&mut open, saw),
        (Why::InTheWay, "Saw has a sound already".into())
    );
    let boxed = new_track(&mut open, "Empty box");
    new_node(&mut open, boxed, "notes");
    assert_eq!(refused(&mut open, boxed).0, Why::InTheWay);
    let played = new_track(&mut open, "Noise");
    new_node(&mut open, played, "noise");
    assert_eq!(refused(&mut open, played).0, Why::InTheWay);
    let bus = new_track(&mut open, "Bus");
    let send = AddSend {
        from: saw,
        to: bus,
        level: None,
        tap: None,
        name: "Send".into(),
    };
    does(&mut open, |draft| draft.send(send).unwrap());
    assert_eq!(refused(&mut open, bus).0, Why::InTheWay);
    assert_eq!(refused(&mut open, Id::MAIN).0, Why::NotAllowed);
}

#[test]
fn an_effect_stays_after_the_new_sound_and_one_undo_takes_all_of_it_back() {
    let mut open = empty();
    let track = new_track(&mut open, "Mine");
    let echo = new_node(&mut open, track, "echo");
    let before = open.stage().song().records().clone();
    let (_, number) = gives(&mut open, Of::Sound("tone"), Some(track));
    let records = open.stage().song().records();
    let around = the(&open, track, "notes");
    let id = |cable: &song::Record, end| cable.get(end).and_then(|value| value.id());
    let into_the_echo = records
        .of(Kind::Cable)
        .any(|(_, c)| id(c, "from") == Some(around) && id(c, "to") == Some(echo));
    assert!(into_the_echo);
    open.undo(number, ask()).unwrap();
    assert!(*open.stage().song().records() == before);
    let (_, number) = gives(&mut open, Of::Sound("kick"), None);
    open.undo(number, ask()).unwrap();
    assert!(*open.stage().song().records() == before);
}

#[test]
fn a_recording_gets_a_sampler_and_a_short_one_plays_to_its_end() {
    let mut open = empty();
    for (name_of, seconds, until) in [("Hit", 1, true), ("Rain", 3, false)] {
        let sample = AddSample {
            name: name_of.into(),
            of: Recording {
                file: format!("{name_of}.wav"),
                rate: i64::from(RATE),
                frames: seconds * i64::from(RATE),
                channels: 2,
                source: None,
            },
            root: None,
            beats: None,
            loops: None,
        };
        let sample = does(&mut open, |draft| draft.add_sample(sample).unwrap()).0;
        let (track, _) = gives(&mut open, Of::Recording(sample), None);
        // Tracks and recordings share their names.
        assert_eq!(name(&open, track), format!("{name_of} 2"));
        let around = the(&open, track, "notes");
        assert_eq!(name(&open, around), name_of);
        let to_the_end = setting(&open, around, "until") == Some("The end".into());
        assert_eq!(to_the_end, until);
        let sampler = the(&open, track, "sampler");
        assert_eq!(lines(&open, sampler, "set.sample"), [sample.into()]);
    }
}

/// Whether a cable goes from one to the other.
fn joined(open: &OpenSong, from: Id, to: Id) -> bool {
    let records = open.stage().song().records();
    let end = |cable: &song::Record, end| cable.get(end).and_then(|value| value.id());
    records
        .of(Kind::Cable)
        .any(|(_, c)| end(c, "from") == Some(from) && end(c, "to") == Some(to))
}

/// The track's own mute, which comes right before its level.
fn mute(open: &OpenSong, track: Id) -> Id {
    let records = open.stage().song().records();
    let mut found = records.of(Kind::Node).filter(|(id, node)| {
        records.track_of(*id) == Some(track)
            && node.get("own").is_some()
            && node.get("is").and_then(|is| is.text()) == Some("mute")
    });
    found.next().expect("every track has one").0
}

#[test]
fn an_effect_goes_last_on_any_track_and_one_undo_takes_it_out() {
    let mut open = empty();
    let (saw, _) = gives(&mut open, Of::Sound("saw"), None);
    let bare = new_track(&mut open, "Bare");
    for sound in all_of(Sort::Effect) {
        for track in [saw, bare, Id::MAIN] {
            let records = open.stage().song().records();
            // A limiter on Master goes after its level, and all the rest before.
            let end = match (track, sound.id) {
                (Id::MAIN, "limiter") => records.own_node(track, Part::Out).unwrap(),
                _ => mute(&open, track),
            };
            let last = |records: &song::Records| {
                let into = records.of(Kind::Cable).filter_map(|(_, c)| {
                    let id = |end| c.get(end).and_then(|value| value.id());
                    (id("to") == Some(end)).then(|| id("from")).flatten()
                });
                into.collect::<Vec<_>>()
            };
            let (before, came) = (records.clone(), last(records));
            let of_its_kind = |all: Vec<(String, String)>| {
                let all = all.into_iter();
                all.filter(|(is, _)| is == sound.id).count()
            };
            let had = of_its_kind(on(&open, track));
            let (node, number) = gives(&mut open, Of::Sound(sound.id), Some(track));
            // Master has a Limiter from the start, so the next one there is "Limiter 2".
            assert!(name(&open, node).starts_with(sound.name), "{}", sound.id);
            assert_eq!(of_its_kind(on(&open, track)), had + 1);
            assert!(joined(&open, node, end), "{}", sound.id);
            for from in came {
                assert!(joined(&open, from, node), "{}", sound.id);
                assert!(!joined(&open, from, end), "{}", sound.id);
            }
            open.undo(number, ask()).unwrap();
            assert!(*open.stage().song().records() == before, "{}", sound.id);
        }
        let ((why, wrong), _) = does(&mut open, |draft| {
            match add_sound(draft, ready_sounds(), Of::Sound(sound.id), None) {
                Err(NotAdded::Here(not)) => (not.why, not.wrong),
                _ => panic!("it isn't refused"),
            }
        });
        assert_eq!(
            (why, wrong.as_str()),
            (Why::NotAllowed, "An effect needs a track")
        );
    }
}

/// Also on one that another track is sent to, which `add_sound` refuses.
#[test]
fn a_sound_takes_the_place_of_another_and_the_effects_stay() {
    let mut open = empty();
    let (track, _) = gives(&mut open, Of::Sound("saw"), None);
    let echo = new_node(&mut open, track, "echo");
    let (other, _) = gives(&mut open, Of::Sound("tone"), None);
    let send = AddSend {
        from: other,
        to: track,
        level: None,
        tap: None,
        name: "Send".into(),
    };
    does(&mut open, |draft| draft.send(send).unwrap());
    let plain = makes_sound().map(|sound| sound.id);
    let files = ready_sounds().iter().map(|sound| &*sound.id);
    for id in plain.chain(files) {
        let before = open.stage().song().records().clone();
        let number = uses(&mut open, Of::Sound(id), track);
        let is_box = |(_, node): &(Id, &song::Record)| {
            node.owner() == Some(track) && node.get("is") == Some(&"notes".into())
        };
        let boxes = open.stage().song().records().of(Kind::Node).filter(is_box);
        let boxes: Vec<Id> = boxes.map(|(id, _)| id).collect();
        assert!(!boxes.is_empty(), "{id}");
        for from in boxes {
            assert!(joined(&open, from, echo), "{id}");
            assert!(!joined(&open, from, mute(&open, track)), "{id}");
        }
        let mut alone = empty();
        let (new, _) = gives(&mut alone, Of::Sound(id), None);
        assert_eq!(on(&open, track).len(), on(&alone, new).len() + 1, "{id}");
        open.undo(number, ask()).unwrap();
        assert!(*open.stage().song().records() == before, "{id}");
        uses(&mut open, Of::Sound(id), track);
    }
    for (of, to) in [("echo", track), ("saw", Id::MAIN)] {
        let before = open.stage().song().records().clone();
        let why = |draft: &mut SongDraft| match use_sound(
            draft,
            ready_sounds(),
            Of::Sound(of),
            to,
            Fits::Reckoned,
        ) {
            Err(NotAdded::Here(not)) => not.why,
            Err(NotAdded::Song(no)) => no.why,
            _ => panic!("it isn't refused"),
        };
        assert_eq!(does(&mut open, why).0, Why::NotAllowed);
        assert!(*open.stage().song().records() == before);
    }
}

/// The add as a window says it, to a real copy of the program, and its undo.
#[test]
fn a_window_adds_a_sound_and_takes_it_back() {
    let place = Place::new();
    let dawai = Dawai::stepped(&place, "data", 1);
    let secret = window_secret(&place.at("data"));
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    window.say(&json!({"is": "hello", "version": 1, "secret": secret}));
    window.hears("hello");
    let list = window.hears("nodes");
    let list = list["sounds"].as_array().unwrap();
    let ids = SOUNDS.iter().map(|sound| sound.id);
    let ids: Vec<&str> = ids.chain(SOUND_FILES.iter().map(|(id, _)| *id)).collect();
    assert!(list.iter().map(|sound| &sound["id"]).eq(&ids));
    let whole = window.hears("whole");
    let bass = whole["song"].as_array().unwrap().iter();
    let bass = bass
        .filter(|one| one["name"] == "Bass")
        .map(|one| one["id"].clone());
    let bass = bass.into_iter().next().expect("the test song has one");

    let example = include_str!("../../link/messages/window-edit-add-sound.json");
    let example: Json = serde_json::from_str(example).unwrap();
    let ask = window.asks(example);
    let answer = window.until(ask).pop().unwrap();
    assert_eq!(answer["is"], "change", "{answer}");
    let number = answer["change"]["edit"].clone();

    let steps = json!([{"do": "add_sound", "sound": "saw", "to": bass}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    let no = window.until(ask).pop().unwrap();
    assert_eq!(
        (&no["is"], &no["why"], &no["wrong"], &no["step"]),
        (
            &json!("refused"),
            &json!("in_the_way"),
            &json!("Bass has a sound already"),
            &json!(0)
        ),
        "{no}"
    );

    // In place of the one it has, and back.
    let example = include_str!("../../link/messages/window-edit-use-sound.json");
    let mut example: Json = serde_json::from_str(example).unwrap();
    example["steps"][0]["to"] = bass.clone();
    let ask = window.asks(example);
    let used = window.until(ask).pop().unwrap();
    assert_eq!(used["is"], "change", "{used}");
    let facts = used["change"]["did"].as_array().unwrap().iter();
    let gone = facts.filter(|fact| fact["gone"]["kind"] == "node" && fact["gone"]["in"] == bass);
    assert!(gone.count() > 0, "{used}");
    let ask = window.asks(json!({"is": "undo", "number": used["change"]["edit"]}));
    let undone = window.until(ask).pop().unwrap();
    assert_eq!(undone["is"], "change", "{undone}");
    let steps = json!([{"do": "add_sound", "sound": "saw", "instead": true}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    assert_eq!(window.until(ask).pop().unwrap()["is"], "refused");

    let ask = window.asks(json!({"is": "undo", "number": number}));
    let undone = window.until(ask).pop().unwrap();
    assert_eq!(undone["is"], "change", "{undone}");

    // And those that have a file, which a search finds.
    for sound in ready_sounds().iter() {
        let ask = window.asks(json!({"is": "find", "for": sound.name}));
        let answer = window.until(ask).pop().unwrap();
        let found = answer["found"].as_array().unwrap();
        let is_it = |one: &&Json| one["is"] == "sound" && one["id"] == *sound.id;
        let it = found.iter().find(is_it).expect(&sound.id);
        assert_eq!(it["about"], *sound.about);
        let steps = json!([{"do": "add_sound", "sound": sound.id}]);
        let ask = window.asks(json!({"is": "edit", "steps": steps}));
        let answer = window.until(ask).pop().unwrap();
        assert_eq!(answer["is"], "change", "{answer}");
    }
}

/// One note of half a second, as hard as can be: middle C, or the drum's own note.
fn hears(id: &str, pitch: i64) -> Numbers {
    let mut open = empty();
    let (track, _) = gives(&mut open, Of::Sound(id), None);
    measured(&mut open, track, pitch, Ticks(960))
}

fn measured(open: &mut OpenSong, track: Id, pitch: i64, long: Ticks) -> Numbers {
    let render = open.to_hear(What::Note {
        track,
        pitch,
        velocity: 127,
        long,
    });
    let mut rendering = render.begin().unwrap();
    let mut sound = vec![];
    while let Some([_, track]) = rendering.next() {
        sound.extend_from_slice(track);
    }
    numbers(sound)
}

fn numbers(mut sound: Vec<[f32; 2]>) -> Numbers {
    // Loudness takes 0.4 s at least.
    sound.resize(sound.len().max(RATE as usize / 2), [0.0; 2]);
    let mut meter = Meter::new(RATE).unwrap();
    meter.add(&sound);
    meter.finish()
}

#[test]
fn no_sound_is_loud_at_the_first_press_and_they_are_about_as_loud() {
    // Each sound, its note, the highest its peak may be, and how loud it was when its level was set, in LUFS. It was to
    // be -18 LUFS, but the peak wins, and a pluck and a hi-hat are mostly peak.
    let all = [
        ("saw", 60, -13.0, -18.0),
        ("tone", 60, -13.0, -18.0),
        ("fm", 60, -13.0, -18.0),
        ("pluck", 60, -13.0, -28.6),
        ("kick", 36, -6.0, -19.2),
        ("metal_noise", 42, -6.0, -29.7),
        ("noise", 38, -6.0, -21.4),
    ];
    assert_eq!(all.len(), makes_sound().count());
    let heard = all.map(|(id, pitch, ..)| hears(id, pitch));
    for ((id, ..), heard) in all.iter().zip(&heard) {
        println!("{id}: {:?} LUFS, peak {:?} dB", heard.loudness, heard.peak);
    }
    for ((id, _, most, was), heard) in all.into_iter().zip(heard) {
        let (loudness, mut peak) = (heard.loudness.unwrap(), heard.peak.unwrap());
        // Every hit of noise is another one, by the luck of its note, and another key is other luck. Neither node looks at
        // the pitch, so these are 64 hits of the same drum.
        if id == "noise" || id == "metal_noise" {
            let hits = (0..64).map(|key| hears(id, key).peak.unwrap());
            peak = hits.fold(peak, f64::max);
            println!("{id}: {peak} dB at the loudest of 64 hits");
        }
        assert!(peak <= most, "{id} peaks at {peak}");
        assert!((loudness - was).abs() <= 3.0, "{id} is {loudness} LUFS");
    }
}

/// The notes a file is tried with: those of its rows, or middle C.
fn keys(sound: &Ready) -> Vec<i64> {
    let mut open = empty();
    let (track, _) = gives(&mut open, Of::Sound(&sound.id), None);
    let records = open.stage().song().records();
    let rows = records.of(Kind::Entry).filter(|(id, row)| {
        let is_a_row = row.get("list") == Some(&"rows".into());
        is_a_row && records.track_of(*id) == Some(track)
    });
    let rows = rows.filter_map(|(id, _)| records.value(id, "set.note")?.whole());
    let rows: Vec<i64> = rows.collect();
    match sound.sort {
        SoundSort::Drum => rows,
        SoundSort::Instrument => vec![60],
    }
}

/// Nothing of the old sound is left, and the new one isn't sent twice. One that's a single node begins at least 6 dB lower,
/// and lower still if the old one was quieter than that.
#[test]
fn each_sound_in_the_place_of_another_is_never_louder_than_on_a_new_track() {
    let plain = makes_sound().map(|sound| match sound.id {
        "kick" => ("kick", 36),
        "metal_noise" => ("metal_noise", 42),
        "noise" => ("noise", 38),
        id => (id, 60),
    });
    let files = ready_sounds().iter();
    let all: Vec<(&str, i64)> = plain
        .chain(files.map(|sound| (&*sound.id, keys(sound)[0])))
        .collect();
    for (id, pitch) in &all {
        let alone = hears(id, *pitch);
        let is_plain = SOUNDS.iter().any(|sound| sound.id == *id);
        let lower = if is_plain { 6.0 } else { 0.0 };
        for (old, old_pitch) in &all {
            let mut open = empty();
            let (track, _) = gives(&mut open, Of::Sound(old), None);
            let was = measured(&mut open, track, *old_pitch, Ticks(960));
            uses(&mut open, Of::Sound(id), track);
            let heard = measured(&mut open, track, *pitch, Ticks(960));
            let louder = heard.loudness.unwrap() - alone.loudness.unwrap();
            let higher = heard.peak.unwrap() - alone.peak.unwrap();
            println!("{id} for {old}: {louder:+.1} LU, peak {higher:+.1} dB");
            // Every hit of noise is another one.
            let off = louder + lower;
            assert!(off <= 3.0, "{id} for {old} is {louder} LU louder");
            // No quieter than the old one was, unless that was louder than where the new one stops. Nor is how loud a
            // sound from a file was read well.
            let was = was.loudness.unwrap();
            let now = heard.loudness.unwrap();
            let is_file = SOUNDS.iter().all(|sound| sound.id != *old);
            let below = now - was.min(alone.loudness.unwrap() - lower);
            if is_plain && !is_file {
                assert!(below >= -6.0, "{id} for {old} is {below} LU under");
                let up = now - was;
                assert!(up <= 6.0, "{id} for {old} is {up} LU louder than it");
            }
            assert!(
                higher + lower <= 5.0,
                "{id} for {old} peaks {higher} dB higher"
            );
        }
    }
}

/// Two bars of this track of First song by itself, from bar 17.
fn in_first_song(open: &mut OpenSong, track: Id) -> Numbers {
    let bar = 4 * 960;
    let render = open.to_hear(What::Bars {
        from: Ticks(16 * bar),
        to: Ticks(18 * bar),
        tracks: vec![track],
        only_these: false,
        launched: vec![],
        given: None,
    });
    let mut rendering = render.begin().unwrap();
    let mut sound = vec![];
    while let Some([_, track]) = rendering.next() {
        sound.extend_from_slice(track);
    }
    numbers(sound)
}

fn track_called(open: &OpenSong, name: &str) -> Id {
    let records = open.stage().song().records();
    let mut tracks = records.of(Kind::Track);
    let found = tracks.find(|(track, _)| records.name(*track) == Some(name));
    found.unwrap().0
}

/// These two tracks had the largest steps: 8 to 9 LU with the level of a new track.
#[test]
fn a_sound_used_in_first_song_is_no_big_step_louder() {
    for (on, id) in [("Metal", "saw"), ("Drums", "saw")] {
        let mut song = Song::new(translator::nodes());
        first_song(&mut song, FIRST).unwrap();
        let mut open = OpenSong::new(song, Moves::Steps);
        let track = track_called(&open, on);
        let old = in_first_song(&mut open, track);
        uses(&mut open, Of::Sound(id), track);
        let new = in_first_song(&mut open, track);
        let louder = new.loudness.unwrap() - old.loudness.unwrap();
        println!("{id} on {on}: {louder:+.1} LU");
        assert!(louder <= 6.0, "{id} on {on} is {louder} LU louder");
    }
}

/// The pairs that came in louder when only the number on the level was looked at (#1597), by how much each is louder now.
#[test]
fn a_sound_used_in_place_of_another_is_about_as_loud_at_most() {
    let pairs = [
        ("pluck", None, "saw"),
        ("metal_noise", None, "saw"),
        ("saw", Some(-30.0), "saw"),
        ("saw", Some(-30.0), "tone"),
        ("pluck", None, "noise"),
    ];
    for (old, turned, new) in pairs {
        let mut open = empty();
        let (track, _) = gives(&mut open, Of::Sound(old), None);
        if let Some(level) = turned {
            let node = the(&open, track, old);
            turns(&mut open, node, "set.level", level.into());
        }
        let key = |id: &str| {
            if id == "metal_noise" {
                42
            } else if id == "noise" {
                38
            } else {
                60
            }
        };
        let was = measured(&mut open, track, key(old), Ticks(960));
        uses(&mut open, Of::Sound(new), track);
        let now = measured(&mut open, track, key(new), Ticks(960));
        let louder = now.loudness.unwrap() - was.loudness.unwrap();
        println!("{new} for {old} {turned:?}: {louder:+.1} LU");
        assert!(louder <= 3.0, "{new} for {old} is {louder} LU louder");
        assert!(louder >= -6.0, "{new} for {old} is {louder} LU louder");
    }
}

/// How loud one note is, and its peak.
fn loud_and_peak(open: &mut OpenSong, track: Id, pitch: i64) -> (f64, f64) {
    let heard = measured(open, track, pitch, Ticks(960));
    (heard.loudness.unwrap(), heard.peak.unwrap())
}

/// Every level and every amount of a cable on the track, sorted.
fn levels_on(open: &OpenSong, track: Id) -> Vec<String> {
    let records = open.stage().song().records();
    let nodes = records
        .of(Kind::Node)
        .filter(|(id, _)| records.track_of(*id) == Some(track));
    let mut all = vec![];
    for (node, _) in nodes {
        let name = records.name(node).unwrap();
        if let Some(level) = setting(open, node, "level") {
            all.push(format!("{name}: {level:?}"));
        }
        for cable in records.naming_of(node, Kind::Cable) {
            if let Some(amount) = records.value(cable, "amount") {
                all.push(format!("{name}, cable: {amount:?}"));
            }
        }
    }
    all.sort();
    all
}

/// A file's sources have levels of their own, many lifted by envelopes. On a track that was turned down they all come
/// down, and on one that wasn't they're as on a new track.
#[test]
fn a_sound_from_a_file_comes_in_low_on_a_track_that_was_turned_down() {
    let drums = [("snare", 38), ("clap", 39), ("hats", 42)];
    for (new, pitch) in drums {
        let mut open = empty();
        let (track, _) = gives(&mut open, Of::Sound(new), None);
        let as_it_is = levels_on(&open, track);
        let (most, most_peak) = loud_and_peak(&mut open, track, pitch);
        // Neither another file's sound nor a new plain one is turned down.
        for old in ["snare", "clap", "hats", "saw", "pluck", "kick", "noise"] {
            let mut open = empty();
            let (track, _) = gives(&mut open, Of::Sound(old), None);
            uses(&mut open, Of::Sound(new), track);
            assert_eq!(levels_on(&open, track), as_it_is, "{new} for {old}");
        }
        let mut open = empty();
        let (track, _) = gives(&mut open, Of::Sound("saw"), None);
        let saw = the(&open, track, "saw");
        turns(&mut open, saw, "set.level", (-30.0).into());
        let before = levels_on(&open, track);
        let number = uses(&mut open, Of::Sound(new), track);
        let (loudness, peak) = loud_and_peak(&mut open, track, pitch);
        println!("{new} for a saw at -30: {loudness:.1} LUFS, peak {peak:.1} dB");
        assert!(loudness <= most - 5.0, "{new} is {loudness} LUFS");
        assert!(peak <= most_peak - 5.0, "{new} peaks at {peak}");
        open.undo(number, ask()).unwrap();
        assert_eq!(levels_on(&open, track), before, "one undo");
    }
}

/// A Saw in a drum's place comes in low. That isn't taken for turned down by the drum that comes back.
#[test]
fn a_file_s_sound_and_a_saw_in_turns_don_t_end_quieter_each_time() {
    let mut open = empty();
    let (track, _) = gives(&mut open, Of::Sound("snare"), None);
    let as_it_is = levels_on(&open, track);
    for _ in 0..3 {
        uses(&mut open, Of::Sound("saw"), track);
        uses(&mut open, Of::Sound("snare"), track);
        assert_eq!(levels_on(&open, track), as_it_is);
    }
}

/// A Saw that dies away is quieter than its number says.
#[test]
fn a_saw_for_one_that_dies_away_is_about_as_loud() {
    let mut open = empty();
    let (track, _) = gives(&mut open, Of::Sound("saw"), None);
    let around = the(&open, track, "notes");
    turns(&mut open, around, "set.sustain", 0.0.into());
    turns(&mut open, around, "set.decay", 150.0.into());
    let was = measured(&mut open, track, 60, Ticks(960));
    uses(&mut open, Of::Sound("saw"), track);
    let now = measured(&mut open, track, 60, Ticks(960));
    let louder = now.loudness.unwrap() - was.loudness.unwrap();
    println!("saw for a saw that dies away: {louder:+.1} LU");
    assert!(louder.abs() <= 6.0, "{louder} LU louder");
}

/// Or a new sound in place of a silent one would be silent too, and look broken.
#[test]
fn what_cant_be_heard_doesnt_make_the_new_one_quiet() {
    for (setting, to) in [
        ("set.level", song::Value::from(-60.0)),
        ("on", false.into()),
    ] {
        let mut open = empty();
        let (track, _) = gives(&mut open, Of::Sound("saw"), None);
        let node = the(&open, track, "saw");
        turns(&mut open, node, setting, to);
        uses(&mut open, Of::Sound("tone"), track);
        let level = setting_of_level(&open, the(&open, track, "tone"));
        assert_eq!(level, levels::instead("tone"), "{setting}");
    }
}

/// A track with a quiet Tone. With `loud`, a loud Saw is beside it, in a rack that's off.
fn quiet_tone(loud: bool) -> (OpenSong, Id) {
    let mut open = empty();
    let (track, _) = gives(&mut open, Of::Sound("tone"), None);
    let tone = the(&open, track, "tone");
    turns(&mut open, tone, "set.level", (-30.0).into());
    if loud {
        does(&mut open, |draft| {
            let saw = link::add_node(draft, "saw", Where::In(track)).ok().unwrap();
            let around = draft.records().get(saw).unwrap().owner().unwrap();
            draft.step(Step::set(saw, "set.level", 0.0)).unwrap();
            let rack = draft.group(&[around], "Growl").unwrap();
            draft.switch_rack(rack, false).unwrap();
        });
    }
    (open, track)
}

/// Or the new one would begin much louder than what was heard.
#[test]
fn a_loud_sound_in_a_rack_that_is_off_does_not_make_the_new_one_loud() {
    for (new, pitch) in [("saw", 60), ("snare", 38)] {
        let (mut open, track) = quiet_tone(false);
        uses(&mut open, Of::Sound(new), track);
        let without = levels_on(&open, track);
        let (mut open, track) = quiet_tone(true);
        let (was, _) = loud_and_peak(&mut open, track, 60);
        uses(&mut open, Of::Sound(new), track);
        assert_eq!(levels_on(&open, track), without, "{new}");
        let (now, _) = loud_and_peak(&mut open, track, pitch);
        println!("{new}: {now:.1} LUFS, and {was:.1} before");
        assert!(now <= was + 3.0, "{new} is {now} LUFS, and {was} before");
    }
}

/// The new sound goes in that rack too. So it's no louder than the old one once the rack is on again.
#[test]
fn a_new_sound_in_a_rack_that_is_off_is_as_quiet_as_the_old_one_was() {
    for (new, pitch) in [("saw", 60), ("snare", 38)] {
        let (mut open, track) = quiet_tone(false);
        let (was, _) = loud_and_peak(&mut open, track, 60);
        let around = the(&open, track, "notes");
        let group = |draft: &mut SongDraft| {
            let rack = draft.group(&[around], "Growl").unwrap();
            draft.switch_rack(rack, false).unwrap();
            rack
        };
        let (rack, _) = does(&mut open, group);
        uses(&mut open, Of::Sound(new), track);
        let around = the(&open, track, "notes");
        let records = open.stage().song().records();
        assert_eq!(records.value(around, "rack"), Some(rack.into()));
        does(&mut open, |draft| draft.switch_rack(rack, true).unwrap());
        let (now, _) = loud_and_peak(&mut open, track, pitch);
        println!("{new}: {now:.1} LUFS with the rack on, and {was:.1} before");
        assert!(now <= was + 3.0, "{new} is {now} LUFS, and {was} before");
    }
}

/// The first change can end quieter, as a Pluck stops at its own level. After that it stays.
#[test]
fn changing_back_and_forth_doesnt_end_quieter_each_time() {
    let mut open = empty();
    let (track, _) = gives(&mut open, Of::Sound("saw"), None);
    let mut ends = vec![];
    for _ in 0..3 {
        for id in ["pluck", "saw"] {
            uses(&mut open, Of::Sound(id), track);
            ends.push(setting_of_level(&open, the(&open, track, id)));
        }
    }
    println!("{ends:?}");
    assert_eq!(ends[..2], ends[2..4]);
    assert_eq!(ends[..2], ends[4..]);
}

fn turns(open: &mut OpenSong, node: Id, field: &'static str, to: song::Value) {
    let step = Step::set(node, field, to);
    does(open, |draft| draft.step(step).unwrap());
}

fn setting_of_level(open: &OpenSong, node: Id) -> f64 {
    let level = setting(open, node, "level");
    level.and_then(|level| level.number()).expect("a level")
}

/// So a kick in place of the hi-hats doesn't hit on every one of their notes.
#[test]
fn a_drum_in_the_place_of_another_sound_plays_only_its_own_note() {
    let is_heard = |open: &mut OpenSong, track, pitch| {
        let peak = measured(open, track, pitch, Ticks(960)).peak;
        peak.is_some_and(|peak| peak > -60.0)
    };
    for sound in all_of(Sort::Drum) {
        let mut open = empty();
        let (track, _) = gives(&mut open, Of::Sound("saw"), None);
        uses(&mut open, Of::Sound(sound.id), track);
        let around = the(&open, track, "notes");
        let own = lines(&open, around, "set.note")[0].whole().unwrap();
        for pitch in [own - 1, own, own + 1, 60] {
            let heard = is_heard(&mut open, track, pitch);
            assert_eq!(heard, pitch == own, "{} at {pitch}", sound.id);
        }
        // Added, it plays them all.
        let bare = new_track(&mut open, "Bare");
        gives(&mut open, Of::Sound(sound.id), Some(bare));
        for pitch in [own, 60] {
            assert!(is_heard(&mut open, bare, pitch), "{} at {pitch}", sound.id);
        }
    }
}

/// The track with these pitches together, half a second long and as hard as can be, every second for so many `times`, and then
/// nothing for ten seconds.
fn plays(id: &str, pitches: &[i64], times: i64) -> Vec<[f32; 2]> {
    let second = 2 * 960;
    let mut open = empty();
    let (track, _) = gives(&mut open, Of::Sound(id), None);
    let note = |(time, pitch): (i64, &i64)| NewNote {
        at: Ticks(time * second),
        pitch: *pitch,
        len: Ticks(second / 2),
        vel: 127,
    };
    let notes = (0..times).flat_map(|time| pitches.iter().map(move |pitch| (time, pitch)));
    let clip = NewClip {
        name: "Hits".into(),
        repeats: Ticks(times * second),
        from: Ticks(0),
        notes: notes.map(note).collect(),
        curves: vec![],
        signature: None,
        to: ClipAt::Song {
            track,
            at: Ticks(0),
            long: None,
        },
    };
    does(&mut open, |draft| draft.put_clip(clip).unwrap());
    let render = open.to_hear(What::Bars {
        from: Ticks(0),
        to: Ticks((times + 10) * second),
        tracks: vec![track],
        only_these: false,
        launched: vec![],
        given: None,
    });
    let mut rendering = render.begin().unwrap();
    let mut sound = vec![];
    while let Some([_, track]) = rendering.next() {
        sound.extend_from_slice(track);
    }
    sound
}

fn peak(sound: &[[f32; 2]]) -> f64 {
    let most = sound
        .iter()
        .flatten()
        .fold(0.0f32, |most, x| most.max(x.abs()));
    20.0 * f64::from(most).log10()
}

#[test]
fn each_file_is_written_as_it_would_be_and_has_a_name_of_its_own() {
    let mut names: Vec<&str> = SOUNDS.iter().map(|sound| sound.name).collect();
    for ((id, text), sound) in SOUND_FILES.iter().zip(ready_sounds().iter()) {
        assert_eq!(sound.written(), *text, "sounds/{id}.jsonl");
        assert!(!names.contains(&&*sound.name), "two are {}", sound.name);
        names.push(&sound.name);
        let taken = SOUNDS.iter().any(|one| one.id == *id);
        assert!(!taken && kit::describe::find(id).is_none(), "{id} is taken");
    }
    assert!(!SOUND_FILES.is_empty());
}

#[test]
fn each_file_goes_where_a_plain_sound_goes() {
    for sound in ready_sounds().iter() {
        let of = Of::Sound(&sound.id);
        let mut open = empty();
        let (new, _) = gives(&mut open, of, None);
        let empty = new_track(&mut open, "Mine");
        new_node(&mut open, empty, "echo");
        let before = open.stage().song().records().clone();
        let (_, number) = gives(&mut open, of, Some(empty));
        assert_eq!(on(&open, empty).len(), on(&open, new).len() + 1);
        assert_eq!(refused(&mut open, empty).0, Why::InTheWay);
        open.undo(number, ask()).unwrap();
        assert!(*open.stage().song().records() == before);
        let (next, _) = gives(&mut open, of, None);
        let names = [new, next].map(|track| name(&open, track));
        assert_eq!(names, [sound.name.clone(), format!("{} 2", sound.name)]);
        let (why, _) = does(&mut open, |draft| {
            match add_sound(draft, ready_sounds(), of, Some(new)) {
                Err(NotAdded::Here(not)) => not.why,
                _ => panic!("it isn't refused"),
            }
        });
        assert_eq!(why, Why::InTheWay);
    }
}

/// How loud each is isn't judged: that's printed beside the plain ones', for whoever listens.
#[test]
fn each_file_is_heard_ends_and_isnt_loud_at_the_first_press() {
    for (id, pitch) in [("kick", 36), ("noise", 38), ("saw", 60)] {
        let heard = hears(id, pitch);
        println!("{id}: {:?} LUFS, peak {:?} dB", heard.loudness, heard.peak);
    }
    for sound in ready_sounds().iter() {
        let id = &*sound.id;
        let keys = keys(sound);
        assert!(!keys.is_empty(), "{id} has no rows");
        let is_drum = sound.sort == SoundSort::Drum;
        for key in keys {
            let heard = hears(id, key);
            println!(
                "{id} {key}: {:?} LUFS, peak {:?} dB",
                heard.loudness, heard.peak
            );
            // Every hit of noise is another one.
            let (times, most) = if is_drum { (64, -6.0) } else { (1, -13.0) };
            let sound = plays(id, &[key], times);
            let loudest = peak(&sound);
            println!("{id} {key}: {loudest:.1} dB at the loudest of {times}");
            assert!(loudest > -40.0, "{id} {key} isn't heard");
            assert!(loudest <= most, "{id} {key} peaks at {loudest}");
            let end = peak(&sound[sound.len() - RATE as usize / 10..]);
            assert!(end < -80.0, "{id} {key} never ends: {end}");
        }
        if !is_drum {
            let sound = plays(id, &[60, 64, 67], 1);
            assert!(peak(&sound) > -40.0, "a chord of {id} isn't heard");
            let end = peak(&sound[sound.len() - RATE as usize / 10..]);
            assert!(end < -80.0, "a chord of {id} never ends: {end}");
        }
    }
}

/// A short note, and eight beats, so that what goes round again in an effect has time to pile up.
#[test]
fn no_effect_makes_a_saw_much_louder() {
    for long in [Ticks(960), Ticks(960 * 8)] {
        for pitch in [36, 60, 84] {
            let mut open = empty();
            let (track, _) = gives(&mut open, Of::Sound("saw"), None);
            let dry = measured(&mut open, track, pitch, long);
            for sound in all_of(Sort::Effect) {
                let (_, number) = gives(&mut open, Of::Sound(sound.id), Some(track));
                let wet = measured(&mut open, track, pitch, long);
                open.undo(number, ask()).unwrap();
                let peak = wet.peak.unwrap() - dry.peak.unwrap();
                let loudness = wet.loudness.unwrap() - dry.loudness.unwrap();
                println!(
                    "{} at {pitch} for {}: peak {peak:+.1} dB, {loudness:+.1} LU",
                    sound.id, long.0
                );
                assert!(peak <= 6.0, "{} peaks {peak} dB higher", sound.id);
                assert!(loudness <= 6.0, "{} is {loudness} LU louder", sound.id);
            }
        }
    }
}

/// What a window can add by hand, by what a node has in `is`.
fn by_hand() -> Vec<String> {
    let list = link::node_list(&translator::nodes(), &[]);
    let list: Json = serde_json::from_slice(&list).expect("it's JSON");
    let nodes = list["nodes"].as_array().expect("it's a list").iter();
    let nodes = nodes.filter(|node| node.get("add").is_some());
    nodes
        .map(|node| node["id"].as_str().unwrap().into())
        .collect()
}

/// Adds it, if it can be there. Gives the change's number.
fn adds(open: &mut OpenSong, is: &str, place: Where) -> Option<u64> {
    let (made, steps) = open.make_steps(|song| {
        let mut draft = song.draft();
        let made = link::add_node(&mut draft, is, place).is_ok();
        (made, draft.done().0)
    });
    // Some are only refused once the edit is looked at as a whole, such as an Echo in a Notes box.
    let asked = made.then(|| open.edit(steps, ask()).ok())??;
    asked.map(|asked| asked.number)
}

#[test]
fn what_is_added_by_hand_is_not_much_louder_than_the_saw_was_and_is_undone_in_one() {
    let all = by_hand();
    for is in [
        "saw", "tone", "noise", "filter", "echo", "envelope", "lfo", "notes",
    ] {
        assert!(all.iter().any(|one| one == is), "{is} can't be added");
    }
    for is in ["sampler", "grains"] {
        assert!(all.iter().any(|one| one == is), "{is} can't be added");
    }
    for is in ["feed", "macro", "in", "out", "mute"] {
        assert!(all.iter().all(|one| one != is), "{is} can be added");
    }
    let saw = || {
        let mut open = empty();
        let (track, _) = gives(&mut open, Of::Sound("saw"), None);
        (open, track)
    };
    let long = [Ticks(240), Ticks(4 * 960)];
    let levels = |open: &mut OpenSong, track| {
        long.map(|long| {
            let heard = measured(open, track, 60, long);
            // One that lets nothing through, such as a Multiply by nothing, has neither.
            let none = f64::NEG_INFINITY;
            (heard.peak.unwrap_or(none), heard.loudness.unwrap_or(none))
        })
    };
    let (mut open, track) = saw();
    let was = levels(&mut open, track);
    let mut too_loud = vec![];
    for is in &all {
        let mut goes = 0;
        for in_the_box in [true, false] {
            let (mut open, track) = saw();
            let holder = if in_the_box {
                the(&open, track, "notes")
            } else {
                track
            };
            let before = open.stage().song().records().clone();
            let Some(number) = adds(&mut open, is, Where::In(holder)) else {
                assert!(*open.stage().song().records() == before, "{is}");
                continue;
            };
            goes += 1;
            let now = levels(&mut open, track);
            for ((note, was), now) in ["short", "long"].iter().zip(was).zip(now) {
                let (peak, loudness) = (now.0 - was.0, now.1 - was.1);
                println!(
                    "{is} in the box {in_the_box}, {note}: {peak:+.1} dB peak, {loudness:+.1} LU"
                );
                if peak > 6.0 || loudness > 6.0 {
                    too_loud.push(format!(
                        "{is} in the box {in_the_box}, {note}: {peak:.1}, {loudness:.1}"
                    ));
                }
            }
            open.undo(number, ask()).unwrap();
            assert!(*open.stage().song().records() == before, "{is}");
        }
        assert!(goes > 0, "{is} can go nowhere");
    }
    assert!(too_loud.is_empty(), "{too_loud:#?}");
}

#[test]
fn a_sampler_and_grains_added_by_hand_are_silent_until_they_have_a_recording() {
    for is in ["sampler", "grains"] {
        let mut open = empty();
        let track = new_track(&mut open, "Vox");
        let rain = AddSample {
            name: "Rain".into(),
            of: Recording {
                file: "rain.wav".into(),
                rate: i64::from(RATE),
                frames: i64::from(RATE),
                channels: 2,
                source: None,
            },
            root: None,
            beats: None,
            loops: None,
        };
        let rain = does(&mut open, |draft| draft.add_sample(rain).unwrap()).0;
        open.loaded(vec![("rain.wav", RATE, vec![[0.25; 2]; RATE as usize])]);
        assert!(adds(&mut open, is, Where::In(track)).is_some(), "{is}");
        let node = the(&open, track, is);
        let peak = |open: &mut OpenSong| measured(open, track, 60, Ticks(960)).peak;
        assert_eq!(peak(&mut open), None, "{is} with none chosen");
        // What the window's menu asks for.
        let chosen = does(&mut open, |draft| {
            let step = match is {
                "grains" => Step::set(node, "set.sample", rain),
                _ => {
                    let line = draft.new_id(Kind::Entry);
                    let fields: [(&str, song::Value); 4] = [
                        ("in", node.into()),
                        ("list", "samples".into()),
                        ("order", 1.0.into()),
                        ("set.sample", rain.into()),
                    ];
                    Step::make(line, fields)
                }
            };
            draft.step(step).unwrap();
        })
        .1;
        assert!(peak(&mut open).is_some_and(|peak| peak < 0.0), "{is}");
        open.undo(chosen, ask()).unwrap();
        assert_eq!(peak(&mut open), None, "{is} after Undo");
    }
}

/// It never ends by itself, so it comes in a Notes box, also where the track has nothing else.
#[test]
fn noise_on_an_empty_track_is_heard_only_while_a_note_plays() {
    let second = 2 * 960;
    let mut open = empty();
    let track = new_track(&mut open, "Hiss");
    assert!(adds(&mut open, "noise", Where::In(track)).is_some());
    let around = the(&open, track, "notes");
    assert_eq!(name(&open, around), "Notes");
    let noise = the(&open, track, "noise");
    assert_eq!(setting(&open, noise, "level"), Some((-19.0).into()));
    let clip = NewClip {
        name: "Hit".into(),
        repeats: Ticks(4 * second),
        from: Ticks(0),
        notes: vec![NewNote {
            at: Ticks(second),
            pitch: 60,
            len: Ticks(second / 2),
            vel: 127,
        }],
        curves: vec![],
        signature: None,
        to: ClipAt::Song {
            track,
            at: Ticks(0),
            long: None,
        },
    };
    does(&mut open, |draft| draft.put_clip(clip).unwrap());
    let render = open.to_hear(What::Bars {
        from: Ticks(0),
        to: Ticks(4 * second),
        tracks: vec![track],
        only_these: false,
        launched: vec![],
        given: None,
    });
    let mut rendering = render.begin().unwrap();
    let mut sound = vec![];
    while let Some([_, track]) = rendering.next() {
        sound.extend_from_slice(track);
    }
    let at = |seconds: f64| (seconds * f64::from(RATE)) as usize;
    assert!(peak(&sound[..at(0.99)]) < -90.0, "before the note");
    assert!(peak(&sound[at(1.1)..at(1.4)]) > -40.0, "during the note");
    assert!(peak(&sound[at(3.0)..]) < -90.0, "after the note");
}

/// One node added by hand to a new track, in a Notes box if it's a source.
fn added_by_hand(open: &mut OpenSong, is: &str) -> (Id, Id) {
    let track = new_track(open, is);
    let add = |draft: &mut SongDraft| link::add_node(draft, is, Where::In(track)).ok();
    (track, does(open, add).0.expect("it's added"))
}

fn swaps(open: &mut OpenSong, node: Id, is: &str) -> u64 {
    let swap = |draft: &mut SongDraft| link::swap_node(draft, node, is).is_ok();
    let (done, number) = does(open, swap);
    assert!(done, "it's swapped for {is}");
    number
}

/// The peak of one added by hand, at its level in the list.
fn peaks_by_itself(sound: &link::Sound) -> f64 {
    let mut open = empty();
    let (track, node) = added_by_hand(&mut open, sound.id);
    let level = match sound.id {
        "saw" => levels::SAW,
        "tone" => levels::TONE,
        "fm" => levels::FM,
        "pluck" => levels::PLUCK,
        "kick" => levels::KICK,
        "metal_noise" => levels::METAL_NOISE,
        _ => levels::NOISE,
    };
    let set = song::Step::set(node, "set.level", level);
    does(&mut open, |draft| draft.step(set).unwrap());
    measured(&mut open, track, 60, Ticks(960)).peak.unwrap()
}

/// Each begins at a level of its own, so one that kept the number could be 11 dB louder than what was there. And it
/// doesn't end quieter each time it's changed back and forth.
#[test]
fn a_source_put_in_the_place_of_another_is_never_much_louder() {
    let mut wrong = vec![];
    for new in makes_sound() {
        let most = peaks_by_itself(new);
        for old in makes_sound().filter(|old| old.id != new.id) {
            let mut open = empty();
            let (track, node) = added_by_hand(&mut open, old.id);
            let was = measured(&mut open, track, 60, Ticks(960)).loudness.unwrap();
            swaps(&mut open, node, new.id);
            let heard = measured(&mut open, track, 60, Ticks(960));
            let louder = heard.loudness.unwrap() - was;
            let higher = heard.peak.unwrap() - most;
            println!(
                "{} for {}: {louder:+.1} LU, peak {higher:+.1} dB",
                new.id, old.id
            );
            // Every hit of noise is another one.
            if louder > 6.0 || higher > 1.0 {
                wrong.push(format!(
                    "{} for {}: {louder:+.1} LU, peak {higher:+.1} dB",
                    new.id, old.id
                ));
            }
            let mut back_and_forth = [0.0; 3];
            for level in &mut back_and_forth {
                swaps(&mut open, node, old.id);
                swaps(&mut open, node, new.id);
                *level = setting(&open, node, "level")
                    .and_then(|level| level.number())
                    .unwrap();
            }
            let [first, second, third] = back_and_forth;
            if (second - first).abs() > 0.001 || (third - first).abs() > 0.001 {
                wrong.push(format!(
                    "{} for {} goes on moving: {back_and_forth:?}",
                    new.id, old.id
                ));
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn a_sampler_put_in_the_place_of_another_begins_as_one_added_by_hand() {
    let mut open = empty();
    let (_, node) = added_by_hand(&mut open, "pluck");
    swaps(&mut open, node, "sampler");
    assert_eq!(
        setting(&open, node, "level"),
        Some(levels::RECORDING.into())
    );
}

/// A line of an envelope or a curve on the level is kept, and the curve moves as far as the level does.
#[test]
fn what_moves_the_level_stays_and_its_curve_moves_with_it() {
    let mut open = empty();
    let (track, saw) = added_by_hand(&mut open, "saw");
    let around = the(&open, track, "notes");
    let add = |draft: &mut SongDraft| link::add_node(draft, "envelope", Where::In(around)).ok();
    let envelope = does(&mut open, add).0.expect("it's added");
    let (curve, _) = does(&mut open, |draft| {
        let cable = draft.new_id(Kind::Cable);
        let fields = [
            ("from", envelope.into()),
            ("to", saw.into()),
            ("into", "level".into()),
            ("amount", 3.0.into()),
        ];
        draft.step(song::Step::make(cable, fields)).unwrap();
        let of = song::CurveOf {
            node: saw,
            setting: "level".into(),
            clip: None,
        };
        let points = vec![song::Timed {
            at: Ticks(0),
            value: (-20.0).into(),
            line: false,
        }];
        let put = song::PutPoints {
            of,
            points,
            jump: false,
        };
        draft.put_points(put).unwrap().unwrap()
    });
    swaps(&mut open, saw, "pluck");
    // The saw was at its level by hand, -15 dB, and a Pluck stops at its own.
    let by = levels::PLUCK - -15.0;
    let records = open.stage().song().records();
    let point = records.naming_of(curve, Kind::Point).next().unwrap();
    let value = records
        .value(point, "value")
        .and_then(|value| value.number());
    assert_eq!(value, Some(-20.0 + by));
    assert_eq!(records.naming_of(saw, Kind::Cable).count(), 2);
    assert_eq!(name(&open, saw), "Pluck");
}

/// A Drive has no Cutoff, so it goes, with what moved it. One undo brings the filter back as it was.
#[test]
fn what_the_new_one_has_no_place_for_goes_and_one_undo_brings_it_back() {
    let mut open = empty();
    let (track, _) = gives(&mut open, Of::Sound("saw"), None);
    let around = the(&open, track, "notes");
    let add = |draft: &mut SongDraft, is, place| link::add_node(draft, is, place).ok().unwrap();
    let filter = does(&mut open, |draft| add(draft, "filter", Where::In(track))).0;
    let envelope = does(&mut open, |draft| add(draft, "envelope", Where::In(around))).0;
    does(&mut open, |draft| {
        draft.step(song::Step::set(filter, "set.cutoff", 500.0))?;
        let cable = draft.new_id(Kind::Cable);
        let fields = [
            ("from", envelope.into()),
            ("to", filter.into()),
            ("into", "cutoff".into()),
            ("amount", 24.0.into()),
        ];
        draft.step(song::Step::make(cable, fields))
    })
    .0
    .unwrap();
    let before = open.stage().song().records().clone();
    let number = swaps(&mut open, filter, "drive");
    assert_eq!(name(&open, filter), "Drive");
    assert_eq!(setting(&open, filter, "cutoff"), None);
    let records = open.stage().song().records();
    assert_eq!(records.naming_of(envelope, Kind::Cable).count(), 0);
    open.undo(number, ask()).unwrap();
    assert!(*open.stage().song().records() == before);
}

/// Moves it as a window does, which has to work. Gives by how many dB its sources are lower.
fn moves(open: &mut OpenSong, node: Id, to: Id) -> (f64, u64) {
    let moves = |draft: &mut SongDraft| stage::move_node(draft, node, Where::In(to), None);
    let (came, number) = does(open, moves);
    (came.expect("it can go there").lower, number)
}

/// Beside another source a new saw begins at -15 dB, so one that comes in its box is at most that loud: by its number, by its
/// curves, and by what lifts it. Heard as well: the track is no louder than with a new saw in place of this one.
#[test]
fn a_box_that_comes_beside_a_source_is_no_louder_than_a_new_one() {
    let level = |open: &OpenSong, node| setting(open, node, "level").and_then(|x| x.number());
    let mut open = empty();
    let (pads, tone) = added_by_hand(&mut open, "tone");
    // Silent, so that only the saw is measured. How the two waves happen to meet makes it louder or quieter too.
    does(&mut open, |draft| {
        draft.step(Step::set(tone, "set.level", -60.0)).unwrap()
    });
    let add = |draft: &mut SongDraft| link::add_node(draft, "saw", Where::In(pads)).ok();
    let (_, number) = does(&mut open, add);
    let most = measured(&mut open, pads, 60, Ticks(960)).loudness.unwrap();
    open.undo(number, ask()).unwrap();

    let (bass, saw) = added_by_hand(&mut open, "saw");
    let around = the(&open, bass, "notes");
    let hiss = does(&mut open, |draft| {
        draft.step(Step::set(saw, "set.level", 0.0)).unwrap();
        let hiss = link::add_node(draft, "noise", Where::In(around)).ok();
        let hiss = hiss.expect("it's added");
        draft.step(Step::set(hiss, "set.level", -30.0)).unwrap();
        // It changes nothing. But with an effect after the box, nobody knows how loud it was heard.
        let after = link::add_node(draft, "eq", Where::In(bass)).ok();
        after.expect("it's added");
        hiss
    });
    let hiss = hiss.0;
    let before = open.stage().song().records().clone();
    let (lower, number) = moves(&mut open, around, pads);
    assert_eq!((lower, level(&open, saw)), (15.0, Some(levels::SAW_BESIDE)));
    assert_eq!(
        level(&open, hiss),
        Some(-45.0),
        "it stays as far below the saw"
    );
    let heard = measured(&mut open, pads, 60, Ticks(960)).loudness.unwrap();
    println!("{heard} LUFS, and {most} with a new one");
    assert!(
        heard <= most + 0.1,
        "{heard} LUFS, and {most} with a new one"
    );
    open.undo(number, ask()).unwrap();
    assert!(*open.stage().song().records() == before);

    // A quiet one stays as it is, and so does any on a track that has no source.
    let free = new_track(&mut open, "Free");
    let (lower, number) = moves(&mut open, around, free);
    assert_eq!((lower, level(&open, saw)), (0.0, Some(0.0)));
    open.undo(number, ask()).unwrap();
    does(&mut open, |draft| {
        draft.step(Step::set(saw, "set.level", -40.0)).unwrap()
    });
    let (lower, number) = moves(&mut open, around, pads);
    assert_eq!((lower, level(&open, saw)), (0.0, Some(-40.0)));
    open.undo(number, ask()).unwrap();

    // Off by its number, but an LFO lifts it to 0 dB, with either sign. So can a Touch that follows the pitch, on low notes. Then a
    // curve does, and then a Level after it.
    for (is, amount) in [("lfo", 60.0), ("lfo", -60.0), ("touch", -60.0)] {
        let (cable, made) = does(&mut open, |draft| {
            draft.step(Step::set(saw, "set.level", -60.0)).unwrap();
            let control = link::add_node(draft, is, Where::In(around)).ok().unwrap();
            let cable = draft.new_id(Kind::Cable);
            let ends = [("from", control.into()), ("to", saw.into())];
            let how = [("into", "level".into()), ("amount", amount.into())];
            draft
                .step(Step::make(cable, ends.into_iter().chain(how)))
                .unwrap();
            cable
        });
        let (lower, number) = moves(&mut open, around, pads);
        let records = open.stage().song().records();
        let left = records.value(cable, "amount").and_then(|x| x.number());
        assert_eq!((lower, left), (15.0, Some(amount * 0.75)));
        open.undo(number, ask()).unwrap();
        open.undo(made, ask()).unwrap();
    }
    let (curve, made) = does(&mut open, |draft| {
        let points = vec![song::Timed {
            at: Ticks(0),
            value: (-5.0).into(),
            line: false,
        }];
        let of = song::CurveOf {
            node: saw,
            setting: "level".into(),
            clip: None,
        };
        draft
            .put_points(song::PutPoints {
                of,
                points,
                jump: false,
            })
            .unwrap()
            .unwrap()
    });
    let (lower, number) = moves(&mut open, around, pads);
    let records = open.stage().song().records();
    let point = records.naming_of(curve, Kind::Point).next().unwrap();
    assert_eq!(
        (lower, records.value(point, "value")),
        (10.0, Some((-15.0).into()))
    );
    open.undo(number, ask()).unwrap();
    open.undo(made, ask()).unwrap();
    does(&mut open, |draft| {
        draft.step(Step::set(saw, "set.level", -15.0)).unwrap();
        let louder = link::add_node(draft, "level", Where::In(around))
            .ok()
            .unwrap();
        draft.step(Step::set(louder, "set.level", 6.0)).unwrap();
    });
    assert_eq!(moves(&mut open, around, pads).0, 6.0);
    // The name it had is taken there, and in a window that's no reason to refuse it.
    assert_eq!(name(&open, around), "Notes 2");
}

/// Its noise is far above where one begins that's added by hand, and a filter after it takes most of that away.
#[test]
fn a_clap_moved_between_plain_tracks_is_as_loud_as_it_was() {
    for (louder, by) in [(0.0, 0.0), (-10.0, 0.0), (4.0, 4.0)] {
        let mut open = empty();
        let (claps, _) = gives(&mut open, Of::Sound("clap"), None);
        let clap = the(&open, claps, "notes");
        let was = measured(&mut open, claps, 39, Ticks(960)).peak.unwrap();
        let (pads, saw) = added_by_hand(&mut open, "saw");
        let level = own(&open, pads, Part::Level);
        does(&mut open, |draft| {
            // Silent, so that only the clap is measured.
            draft.step(Step::set(saw, "set.level", -60.0)).unwrap();
            draft.step(Step::set(level, "set.level", louder)).unwrap();
        });
        let before = open.stage().song().records().clone();
        let (lower, number) = moves(&mut open, clap, pads);
        assert_eq!(lower, by, "to a track at {louder} dB");
        let heard = measured(&mut open, pads, 39, Ticks(960)).peak.unwrap();
        println!("to a track at {louder} dB: its peak is {heard:.2} dB, and {was:.2} before");
        // Its hands are off until an envelope lifts them. With less lift a tail goes down by less than the top, and noise can peak a
        // moment after the top.
        let wanted = was + louder - by;
        assert!((heard - wanted).abs() < 0.5, "{heard} dB, not {wanted}");
        open.undo(number, ask()).unwrap();
        assert!(*open.stage().song().records() == before);
    }
}

/// A rack comes in as its Notes box would by itself. With an effect in it nobody knows how loud the box was heard, so it's as
/// a new one, and its other sources go down by as much. A copy on another track always is.
#[test]
fn a_rack_that_comes_beside_a_source_is_no_louder_than_its_box_would_be() {
    let mut open = empty();
    let (pads, tone) = added_by_hand(&mut open, "tone");
    let (bass, saw) = added_by_hand(&mut open, "saw");
    let around = the(&open, bass, "notes");
    let rack = does(&mut open, |draft| {
        // Silent, so that only the saw is measured.
        draft.step(Step::set(tone, "set.level", -60.0)).unwrap();
        draft.step(Step::set(saw, "set.level", 0.0)).unwrap();
        draft.group(&[around], "Growl").unwrap()
    });
    let rack = rack.0;
    let loud = |open: &mut OpenSong| measured(open, pads, 60, Ticks(960)).loudness.unwrap();
    let was = measured(&mut open, bass, 60, Ticks(960)).loudness.unwrap();
    let before = open.stage().song().records().clone();
    let to = Where::In(pads);

    // Between two plain tracks it's as loud as it was.
    let (came, number) = does(&mut open, |draft| {
        stage::move_rack(draft, rack, to).unwrap()
    });
    let names: Vec<&str> = came.renamed.iter().map(|(_, was)| &**was).collect();
    assert_eq!((came.lower, names), (0.0, vec!["Notes"]));
    let heard = loud(&mut open);
    println!("{heard} LUFS, and {was} before");
    assert!((heard - was).abs() < 0.1, "{heard} LUFS, not {was}");
    open.undo(number, ask()).unwrap();
    assert!(*open.stage().song().records() == before);

    let copy = |draft: &mut SongDraft| stage::copy_rack(draft, rack, to, None).unwrap();
    let ((copy, came), number) = does(&mut open, copy);
    assert_eq!((came.lower, name(&open, copy)), (15.0, "Growl".into()));
    let new = loud(&mut open);
    println!("{new} LUFS for a copy");
    assert!(new < was - 14.0, "{new} LUFS, and {was} before");
    open.undo(number, ask()).unwrap();

    // Beside it in the rack is another box, and what holds that one back stays behind.
    let (_, made) = does(&mut open, |draft| {
        let other = link::add_node(draft, "saw", Where::In(bass)).ok().unwrap();
        let its_box = draft.records().get(other).unwrap().owner().unwrap();
        let level = link::add_node(draft, "level", Where::After(its_box)).ok();
        let steps = [
            Step::set(level.unwrap(), "set.level", -40.0),
            Step::set(other, "set.level", 0.0),
            Step::set(its_box, "rack", rack),
        ];
        for step in steps {
            draft.step(step).unwrap();
        }
    });
    let (came, number) = does(&mut open, |draft| {
        stage::move_rack(draft, rack, to).unwrap()
    });
    assert_eq!(came.lower, 15.0);
    open.undo(number, ask()).unwrap();
    open.undo(made, ask()).unwrap();

    does(&mut open, |draft| {
        let level = link::add_node(draft, "level", Where::In(rack)).ok();
        let level = level.expect("it's added");
        draft.step(Step::set(level, "set.level", 6.0)).unwrap();
    });
    let (came, _) = does(&mut open, |draft| {
        stage::move_rack(draft, rack, to).unwrap()
    });
    assert_eq!(came.lower, 21.0);
    let heard = loud(&mut open);
    println!("{heard} LUFS with a Level at +6 dB after it");
    assert!(heard <= new + 0.1, "{heard} LUFS, and {new} for a new one");
}

fn own(open: &OpenSong, track: Id, part: Part) -> Id {
    let own = open.stage().song().records().own_node(track, part);
    own.expect("every track has it")
}

/// A saw at 0 dB comes in 15 dB lower beside a source, if nobody knows how loud it was. Between two plain tracks it's lower by how
/// far the highest of the new track's level is above the lowest of the old one's.
#[test]
fn a_moved_box_is_turned_down_by_all_that_can_make_it_louder() {
    let mut open = empty();
    let (pads, _) = added_by_hand(&mut open, "tone");
    let (bass, saw) = added_by_hand(&mut open, "saw");
    let around = the(&open, bass, "notes");
    does(&mut open, |draft| {
        draft.step(Step::set(saw, "set.level", 0.0)).unwrap()
    });
    let (old, new) = (own(&open, bass, Part::Level), own(&open, pads, Part::Level));
    let mute = own(&open, bass, Part::Mute);
    let set = |draft: &mut SongDraft, node, field: &'static str, to: song::Value| {
        draft.step(Step::set(node, field, to)).unwrap();
    };
    let add = |draft: &mut SongDraft, is: &str, to| {
        link::add_node(draft, is, Where::In(to)).ok().unwrap()
    };
    // A control in there, that moves this setting.
    let moved = |draft: &mut SongDraft, is: &str, to, (node, into): (Id, &str), amount: f64| {
        let control = AddNode {
            place: Where::In(to),
            is: is.into(),
            name: is.into(),
            box_name: String::new(),
            set: vec![],
        };
        let control = draft.add_node(control).unwrap().node;
        let cable = draft.new_id(Kind::Cable);
        let ends = [("from", control.into()), ("to", node.into())];
        let how = [("into", into.into()), ("amount", amount.into())];
        let made = Step::make(cable, ends.into_iter().chain(how));
        draft.step(made).unwrap();
    };
    let curve = |draft: &mut SongDraft, node, values: [f64; 2]| {
        let points = values.iter().zip([0, 960]).map(|(value, at)| song::Timed {
            at: Ticks(at),
            value: (*value).into(),
            line: true,
        });
        let of = song::CurveOf {
            node,
            setting: "level".into(),
            clip: None,
        };
        let points = points.collect();
        let put = song::PutPoints {
            of,
            points,
            jump: false,
        };
        draft.put_points(put).unwrap().unwrap();
    };
    type SetUp<'a> = &'a dyn Fn(&mut SongDraft);
    let all: [(&str, f64, SetUp); 23] = [
        ("both at 0 dB", 0.0, &|_| {}),
        ("the new one is higher", 3.0, &|d| {
            set(d, new, "set.level", 3.0.into())
        }),
        ("the old one is lower", 4.0, &|d| {
            set(d, old, "set.level", (-4.0).into())
        }),
        ("the old one is higher", 0.0, &|d| {
            set(d, old, "set.level", 6.0.into())
        }),
        ("a curve on the new one", 4.0, &|d| {
            curve(d, new, [-20.0, 4.0])
        }),
        ("a curve on the old one", 7.0, &|d| {
            curve(d, old, [-7.0, 0.0])
        }),
        ("a macro lifts the new one", 2.0, &|d| {
            moved(d, "macro", pads, (new, "level"), 2.0)
        }),
        ("a macro lowers the old one", 4.0, &|d| {
            moved(d, "macro", bass, (old, "level"), -4.0)
        }),
        ("an LFO on the old one", 5.0, &|d| {
            moved(d, "lfo", bass, (old, "level"), 5.0)
        }),
        ("an LFO on the new one", 5.0, &|d| {
            moved(d, "lfo", pads, (new, "level"), -5.0)
        }),
        ("a Touch in the box on the old one", 6.0, &|d| {
            moved(d, "touch", around, (old, "level"), 6.0)
        }),
        (
            "what's past the top of the saw's level goes first",
            9.0,
            &|d| {
                moved(d, "envelope", around, (saw, "level"), 12.0);
                set(d, new, "set.level", 3.0.into());
            },
        ),
        ("off until something lifts it", 0.0, &|d| {
            set(d, saw, "set.level", (-60.0).into());
            moved(d, "envelope", around, (saw, "level"), 60.0);
        }),
        (
            "off until something lifts it, and it has to go down",
            1.0,
            &|d| {
                set(d, saw, "set.level", (-60.0).into());
                moved(d, "envelope", around, (saw, "level"), 60.0);
                set(d, new, "set.level", 1.0.into());
            },
        ),
        // It goes into an effect on the new track.
        ("an effect on the new one", 15.0, &|d| {
            add(d, "eq", pads);
        }),
        ("a send on the new one", 15.0, &|d| {
            let room = song::AddTrack {
                name: "Room".into(),
                ..song::AddTrack::default()
            };
            let to = d.add_track(room).unwrap();
            let send = AddSend {
                from: pads,
                to,
                level: None,
                tap: None,
                name: "Send".into(),
            };
            d.send(send).unwrap();
        }),
        ("another pan", 15.0, &|d| {
            set(d, old, "set.pan", (-100.0).into())
        }),
        ("the old one is muted", 15.0, &|d| {
            set(d, mute, "set.mute", true.into())
        }),
        ("an LFO that stays behind", 15.0, &|d| {
            moved(d, "lfo", bass, (around, "sustain"), -50.0)
        }),
        ("a sound moves the new one", 15.0, &|d| {
            let other = song::AddTrack {
                name: "Other".into(),
                ..song::AddTrack::default()
            };
            let from = d.add_track(other).unwrap();
            let cable = d.new_id(Kind::Cable);
            let ends = [("from", from.into()), ("to", new.into())];
            let how = [
                ("tap", "raw".into()),
                ("into", "level".into()),
                ("amount", 1.0.into()),
            ];
            let made = Step::make(cable, ends.into_iter().chain(how));
            d.step(made).unwrap();
        }),
        ("a Drive in the box", 0.0, &|d| {
            add(d, "drive", around);
        }),
        ("a Drive in the box, and it has to go down", 15.0, &|d| {
            add(d, "drive", around);
            set(d, new, "set.level", 1.0.into());
        }),
        ("a Filter in the box, and it has to go down", 1.0, &|d| {
            add(d, "filter", around);
            set(d, new, "set.level", 1.0.into());
        }),
    ];
    let before = open.stage().song().records().clone();
    let mut wrong = vec![];
    for (what, lower, set_up) in all {
        let (_, made) = does(&mut open, |draft| set_up(draft));
        let (by, number) = moves(&mut open, around, pads);
        let level = setting_of_level(&open, saw);
        // One that's off stays there.
        if by != lower || level != -60.0 && level != -lower {
            wrong.push(format!("{what}: {by} dB lower and at {level}, not {lower}"));
        }
        open.undo(number, ask()).unwrap();
        if made > 0 {
            open.undo(made, ask()).unwrap();
        }
        assert!(*open.stage().song().records() == before, "{what}");
    }
    assert_eq!(wrong, Vec::<String>::new());

    // Nobody has heard it at the level that the same edit gave its old track.
    does(&mut open, |draft| set(draft, new, "set.level", 6.0.into()));
    let (lower, _) = does(&mut open, |draft| {
        set(draft, old, "set.level", 6.0.into());
        let came = stage::move_node(draft, around, Where::In(pads), None);
        came.expect("it can go there").lower
    });
    assert_eq!(lower, 15.0);
}

/// Adds a control there that moves this setting. Gives the control and its cable.
fn moved_by(
    draft: &mut SongDraft,
    (is, place, set): (&str, Where, &[(&str, f64)]),
    (node, into): (Id, &str),
    amount: f64,
) -> (Id, Id) {
    let control = AddNode {
        place,
        is: is.into(),
        name: is.into(),
        box_name: String::new(),
        set: set
            .iter()
            .map(|(name, to)| ((*name).into(), (*to).into()))
            .collect(),
    };
    let control = draft.add_node(control).unwrap().node;
    let cable = draft.new_id(Kind::Cable);
    let ends = [("from", control.into()), ("to", node.into())];
    let how = [("into", into.into()), ("amount", amount.into())];
    let made = Step::make(cable, ends.into_iter().chain(how));
    draft.step(made).unwrap();
    (control, cable)
}

/// Its level is off, and an envelope lifts it to this.
fn lifted_to(open: &mut OpenSong, track: Id, node: Id, level: f64) -> Id {
    let around = the(open, track, "notes");
    does(open, |draft| {
        draft.step(Step::set(node, "set.level", -60.0)).unwrap();
        let envelope = ("envelope", Where::In(around), &[("sustain", 100.0)][..]);
        moved_by(draft, envelope, (node, "level"), level + 60.0).1
    })
    .0
}

/// "Change to…" can't turn down a level that's off already, so the lift gets smaller. One undo brings it back.
#[test]
fn one_that_only_a_cable_lifts_is_no_louder_as_another() {
    let pairs = [
        ("pluck", "saw"),
        ("metal_noise", "noise"),
        ("metal_noise", "kick"),
        ("kick", "saw"),
        ("saw", "pluck"),
        ("noise", "metal_noise"),
    ];
    for (old, new) in pairs {
        let mut open = empty();
        let (track, node) = added_by_hand(&mut open, old);
        let level = setting_of_level(&open, node);
        lifted_to(&mut open, track, node, level);
        let before = open.stage().song().records().clone();
        let (was, _) = loud_and_peak(&mut open, track, 60);
        let number = swaps(&mut open, node, new);
        let (now, _) = loud_and_peak(&mut open, track, 60);
        println!("{new} for {old}: {:+.1} LU", now - was);
        assert!(
            (now - was).abs() <= 6.0,
            "{new} for {old}: {was}, then {now}"
        );
        let ends = levels_on(&open, track);
        let mut numbers = vec![number];
        for is in [old, new, old, new] {
            numbers.push(swaps(&mut open, node, is));
            if is == old {
                let (back, _) = loud_and_peak(&mut open, track, 60);
                assert!((back - was).abs() < 1.0, "{old} again: {was}, then {back}");
            }
        }
        let (again, _) = loud_and_peak(&mut open, track, 60);
        let more = levels_on(&open, track);
        assert!(
            (again - now).abs() < 1.0,
            "{new} for {old}: {ends:?}, then {more:?}"
        );
        for number in numbers.into_iter().rev() {
            open.undo(number, ask()).unwrap();
        }
        assert!(*open.stage().song().records() == before, "{new} for {old}");
    }
}

/// A Level or a Drive in the old box that was turned down goes with it.
#[test]
fn a_new_one_is_no_louder_than_what_the_old_box_let_out() {
    let cases: [(&str, &[(&str, f64)]); 5] = [
        ("level", &[("level", -30.0)]),
        ("level", &[("level", -12.0)]),
        ("drive", &[("level", -40.0)]),
        ("drive", &[("amount", 0.0), ("level", -40.0)]),
        // Louder doesn't count, and nor does one that changes nothing.
        ("drive", &[]),
    ];
    for (is, set) in cases {
        for (new, pitch) in [("saw", 60), ("pluck", 60), ("snare", 38)] {
            let mut open = empty();
            let (track, node) = added_by_hand(&mut open, "saw");
            let around = the(&open, track, "notes");
            does(&mut open, |draft| {
                draft.step(Step::set(node, "set.level", -15.0)).unwrap();
                let effect = link::add_node(draft, is, Where::In(around)).ok().unwrap();
                for (name, to) in set {
                    let field = format!("set.{name}");
                    draft.step(Step::set(effect, field, *to)).unwrap();
                }
            });
            let (was, _) = loud_and_peak(&mut open, track, 60);
            uses(&mut open, Of::Sound(new), track);
            let (now, _) = loud_and_peak(&mut open, track, pitch);
            println!("{new} for a saw with {is} {set:?}: {:+.1} LU", now - was);
            assert!(now <= was + 6.0, "{new}, {is} {set:?}: {was}, then {now}");
            assert!(now > -65.0, "{new}, {is} {set:?}: it's as good as silent");
        }
    }
}

/// The macro is off with its rack, and lifts the old one again once the rack is on. The new one is in that rack too then.
#[test]
fn one_lifted_by_a_control_in_its_rack_that_is_off_still_counts() {
    for (new, pitch) in [("saw", 60), ("pluck", 60), ("snare", 38)] {
        let mut open = empty();
        let (track, saw) = added_by_hand(&mut open, "saw");
        let around = the(&open, track, "notes");
        let (rack, _) = does(&mut open, |draft| {
            draft.step(Step::set(saw, "set.level", -60.0)).unwrap();
            let knob = ("macro", Where::In(track), &[("value", 100.0)][..]);
            let (knob, _) = moved_by(draft, knob, (saw, "level"), 15.0);
            let rack = draft.group(&[around], "Growl").unwrap();
            assert_eq!(draft.records().value(knob, "rack"), Some(rack.into()));
            rack
        });
        let (was, _) = loud_and_peak(&mut open, track, 60);
        does(&mut open, |draft| draft.switch_rack(rack, false).unwrap());
        uses(&mut open, Of::Sound(new), track);
        does(&mut open, |draft| draft.switch_rack(rack, true).unwrap());
        let (now, _) = loud_and_peak(&mut open, track, pitch);
        println!("{new} for a lifted saw: {:+.1} LU", now - was);
        assert!((now - was).abs() <= 3.0, "{new}: {was}, then {now}");
    }
}

/// A track with this source at -15 dB, and this effect after it in its box.
fn behind(open: &mut OpenSong, old: &str, is: &str, set: &[(&str, f64)]) -> (Id, Id) {
    let (track, node) = added_by_hand(open, old);
    let around = the(open, track, "notes");
    does(open, |draft| {
        draft.step(Step::set(node, "set.level", -15.0)).unwrap();
        let effect = link::add_node(draft, is, Where::In(around)).ok().unwrap();
        for (name, to) in set {
            let field = format!("set.{name}");
            draft.step(Step::set(effect, field, *to)).unwrap();
        }
    });
    (track, node)
}

/// Eight bars of this note, over and over.
fn plays_on(open: &mut OpenSong, track: Id, pitch: i64) {
    let notes = (0..32).map(|n| NewNote {
        at: Ticks(n * 960),
        pitch,
        len: Ticks(480),
        vel: 127,
    });
    let clip = NewClip {
        name: "Line".into(),
        repeats: Ticks(32 * 960),
        from: Ticks(0),
        notes: notes.collect(),
        curves: vec![],
        signature: None,
        to: ClipAt::Song {
            track,
            at: Ticks(0),
            long: Some(Ticks(32 * 960)),
        },
    };
    does(open, |draft| draft.put_clip(clip).unwrap());
}

/// No setting of a Filter says how much it takes away, so it's measured, with the notes that the track plays. Before, the new
/// one was up to 26 LU louder in these.
#[test]
fn a_new_one_is_no_louder_than_what_a_filter_let_out() {
    let filter = |cutoff| [("cutoff", cutoff)];
    for (old, cutoff, pitch) in [
        ("saw", 60.0, 60),
        ("saw", 1000.0, 60),
        ("noise", 400.0, 60),
        ("saw", 200.0, 84),
    ] {
        for new in ["saw", "pluck", "snare"] {
            let mut open = empty();
            let (track, _) = behind(&mut open, old, "filter", &filter(cutoff));
            if pitch != 60 {
                plays_on(&mut open, track, pitch);
            }
            let before = open.stage().song().records().clone();
            let (was, _) = loud_and_peak(&mut open, track, pitch);
            let number = uses(&mut open, Of::Sound(new), track);
            let its = if new == "snare" { 38 } else { pitch };
            let (now, _) = loud_and_peak(&mut open, track, its);
            let case = format!("{new} for {old} at {cutoff} Hz, note {pitch}");
            println!("{case}: {:+.1} LU", now - was);
            assert!(now <= was + 3.0, "{case}: {was}, then {now}");
            assert!(now > -65.0, "{case}: it's as good as silent");
            open.undo(number, ask()).unwrap();
            assert!(*open.stage().song().records() == before, "one undo");
        }
    }
}

/// The mix of one note, in LUFS.
fn loud_in_the_mix(open: &mut OpenSong, track: Id, pitch: i64) -> f64 {
    let render = open.to_hear(What::Note {
        track,
        pitch,
        velocity: 127,
        long: Ticks(960),
    });
    let mut rendering = render.begin().unwrap();
    let mut sound = vec![];
    while let Some([mix, _]) = rendering.next() {
        sound.extend_from_slice(mix);
    }
    numbers(sound).loudness.unwrap_or(-99.0)
}

/// An effect that holds the sound down after the box would hide some of what the Filter in there took away. So it's off while that's
/// measured, but what shapes the sound stays on.
#[test]
fn a_new_one_is_no_louder_where_a_compressor_comes_after_the_filter() {
    type Effects = &'static [(&'static str, &'static [(&'static str, f64)])];
    const SQUASH: (&str, &[(&str, f64)]) = ("compressor", &[("threshold", -45.0), ("ratio", 8.0)]);
    let cases: [(&str, f64, Effects, bool); 4] = [
        ("compressor", 60.0, &[SQUASH], false),
        ("compressor on its group", 60.0, &[SQUASH], true),
        ("drive", 60.0, &[("drive", &[("amount", 36.0)])], false),
        (
            "low cut and compressor",
            400.0,
            &[("eq", &[("low_cut", 1000.0)]), SQUASH],
            false,
        ),
    ];
    for (name, cutoff, effects, on_group) in cases {
        let mut open = empty();
        let (track, _) = behind(&mut open, "saw", "filter", &[("cutoff", cutoff)]);
        let mut on = track;
        if on_group {
            on = new_track(&mut open, "Group");
            let records = open.stage().song().records();
            let mut cables = records.of(Kind::Cable);
            let is_out =
                |cable: &song::Record| cable.get("from").and_then(|id| id.id()) == Some(track);
            let out = cables.find(|(_, cable)| is_out(cable)).unwrap().0;
            drop(cables);
            turns(&mut open, out, "to", on.into());
        }
        for (is, set) in effects {
            does(&mut open, |draft| {
                let effect = link::add_node(draft, is, Where::In(on)).ok().unwrap();
                for (setting, to) in *set {
                    let step = Step::set(effect, format!("set.{setting}"), *to);
                    draft.step(step).unwrap();
                }
            });
        }
        let was = loud_in_the_mix(&mut open, track, 60);
        uses(&mut open, Of::Sound("saw"), track);
        let now = loud_in_the_mix(&mut open, track, 60);
        println!("{name}: {was:.1} LUFS, then {:+.1} LU", now - was);
        assert!(now <= was + 3.0, "{name}: {was}, then {now}");
        assert!(now >= was - 6.0, "{name}: {was}, then {now}");
    }
}

/// There's no Filter any more on the way back, and it still ends as loud as it began.
#[test]
fn there_and_back_from_behind_a_filter_ends_as_loud() {
    let mut open = empty();
    let (track, _) = behind(&mut open, "saw", "filter", &[("cutoff", 60.0)]);
    let (was, _) = loud_and_peak(&mut open, track, 60);
    for id in ["pluck", "saw", "tone", "saw"] {
        uses(&mut open, Of::Sound(id), track);
        let (now, _) = loud_and_peak(&mut open, track, 60);
        println!("{id}: {:+.1} LU", now - was);
        assert!((now - was).abs() <= 3.0, "{id}: {was}, then {now}");
    }
}

/// When nobody could measure it, it's rather too quiet. But a source beside it that goes through no such effect counts as it is.
#[test]
fn what_wasnt_measured_counts_only_for_what_goes_through_it() {
    for (beside, level) in [(false, -27.0), (true, levels::instead("saw"))] {
        let mut open = empty();
        let (track, _) = behind(&mut open, "saw", "filter", &[("cutoff", 60.0)]);
        if beside {
            let tone = |draft: &mut SongDraft| {
                let node = link::add_node(draft, "tone", Where::In(track))
                    .ok()
                    .unwrap();
                draft.step(Step::set(node, "set.level", -10.0)).unwrap();
            };
            does(&mut open, tone);
        }
        let used = |draft: &mut SongDraft| {
            use_sound(
                draft,
                ready_sounds(),
                Of::Sound("saw"),
                track,
                Fits::Reckoned,
            )
            .is_ok()
        };
        assert!(does(&mut open, used).0);
        assert_eq!(setting_of_level(&open, the(&open, track, "saw")), level);
    }
}

/// On a track without notes nobody waits for what the settings tell, or for a ready-made sound as it came. Once its Filter is moved
/// it's played.
#[test]
fn without_notes_only_what_the_settings_dont_tell_is_measured() {
    let begins = |open: &OpenSong, track| Fits::begins(open.stage().song().records(), track);
    let mut open = empty();
    for (is, set) in [("level", ("level", -30.0)), ("drive", ("amount", 3.0))] {
        let (track, _) = behind(&mut open, "saw", is, &[set]);
        assert_eq!(begins(&open, track), None, "{is}");
    }
    for id in makes_sound()
        .map(|sound| sound.id)
        .chain(["snare", "clap", "hats"])
    {
        let (track, _) = gives(&mut open, Of::Sound(id), None);
        assert_eq!(begins(&open, track), None, "{id}");
        if ["snare", "clap", "hats"].contains(&id) {
            let filter = the(&open, track, "filter");
            turns(&mut open, filter, "set.cutoff", 300.0.into());
            let now = begins(&open, track);
            assert_eq!(now, Some(Fits::BelowReckoned(0.0)), "{id}");
        }
        plays_on(&mut open, track, 60);
        let now = begins(&open, track);
        assert_eq!(now, Some(Fits::AboveNew(0.0)), "{id}");
    }
}

/// Nobody knows what will be played there, so a middle C never lets a sound begin higher.
#[test]
fn without_notes_a_new_one_never_begins_above_what_it_did() {
    never_begins_above(&[2000.0], &["tone"]);
}

#[test]
#[ignore = "checks/deep/swapped-sounds runs it"]
fn without_notes_no_new_one_begins_above_what_it_did_all_of_it() {
    let all: Vec<&str> = makes_sound().map(|sound| sound.id).collect();
    never_begins_above(&[200.0, 1000.0, 2000.0, 18000.0], &all);
}

fn never_begins_above(cutoffs: &[f64], all: &[&'static str]) {
    for cutoff in cutoffs.iter().copied() {
        for id in all.iter().copied() {
            let mut open = empty();
            let (track, saw) = behind(&mut open, "saw", "filter", &[("cutoff", cutoff)]);
            turns(&mut open, saw, "set.level", 0.0.into());
            uses(&mut open, Of::Sound(id), track);
            let level = setting_of_level(&open, the(&open, track, id));
            println!("{id} for a saw behind {cutoff} Hz: {level} dB");
            assert!(level <= levels::instead(id), "{id}, {cutoff} Hz: {level}");
        }
    }
}

/// What the track gives while two notes of its clip play, with all automation. How loud, in LUFS.
fn loud_while_it_plays(open: &mut OpenSong, track: Id) -> f64 {
    let render = open.to_hear(What::Bars {
        from: Ticks(0),
        to: Ticks(2 * 960),
        tracks: vec![track],
        only_these: false,
        launched: vec![],
        given: None,
    });
    let mut rendering = render.begin().unwrap();
    let mut sound = vec![];
    while let Some([_, track]) = rendering.next() {
        sound.extend_from_slice(track);
    }
    numbers(sound).loudness.unwrap()
}

/// What lifts a level: what it is, what it's set to, and by how much.
type Lift = (&'static str, (&'static str, f64), f64);

/// In each of these the lift was reckoned wrongly, and the new one was 6 to 28 LU louder: it went past the top, something that
/// lifts nothing took the cut, only half of it was heard, or a number that a curve covers counted.
#[test]
fn one_lifted_in_rarer_ways_is_no_louder_as_another() {
    let envelope = |by| ("envelope", ("sustain", 100.0), by);
    let a_macro = |at| ("macro", ("value", at), 50.0);
    let tremolo = ("lfo", ("depth", 100.0), 3.0);
    // The level, a curve over it, and what lifts it, in the order of connecting.
    let cases: [(&str, f64, Option<f64>, Vec<Lift>); 9] = [
        ("past the top", -3.5, None, vec![envelope(30.0)]),
        (
            "a macro that's off",
            -60.0,
            None,
            vec![a_macro(100.0), envelope(50.0)],
        ),
        (
            "a macro at 0",
            -60.0,
            None,
            vec![a_macro(0.0), envelope(50.0)],
        ),
        (
            "a macro at 0 comes last",
            -60.0,
            None,
            vec![envelope(50.0), a_macro(0.0)],
        ),
        ("a macro at 70", -60.0, None, vec![a_macro(70.0)]),
        ("a macro at 40", -60.0, None, vec![a_macro(40.0)]),
        (
            "a curve far below the number",
            -3.5,
            Some(-60.0),
            vec![envelope(50.0)],
        ),
        (
            "a small tremolo",
            -60.0,
            None,
            vec![tremolo, envelope(50.0)],
        ),
        (
            "a small tremolo comes last",
            -60.0,
            None,
            vec![envelope(50.0), tremolo],
        ),
    ];
    for (case, level, curve, lifts) in cases {
        let mut open = empty();
        let (track, node) = added_by_hand(&mut open, "pluck");
        plays_on(&mut open, track, 60);
        let around = the(&open, track, "notes");
        let ((drawn, made), _) = does(&mut open, |draft| {
            draft.step(Step::set(node, "set.level", level)).unwrap();
            let drawn = curve.map(|value| {
                let of = song::CurveOf {
                    node,
                    setting: "level".into(),
                    clip: None,
                };
                let points = vec![song::Timed {
                    at: Ticks(0),
                    value: value.into(),
                    line: false,
                }];
                let put = song::PutPoints {
                    of,
                    points,
                    jump: false,
                };
                draft.put_points(put).unwrap().unwrap()
            });
            let mut made = vec![];
            for (is, set, by) in &lifts {
                let place = if *is == "envelope" { around } else { track };
                let set = [*set];
                let control = (*is, Where::In(place), &set[..]);
                made.push(moved_by(draft, control, (node, "level"), *by));
            }
            if case == "a macro that's off" {
                draft.step(Step::set(made[0].0, "on", false)).unwrap();
            }
            (drawn, made)
        });
        let of_kind = |kind: &str| lifts.iter().position(|(is, ..)| *is == kind);
        let knob = of_kind("macro").map(|at| made[at].0);
        // The same once the macro is all the way up, or the curve is gone.
        let later = |open: &mut OpenSong| {
            if knob.is_none() && drawn.is_none() {
                return loud_while_it_plays(open, track);
            }
            let (_, number) = does(open, |draft| {
                if let Some(knob) = knob {
                    draft.step(Step::set(knob, "on", true)).unwrap();
                    draft.step(Step::set(knob, "set.value", 100.0)).unwrap();
                }
                if let Some(curve) = drawn {
                    draft.step(Step::Remove(curve)).unwrap();
                }
            });
            let loud = loud_while_it_plays(open, track);
            open.undo(number, ask()).unwrap();
            loud
        };
        let was = loud_while_it_plays(&mut open, track);
        let was_later = later(&mut open);
        swaps(&mut open, node, "saw");
        let louder = loud_while_it_plays(&mut open, track) - was;
        let louder_later = later(&mut open) - was_later;
        let records = open.stage().song().records();
        let shakes = of_kind("lfo").map(|at| records.value(made[at].1, "amount"));
        swaps(&mut open, node, "pluck");
        let back = loud_while_it_plays(&mut open, track) - was;
        println!("{case}: {louder:+.1} LU, later {louder_later:+.1}, and back {back:+.1}");
        assert!(louder_later <= 3.0, "{case}: {louder_later} LU louder");
        // All the way up it's still heard, or the knob would be good for nothing.
        assert!(louder_later >= -20.0, "{case}: {louder_later} LU later");
        if case == "a macro at 40" {
            // It was hardly heard, and would be silent if it were no louder. So it may be, as long as it's hardly heard too.
            assert!(was < -60.0, "{case}: it was at {was}");
            assert!((-60.0..=-48.0).contains(&(was + louder)), "{case}");
            assert!((-60.0..=-48.0).contains(&(was + back)), "{case}, back");
            continue;
        }
        assert!((-6.0..=3.0).contains(&louder), "{case}: {louder} LU louder");
        assert!(back.abs() < 1.0, "{case}: {back} LU louder there and back");
        if let Some(amount) = shakes {
            assert_eq!(amount, Some(3.0.into()), "{case}: it stays");
        }
    }
}

/// The song with all notes of this track on this pitch: what a drum that only plays its own one was measured with.
fn on_pitch(song: &song::Records, track: Id, pitch: i64) -> song::Records {
    let clips = song.naming_of(track, Kind::Clip);
    let notes = clips.flat_map(|clip| song.naming_of(clip, Kind::Note));
    let steps = notes.map(|note| Step::set(note, "pitch", pitch)).collect();
    song.clone().with(steps).unwrap()
}

/// How loud these bars of the song are, with only this track heard and all that comes after it.
fn bars_of(open: &OpenSong, song: &song::Records, track: Id, (from, to): (i64, i64)) -> f64 {
    let render = open.to_hear_in(
        song.clone(),
        What::Bars {
            from: Ticks(from * 4 * 960),
            to: Ticks(to * 4 * 960),
            tracks: vec![track],
            only_these: true,
            launched: vec![],
            given: None,
        },
    );
    let mut rendering = render.begin().unwrap();
    let mut sound = vec![];
    while let Some([mix, _]) = rendering.next() {
        sound.extend_from_slice(mix);
    }
    numbers(sound).loudness.unwrap_or(-99.0)
}

/// The note that a sound plays where it only plays one.
fn own_note(id: &str) -> Option<i64> {
    match id {
        "kick" => Some(36),
        "snare" | "noise" => Some(38),
        "clap" => Some(39),
        "hats" | "metal_noise" => Some(42),
        _ => None,
    }
}

/// How much louder the track is with this sound than it was, in LU. A drum that only plays its own note gets them all on that.
fn louder_with(open: &mut OpenSong, track: Id, id: &str, bars: (i64, i64)) -> f64 {
    let before = open.stage().song().records().clone();
    let was = bars_of(open, &before, track, bars);
    let number = uses(open, Of::Sound(id), track);
    let now = open.stage().song().records().clone();
    let now = match own_note(id) {
        Some(note) => on_pitch(&now, track, note),
        None => now,
    };
    let now = bars_of(open, &now, track, bars);
    open.undo(number, ask()).unwrap();
    assert!(*open.stage().song().records() == before, "one undo");
    now - was
}

fn the_first_song() -> OpenSong {
    let mut song = Song::new(translator::nodes());
    first_song(&mut song, FIRST).unwrap();
    OpenSong::new(song, Moves::Steps)
}

/// These came in 11 to 15 LU too quiet (#2292). Heard in other bars than the four it was measured in, too.
#[test]
fn a_sound_used_in_first_song_is_as_loud_as_the_old_one() {
    as_loud_in_first_song(&[("Bass", "pluck")], &[16]);
}

#[test]
#[ignore = "checks/deep/swapped-sounds runs it"]
fn sounds_used_in_first_song_are_as_loud_as_the_old_ones_all_of_it() {
    let all = [
        ("Bass", "pluck"),
        ("Bass", "saw"),
        ("Bass", "snare"),
        ("Chord", "tone"),
        ("Metal", "saw"),
        ("Metal", "pluck"),
        ("Kick", "tone"),
    ];
    // There, and from the start: some of them come in later.
    as_loud_in_first_song(&all, &[16, 0]);
}

fn as_loud_in_first_song(all: &[(&str, &'static str)], places: &[i64]) {
    for (on, id) in all.iter().copied() {
        for at in places.iter().copied() {
            let mut open = the_first_song();
            let track = track_called(&open, on);
            open.jump(Ticks(at * 4 * 960)).unwrap();
            let louder = louder_with(&mut open, track, id, (16, 24));
            println!("{id} on {on}, at bar {}: {louder:+.1} LU", at + 1);
            assert!(louder <= 1.0, "{id} on {on} is {louder} LU louder");
            // A Snare is mostly peak, and those stay as low as the old one's.
            let least = if id == "snare" { -8.0 } else { -3.0 };
            assert!(louder >= least, "{id} on {on} is {louder} LU louder");
        }
    }
}

/// With notes to measure by, one that goes up from where it began stops 12 dB above its level on a new track.
#[test]
fn a_new_one_ends_12_db_above_its_level_on_a_new_track() {
    ends_12_db_above(&["tone"]);
}

#[test]
#[ignore = "checks/deep/swapped-sounds runs it"]
fn every_new_one_ends_12_db_above_its_level_on_a_new_track_all_of_it() {
    let all: Vec<&str> = makes_sound().map(|sound| sound.id).collect();
    ends_12_db_above(&all);
}

fn ends_12_db_above(all: &[&'static str]) {
    for id in all.iter().copied() {
        let mut open = empty();
        // As loud as can be.
        let (track, saw) = added_by_hand(&mut open, "saw");
        turns(&mut open, saw, "set.level", 6.0.into());
        plays_on(&mut open, track, 60);
        uses(&mut open, Of::Sound(id), track);
        let level = setting_of_level(&open, the(&open, track, id));
        println!("{id} for a saw at 6 dB: {level} dB");
        let most = levels::listed(id).unwrap() + levels::MOST_ABOVE;
        assert!(level <= most + 1e-6, "{id}: {level} dB");
    }
}

/// What brings loud and quiet closer together, after the box, is off while it's found how far to go. Then it's all listened to with
/// everything on: there the new one is no more than 1 dB louder.
#[test]
fn with_everything_on_a_new_one_is_no_louder_than_the_old_one() {
    no_louder_behind(&["compressor"], &[NOISE], &["pluck"]);
    // Of them all this came out the loudest.
    no_louder_behind(&["limiter"], &[SAW], &["saw"]);
}

#[test]
#[ignore = "checks/deep/swapped-sounds runs it"]
fn with_everything_on_no_new_one_is_louder_than_the_old_one_all_of_it() {
    let effects = ["none", "compressor", "limiter", "gate", "drive"];
    let all = ["saw", "tone", "pluck", "snare", "kick"];
    no_louder_behind(&effects, &[NOISE, SAW], &all);
}

/// What was there, and the cutoff of its Filter.
const NOISE: (&str, f64) = ("noise", 400.0);
const SAW: (&str, f64) = ("saw", 18000.0);

fn no_louder_behind(names: &[&str], olds: &[(&str, f64)], all: &[&'static str]) {
    type Effects = &'static [(&'static str, &'static [(&'static str, f64)])];
    let hard: Effects = &[(
        "compressor",
        &[("threshold", -60.0), ("ratio", 20.0), ("makeup", 24.0)],
    )];
    let limit: Effects = &[("limiter", &[("push", 24.0), ("ceiling", -12.0)])];
    let gate: Effects = &[("gate", &[("threshold", -30.0)])];
    let drive: Effects = &[("drive", &[("amount", 36.0)])];
    for (name, effects) in [
        ("none", &[][..]),
        ("compressor", hard),
        ("limiter", limit),
        ("gate", gate),
        ("drive", drive),
    ] {
        if !names.contains(&name) {
            continue;
        }
        for (old, cutoff) in olds.iter().copied() {
            let mut open = empty();
            let (track, _) = behind(&mut open, old, "filter", &[("cutoff", cutoff)]);
            plays_on(&mut open, track, 60);
            does(&mut open, |draft| {
                for (is, set) in effects {
                    let effect = link::add_node(draft, is, Where::In(track)).ok().unwrap();
                    for (setting, to) in *set {
                        let step = Step::set(effect, format!("set.{setting}"), *to);
                        draft.step(step).unwrap();
                    }
                }
            });
            for id in all.iter().copied() {
                let louder = louder_with(&mut open, track, id, (0, 4));
                println!("{id} for {old} at {cutoff} Hz, {name}: {louder:+.1} LU");
                assert!(louder <= 1.0, "{id} for {old}, {name}: {louder} LU louder");
                // What doesn't open the Gate stays silent, rather than being suddenly loud.
                let is_heard = louder > -20.0 || name == "gate";
                assert!(is_heard, "{id} for {old}, {name}: it's hardly heard");
            }
        }
    }
}

/// What could lift the old one's level, and doesn't as things are, isn't heard. So it doesn't count (#2248).
#[test]
fn what_keeps_the_old_one_quiet_right_now_counts() {
    for (case, level, lift) in [("a macro at 0", -60.0, 20.0), ("a curve", -3.5, 50.0)] {
        let mut open = empty();
        let (track, node) = added_by_hand(&mut open, "pluck");
        plays_on(&mut open, track, 60);
        let around = the(&open, track, "notes");
        // By itself: where there's a curve already, the hand would hold it there.
        turns(&mut open, node, "set.level", level.into());
        does(&mut open, |draft| {
            let envelope = ("envelope", Where::In(around), &[("sustain", 100.0)][..]);
            moved_by(draft, envelope, (node, "level"), lift);
            if case == "a macro at 0" {
                let knob = ("macro", Where::In(track), &[("value", 0.0)][..]);
                moved_by(draft, knob, (node, "level"), 50.0);
                return;
            }
            let of = song::CurveOf {
                node,
                setting: "level".into(),
                clip: None,
            };
            let points = vec![song::Timed {
                at: Ticks(0),
                value: (-60.0).into(),
                line: false,
            }];
            let put = song::PutPoints {
                of,
                points,
                jump: false,
            };
            draft.put_points(put).unwrap().unwrap();
        });
        let louder = louder_with(&mut open, track, "saw", (0, 4));
        println!("saw for a pluck with {case}: {louder:+.1} LU");
        assert!((-6.0..=1.0).contains(&louder), "{case}: {louder} LU louder");
    }
}

/// How loud the track is now in the bars that were measured.
fn loud_now(open: &OpenSong, track: Id) -> f64 {
    bars_of(open, open.stage().song().records(), track, (0, 4))
}

/// First song at its start, and how loud this track is there. Then how loud it is once it has this sound.
fn swapped_in_first_song(on: &str, id: &str) -> (OpenSong, Id, [f64; 2]) {
    let mut open = the_first_song();
    let track = track_called(&open, on);
    let first = loud_now(&open, track);
    uses(&mut open, Of::Sound(id), track);
    let then = loud_now(&open, track);
    (open, track, [first, then])
}

/// Drums and plucked sounds stay quieter for their peaks. If each went by the one before it, a track got up to 14 LU quieter in ten.
#[test]
fn sounds_in_a_row_go_by_the_one_before_them() {
    let (mut open, track, [first, began]) = swapped_in_first_song("Bass", "saw");
    for next in ["pluck", "snare", "fm"] {
        uses(&mut open, Of::Sound(next), track);
    }
    // An undo goes on with the row.
    let number = uses(&mut open, Of::Sound("tone"), track);
    open.undo(number, ask()).unwrap();
    uses(&mut open, Of::Sound("saw"), track);
    let ends = loud_now(&open, track);
    println!("Bass at {first:.1} LUFS, with a saw {began:.1}, and after the row {ends:.1}");
    assert!((ends - began).abs() <= 1.0, "{began}, then {ends}");

    // Somebody who sets a level has chosen it, so that ends the row.
    let node = the(&open, track, "saw");
    let level = setting_of_level(&open, node);
    turns(&mut open, node, "set.level", (level - 12.0).into());
    uses(&mut open, Of::Sound("tone"), track);
    let low = loud_now(&open, track);
    println!("Turned down by 12 dB, and then a tone: {low:.1}");
    assert!(
        (-15.0..=-11.0).contains(&(low - ends)),
        "{ends}, then {low}"
    );
}

#[test]
#[ignore = "checks/deep/swapped-sounds runs it"]
fn ten_sounds_in_a_row_go_by_the_one_before_them_all_of_it() {
    let all = [
        "pluck",
        "snare",
        "fm",
        "noise",
        "clap",
        "tone",
        "hats",
        "metal_noise",
        "kick",
    ];
    for (on, id) in [("Bass", "saw"), ("Kick", "kick")] {
        let (mut open, track, [first, began]) = swapped_in_first_song(on, id);
        println!("{on} at {first:.1} LUFS, with {id} {began:.1}");
        for next in all {
            uses(&mut open, Of::Sound(next), track);
        }
        uses(&mut open, Of::Sound(id), track);
        let ends = loud_now(&open, track);
        println!("  {id} again: {ends:.1}");
        assert!((ends - began).abs() <= 1.0, "{on}: {began}, then {ends}");
        assert!(ends <= first + 1.0, "{on}: {first}, then {ends}");
    }
}

/// An undo goes on with the row, and what's tried next is as loud as if it had been the first.
#[test]
#[ignore = "checks/deep/swapped-sounds runs it"]
fn a_row_goes_on_after_an_undo_all_of_it() {
    let (_, _, [_, alone]) = swapped_in_first_song("Kick", "saw");
    let (mut open, track, [_, pluck]) = swapped_in_first_song("Kick", "pluck");
    assert!(
        pluck < alone - 2.0,
        "a Pluck stays quieter: {pluck}, {alone}"
    );
    let number = uses(&mut open, Of::Sound("tone"), track);
    open.undo(number, ask()).unwrap();
    assert!(
        (loud_now(&open, track) - pluck).abs() < 0.1,
        "it's a Pluck again"
    );
    uses(&mut open, Of::Sound("saw"), track);
    let saw = loud_now(&open, track);
    println!("a saw at {saw:.1} LUFS, as the first {alone:.1}, and the Pluck {pluck:.1}");
    assert!(
        (saw - alone).abs() <= 0.5,
        "{saw}, and as the first {alone}"
    );
}

/// Somebody who sets a level has chosen it.
#[test]
#[ignore = "checks/deep/swapped-sounds runs it"]
fn a_level_that_changes_ends_the_row_all_of_it() {
    let (mut open, track, [first, tone]) = swapped_in_first_song("Bass", "tone");
    let node = the(&open, track, "tone");
    let level = setting_of_level(&open, node);
    turns(&mut open, node, "set.level", (level - 12.0).into());
    let low = loud_now(&open, track);
    assert!(low < tone - 8.0, "{tone}, then {low}");
    uses(&mut open, Of::Sound("saw"), track);
    let saw = loud_now(&open, track);
    println!("first {first:.1} LUFS, tone {tone:.1}, turned down {low:.1}, saw {saw:.1}");
    assert!((-3.0..=1.0).contains(&(saw - low)), "{low}, then {saw}");
}
