//! The sounds and effects a window can give a track, with the real nodes. What they are is in crates/link/src/sounds.rs.
mod common;

use common::{Dawai, Place, window_secret};
use dawai::{Moves, OpenSong, RATE, What};
use link::{NotAdded, Of, SOUNDS, Sort, add_sound};
use measure::{Meter, Numbers};
use nodes as _; // so that this test program has them too
use serde_json::{Value as Json, json};
use song::{
    AddNode, AddSample, AddSend, By, Id, Kind, Place as Where, Recording, Song, SongDraft, Who, Why,
};
use stage::Ask;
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
        add_sound(draft, of, to).ok().expect("it's added")
    })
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
        match add_sound(draft, Of::Sound("saw"), Some(to)) {
            Err(NotAdded::Here(not)) => (not.why, not.wrong),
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
            let last = |records: &song::Records| {
                let to = mute(&open, track);
                let into = records.of(Kind::Cable).filter_map(|(_, c)| {
                    let id = |end| c.get(end).and_then(|value| value.id());
                    (id("to") == Some(to)).then(|| id("from")).flatten()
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
            assert!(joined(&open, node, mute(&open, track)), "{}", sound.id);
            for from in came {
                assert!(joined(&open, from, node), "{}", sound.id);
                assert!(!joined(&open, from, mute(&open, track)), "{}", sound.id);
            }
            open.undo(number, ask()).unwrap();
            assert!(*open.stage().song().records() == before, "{}", sound.id);
        }
        let ((why, wrong), _) = does(&mut open, |draft| {
            match add_sound(draft, Of::Sound(sound.id), None) {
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
    assert_eq!(list["sounds"].as_array().map(Vec::len), Some(SOUNDS.len()));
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

    let ask = window.asks(json!({"is": "undo", "number": number}));
    let undone = window.until(ask).pop().unwrap();
    assert_eq!(undone["is"], "change", "{undone}");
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
