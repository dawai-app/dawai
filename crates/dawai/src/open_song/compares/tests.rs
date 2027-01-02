use super::*;
use crate::Moves;
use serde_json::json;
use song::{
    AddNode, AddSend, AddTrack, By, ClipAt, Kind, NewClip, NewNote, Part, Place, Song, SongDraft,
    Value, Who,
};
use stage::levels::{Fits, MOST_ABOVE, listed};
use stage::{Ask, Stage, Told, When};

type Set = &'static [(&'static str, f64)];

/// A track with a source and these effects, all in one rack. Gives the track and the rack.
fn makes(
    draft: &mut SongDraft,
    name: &str,
    source: (&str, f64),
    effects: &[(&str, Set)],
) -> (Id, Id) {
    let track = draft
        .add_track(AddTrack {
            name: name.into(),
            ..AddTrack::default()
        })
        .unwrap();
    let mut adds = |is: &str, set: Vec<(String, Value)>| {
        let add = AddNode {
            place: Place::In(track),
            is: is.into(),
            name: is.into(),
            box_name: "Notes".into(),
            set,
        };
        let added = draft.add_node(add).unwrap();
        added.around.unwrap_or(added.node)
    };
    let mut all = vec![adds(source.0, vec![("level".into(), source.1.into())])];
    for (is, set) in effects {
        let set = set
            .iter()
            .map(|(name, to)| (name.to_string(), (*to).into()));
        all.push(adds(is, set.collect()));
    }
    (track, draft.group(&all, name).unwrap())
}

/// One low note for eight bars.
fn plays(draft: &mut SongDraft, track: Id) {
    let beats = Ticks::from_quarters;
    let note = NewNote {
        at: Ticks(0),
        pitch: 48,
        len: beats(30.0),
        vel: 100,
    };
    let clip = NewClip {
        name: "Hum".into(),
        repeats: beats(32.0),
        from: Ticks(0),
        notes: vec![note],
        curves: vec![],
        signature: None,
        to: ClipAt::Song {
            track,
            at: Ticks(0),
            long: Some(beats(32.0)),
        },
    };
    draft.put_clip(clip).unwrap();
}

fn done(song: &mut Song, steps: Vec<Step>) {
    song.edit(steps, By::new(&Who::new("p1"), 0, 1)).unwrap();
}

/// How loud this track is by itself, in its bars or with one note, as a render of its own finds it.
fn loud(open: &OpenSong, song: &Records, track: Id, has_notes: bool) -> f64 {
    let what = match has_notes {
        true => What::Bars {
            from: Ticks(0),
            to: Ticks::from_quarters(16.0),
            tracks: vec![track],
            only_these: true,
            launched: vec![],
            given: None,
        },
        false => What::Note {
            track,
            pitch: 60,
            velocity: 100,
            long: Ticks::from_quarters(2.0),
        },
    };
    let mut rendering = open.to_hear_in(song.clone(), what).begin().unwrap();
    tools::loudness(&mut rendering, Ticks(0))
        .unwrap()
        .expect("it's heard")
}

/// Loudness is what a person would be startled by, so it's measured here from both songs, whatever dawai says it did.
#[test]
fn a_rack_in_the_place_of_a_sound_is_no_louder() {
    let limits: Set = &[("ceiling", -20.0)];
    let pushes: Set = &[("push", 24.0)];
    let drives: Set = &[("amount", 30.0), ("level", 0.0)];
    let cases: [((&str, f64), &[(&str, Set)], &[(&str, Set)], bool); 5] = [
        // The limiter that held the old one goes with it.
        (("saw", 0.0), &[("limiter", limits)], &[], true),
        // The new one's limiter would undo whatever its sources go down by.
        (("tone", -20.0), &[], &[("limiter", pushes)], true),
        (
            ("tone", -32.0),
            &[],
            &[("limiter", pushes), ("filter", &[])],
            true,
        ),
        (("tone", -20.0), &[], &[("drive", drives)], true),
        // Nothing is played there, so it's one note.
        (("tone", -30.0), &[], &[("limiter", pushes)], false),
    ];
    for (nth, (old, its, new, has_notes)) in cases.into_iter().enumerate() {
        let mut other = Song::new(translator::nodes());
        let mut draft = other.draft();
        let (_, rack) = makes(&mut draft, "Loud", ("saw", 0.0), new);
        let (saved, _) = SavedRack::of(draft.records(), rack, None).unwrap();
        let mut song = Song::new(translator::nodes());
        let mut draft = song.draft();
        let (track, gone) = makes(&mut draft, "Old", old, its);
        if has_notes {
            plays(&mut draft, track);
        }
        let after = AddNode {
            place: Place::In(track),
            is: "width".into(),
            name: "Stays".into(),
            box_name: String::new(),
            set: vec![],
        };
        let stays = draft.add_node(after).unwrap().node;
        let steps = draft.done().0;
        done(&mut song, steps);
        let mut open = OpenSong::new(song, Moves::Steps);

        let saved = Arc::new(saved);
        let mut compares = open.to_compare(1, &saved, track, &[]).unwrap();
        // However slow this computer is.
        compares.times = [Duration::from_secs(600); 2];
        let instead = compares.compares(&[], &|| true).unwrap();
        let one = BroughtRack {
            number: 1,
            rack: saved,
            instead: Some(instead),
        };
        let steps = open.make_steps(|song| {
            let mut draft = song.draft();
            link::add_saved(&mut draft, &one, Some(track))
                .ok()
                .expect("it's added");
            draft.done().0
        });
        let was = open.stage.song().records().clone();
        let is = was.clone().with(steps).unwrap();
        let [old, new] = [&was, &is].map(|song| loud(&open, song, track, has_notes));
        let lower = instead.lower.expect("it was measured");
        println!("{nth}: {old:.1} LUFS before, {new:.1} after, turned down by {lower} dB");
        assert!(new <= old + 1.05, "{nth}: {old} and then {new}");
        assert!(new >= old - 6.0, "{nth}: {old} and then {new}");
        // The old rack went whole, and what came after it is after the new one.
        assert!(is.get(gone).is_none() && is.get(stays).is_some(), "{nth}");
        assert_eq!(is.of(Kind::Rack).count(), 1, "{nth}");
        // Its sound comes from the new rack, and from the track's own way in, as before.
        let ends = |song: &Records, end: &str| {
            let cables = song.naming_of(stays, Kind::Cable);
            let cables = cables.map(|id| song.get(id).unwrap().clone());
            let mut others: Vec<Id> = cables.filter_map(|cable| cable.get(end)?.id()).collect();
            others.retain(|id| *id != stays);
            others
        };
        let new_rack = is.of(Kind::Rack).next().unwrap().0;
        let from_it = |id: &Id| is.get(*id).unwrap().get("rack") == Some(&new_rack.into());
        let (new, own): (Vec<Id>, Vec<Id>) = ends(&is, "from").into_iter().partition(from_it);
        assert_eq!(new.len(), 1, "{nth}");
        assert_eq!(own, Vec::from_iter(is.own_node(track, Part::In)), "{nth}");
        assert_eq!(ends(&is, "to"), ends(&was, "to"), "{nth}");
    }
}

/// The track Old has a limiter in its rack, and Hum is far louder. Both play.
fn with_a_loud_track() -> (Song, Id, Id) {
    let mut song = Song::new(translator::nodes());
    let mut draft = song.draft();
    let limits: Set = &[("ceiling", -20.0)];
    let old = ("tone", -20.0);
    let (track, _) = makes(&mut draft, "Old", old, &[("limiter", limits)]);
    let (hum, _) = makes(&mut draft, "Hum", ("saw", 0.0), &[]);
    plays(&mut draft, track);
    plays(&mut draft, hum);
    let steps = draft.done().0;
    done(&mut song, steps);
    (song, track, hum)
}

fn sends(draft: &mut SongDraft, from: Id, to: Id) {
    let send = AddSend {
        from,
        to,
        level: Some(0.0),
        tap: None,
        name: "Send".into(),
    };
    draft.send(send).unwrap();
}

/// The same with Hum sent into Old. Gives that one.
fn with_a_sent_track() -> (Song, Id) {
    let (mut song, track, hum) = with_a_loud_track();
    let mut draft = song.draft();
    sends(&mut draft, hum, track);
    let steps = draft.done().0;
    done(&mut song, steps);
    (song, track)
}

/// A loud track that's sent into another goes through the limiter in the rack there. It's no louder once a saved rack takes that
/// rack's place, and the new sound is still heard beside it.
#[test]
fn another_tracks_sound_is_no_louder_once_the_rack_it_went_through_is_replaced() {
    let mut other = Song::new(translator::nodes());
    let mut draft = other.draft();
    let (_, rack) = makes(&mut draft, "New", ("tone", -10.0), &[]);
    let (saved, _) = SavedRack::of(draft.records(), rack, None).unwrap();

    let (song, track) = with_a_sent_track();
    let mut open = OpenSong::new(song, Moves::Steps);

    let saved = Arc::new(saved);
    let mut compares = open.to_compare(1, &saved, track, &[]).unwrap();
    // However slow this computer is.
    compares.times = [Duration::from_secs(600); 2];
    let instead = compares.compares(&[], &|| true).unwrap();
    let one = BroughtRack {
        number: 1,
        rack: saved,
        instead: Some(instead),
    };
    let (steps, new) = open.make_steps(|song| {
        let mut draft = song.draft();
        let added = link::add_saved(&mut draft, &one, Some(track));
        let (new, _) = added.ok().expect("it's added");
        (draft.done().0, new)
    });
    let was = open.stage.song().records().clone();
    let is = was.clone().with(steps).unwrap();
    let rack = |on_it: bool| {
        let mut all = was.of(Kind::Rack);
        let found = all.find(|(_, rack)| (rack.owner() == Some(track)) == on_it);
        found.unwrap().0
    };
    let (old_rack, its_rack) = (rack(true), rack(false));
    // Each song as it is, with only the sound of the other track, and with only the track's own.
    let without = |song: &Records, rack: Id| {
        let all = song.naming_of(rack, Kind::Node);
        let sources = all.filter(|id| {
            let is = song.value(*id, "is");
            is.as_ref().and_then(Value::text) == Some("notes")
        });
        let off = sources.map(|id| Step::set(id, "on", false)).collect();
        song.clone().with(off).unwrap()
    };
    let hears = |song: &Records| loud(&open, song, track, true);
    let whole = [hears(&was), hears(&is)];
    let others = [hears(&without(&was, old_rack)), hears(&without(&is, new))];
    println!("LUFS before and after: all {whole:?}, the other track {others:?}");
    assert!((others[1] - others[0]).abs() < 0.1, "{others:?}");
    assert!(whole[1] <= whole[0] + 6.1, "{whole:?}");
    let own = [&was, &is].map(|song| hears(&without(song, its_rack)));
    println!("its own {own:?}, turned down by {:?} dB", instead.lower);
    assert!((own[0] - 6.0..=own[0] + 1.05).contains(&own[1]), "{own:?}");
}

/// What's left out to save time isn't missed: a kick that ducks the bass still does.
#[test]
fn a_track_sounds_the_same_without_those_that_make_no_difference() {
    let mut song = Song::new(translator::nodes());
    crate::first_song(&mut song, crate::FIRST).unwrap();
    let open = OpenSong::new(song, Moves::Steps);
    let song = open.stage.song().records();
    let called = |name: &str| {
        let mut all = song.of(Kind::Track).map(|(id, _)| id);
        all.find(|id| song.name(*id) == Some(name)).unwrap()
    };
    let (bass, kick) = (called("Bass"), called("Kick"));
    let idle = translator::idle_but(song, &[bass]);
    assert!(idle.len() > 2 && !idle.contains(&kick), "{idle:?}");
    let without = without_the_others(song, bass).unwrap();
    let hears = |song: &Records| {
        let what = What::Bars {
            from: Ticks::from_quarters(96.0),
            to: Ticks::from_quarters(100.0),
            tracks: vec![bass],
            only_these: true,
            launched: vec![],
            given: None,
        };
        let mut rendering = open.to_hear_in(song.clone(), what).begin().unwrap();
        let from = Ticks::from_quarters(96.0);
        tools::loudness(&mut rendering, from)
            .unwrap()
            .expect("it's heard")
    };
    let (all, less) = (hears(song), hears(&without));
    assert!((all - less).abs() < 0.01, "{all} and {less}");
}

/// The window went, so nothing goes on.
#[test]
fn it_stops_once_nobody_wants_it() {
    let mut song = Song::new(translator::nodes());
    let mut draft = song.draft();
    let (track, rack) = makes(&mut draft, "Old", ("saw", 0.0), &[]);
    let (saved, _) = SavedRack::of(draft.records(), rack, None).unwrap();
    let steps = draft.done().0;
    done(&mut song, steps);
    let mut open = OpenSong::new(song, Moves::Steps);
    let saved = Arc::new(saved);
    let compares = open.to_compare(1, &saved, track, &[]).unwrap();
    // Something else is rendered first, for as long as this test likes.
    let (goes, waits) = channel::<()>();
    open.renders().unwrap().ask(move || {
        let _ = waits.recv();
    });
    let went = compares.compares(&[], &|| false);
    assert_eq!(went.unwrap(), Instead { track, lower: None });
    drop(goes);

    // If the time is over before it's measured, nothing comes in, and it says so.
    let mut compares = open.to_compare(1, &saved, track, &[]).unwrap();
    compares.times = [Duration::ZERO; 2];
    let no = compares.compares(&[], &|| true).unwrap_err();
    assert!(no.wrong.contains("too long"), "{}", no.wrong);
}

/// What it comes to, and how often it was tried. What's under -70 LUFS can't be measured.
fn tries(old: f64, room: Option<f64>, has_time: bool, new: &dyn Fn(f64) -> f64) -> (f64, usize) {
    let mut times = 0;
    let by = finds(
        old,
        room,
        || has_time,
        |by| {
            times += 1;
            Ok(Some(new(by)).filter(|loud| *loud > SILENT))
        },
    );
    (by.unwrap().unwrap(), times)
}

#[test]
fn it_goes_down_until_its_no_louder() {
    // It's quiet enough, or each dB does as much as it says.
    assert_eq!(tries(-20.0, None, true, &|by| -19.5 - by), (0.0, 1));
    assert_eq!(tries(-20.0, None, true, &|by| -12.0 - by), (8.0, 2));
    // A ceiling that's 6 dB over what comes.
    let over = |by: f64| -12.0 - (by - 6.0).max(0.0);
    let (by, times) = tries(-20.0, None, true, &over);
    assert!(times <= RENDERS && over(by) <= -19.0, "{by}");
    // The limiter at the end of the song held it back for the first dB.
    let (by, _) = tries(-25.5, None, true, &|by| (1.7 - by).min(0.5));
    assert!((26.2..28.2).contains(&by), "{by}");
    // Near what can't be measured it can end up to 12 dB too quiet.
    // The ceiling goes down by 23 dB. Then its sources have to go down by so many more before anything happens.
    for held in [0.0, 12.0, 24.0, 36.0, 48.0] {
        let under = |by: f64| -5.0 - by.min(23.0) - (by - 23.0 - held).max(0.0);
        for old in [-24.0, -28.5, -29.5, -33.0, -37.5, -45.0] {
            let (by, times) = tries(old, Some(23.0), true, &under);
            assert!(
                times <= RENDERS && (old - 12.5..=old + 1.01).contains(&under(by)),
                "{held}, {old}: {by}"
            );
        }
    }
    // One that was too quiet to be measured is better than one that's too loud.
    let under = |by: f64| -5.0 - by.min(23.0) - (by - 31.0).max(0.0);
    let (by, _) = tries(-65.0, Some(23.0), true, &under);
    assert!(under(by) <= -64.0, "{by}");
    // Whatever it does, nothing happens: then it's further down than any that was tried.
    assert!(tries(-20.0, None, true, &|_| -10.0).0 > 58.0);
}

/// Then it's rather too quiet than too loud.
#[test]
fn it_guesses_only_once_time_is_up_and_never_too_loud() {
    let check = |old: f64, room, new: &dyn Fn(f64) -> f64| {
        let (by, times) = tries(old, room, false, new);
        // The second always comes.
        assert_eq!(times, if new(0.0) <= old + NEAR { 1 } else { 2 });
        assert!(new(by) <= old + NEAR, "{old}, {room:?}: {by}, {}", new(by));
    };
    for old in [-12.0, -20.0, -27.5, -28.5, -29.5, -33.0, -45.0, -60.0] {
        for each in [0.5, 0.7, 1.0] {
            check(old, None, &|by| -5.0 - by * each);
        }
        for held in [0.0, 3.0, 6.0, 24.0, 48.0] {
            // What a limiter hides at first, and what one hides once its ceiling is as low as it goes.
            check(old, None, &|by| -5.0 - (by - held).max(0.0));
            let under = |by: f64| -5.0 - by.min(23.0) - (by - 23.0 - held).max(0.0);
            check(old, Some(23.0), &under);
        }
    }
    // Nothing was measured, so nothing can come in.
    let mut times = 0;
    let stops = finds(
        -20.0,
        None,
        || true,
        |_| {
            times += 1;
            if times < 3 {
                Ok(Some(-5.0))
            } else {
                Err(TOO_LONG)
            }
        },
    );
    assert_eq!((stops, times), (Err(TOO_LONG), 3));
    assert_eq!(finds(-20.0, None, || true, |_| Ok(None)), Ok(None));
}

fn asks(
    open: &mut OpenSong,
    tool: fn(&mut tools::Call) -> Result<String, tools::Refusal>,
    fields: serde_json::Value,
) -> String {
    let mut call = tools::Call {
        by: &Who::new("a1"),
        name: "Juniper",
        is_new: true,
        fields: fields.as_object().unwrap(),
        here: &[],
        dawai: open,
    };
    tool(&mut call).unwrap_or_else(|no| panic!("{no}"))
}

/// A folder of its own for dawai, with this as the saved rack Loud.
fn saves(
    name: &str,
    source: (&str, f64),
    effects: &[(&str, Set)],
) -> (crate::racks::Racks, std::path::PathBuf) {
    let at = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at); // from a test that was stopped
    std::fs::create_dir(&at).unwrap();
    let folder = crate::folder::open(&at.join("own")).unwrap();
    let (tells, told) = channel();
    let racks = crate::racks::Racks::start(&folder, move || tells.send(()).unwrap()).unwrap();
    told.recv().unwrap();
    let mut other = Song::new(translator::nodes());
    let mut draft = other.draft();
    let (_, rack) = makes(&mut draft, "Loud", source, effects);
    let to_save = crate::racks::RackToSave::new(draft.records(), None, rack, None).unwrap();
    racks.save(to_save).unwrap();
    (racks, at)
}

/// An agent goes the same way as the window. What it hears first is what the edit's earlier steps leave there.
#[test]
fn what_an_agent_puts_in_the_place_of_a_sound_is_no_louder_either() {
    let pushes: Set = &[("push", 24.0)];
    let (racks, at) = saves("agents-racks", ("saw", 0.0), &[("limiter", pushes)]);
    let mut song = Song::new(translator::nodes());
    let mut draft = song.draft();
    let (track, _) = makes(&mut draft, "Old", ("tone", -10.0), &[]);
    plays(&mut draft, track);
    let steps = draft.done().0;
    done(&mut song, steps);
    let mut open = OpenSong::new(song, Moves::Steps);
    open.has_racks(racks);
    // However slow this computer is.
    open.times_to_compare = Some([Duration::from_secs(600); 2]);
    asks(&mut open, tools::look, json!({}));
    asks(
        &mut open,
        tools::edit,
        json!({"steps": [{"set": {"old/tone.level": "-30 dB"}}]}),
    );
    let quiet = loud(&open, &open.stage.song().records().clone(), track, true);
    asks(
        &mut open,
        tools::edit,
        json!({"steps": [{"set": {"old/tone.level": "-10 dB"}}]}),
    );
    // Turned down in the very edit that swaps it.
    let steps = json!({"steps": [
        {"set": {"old/tone.level": "-30 dB"}},
        {"swap": "old", "saved": "Loud"}
    ]});
    let says = asks(&mut open, tools::edit, steps);
    assert!(
        says.contains("dB lower than it was saved, to be no louder than"),
        "{says}"
    );
    let new = loud(&open, &open.stage.song().records().clone(), track, true);
    assert!(
        (quiet - 6.0..=quiet + 1.05).contains(&new),
        "{quiet} and then {new}"
    );
    // Beside another sound nobody measures it, and it goes down as far as a new one begins.
    let says = asks(
        &mut open,
        tools::edit,
        json!({"steps": [{"add": "rack", "saved": "Loud", "to": "old"}]}),
    );
    assert!(
        says.contains("dB lower, so it comes in no louder"),
        "{says}"
    );
    let _ = std::fs::remove_dir_all(&at);
}

/// A loud track is sent into one whose limiter holds it. An agent puts a saved rack in that one's place, twice, and is told what
/// stays. One undo each brings it all back.
#[test]
fn what_another_track_goes_through_stays_once_and_an_agent_is_told() {
    let (racks, at) = saves("agents-racks-sent", ("tone", -10.0), &[]);
    let (song, track) = with_a_sent_track();
    let mut open = OpenSong::new(song, Moves::Steps);
    open.has_racks(racks);
    // However slow this computer is.
    open.times_to_compare = Some([Duration::from_secs(600); 2]);
    asks(&mut open, tools::look, json!({}));
    let all = |open: &OpenSong| -> Vec<_> {
        let all = open.stage.song().records().iter();
        all.map(|(id, one)| (id, one.clone())).collect()
    };
    let first = all(&open);
    let old = loud(&open, &open.stage.song().records().clone(), track, true);
    let swaps = json!({"steps": [{"swap": "old", "saved": "Loud"}]});
    let tells = "limiter stays, because sound from another track goes through it";
    for nth in 0..2 {
        let says = asks(&mut open, tools::edit, swaps.clone());
        println!("{says}");
        assert_eq!(says.contains(tells), nth == 0, "{says}");
        let song = open.stage.song().records().clone();
        let limiters = song.of(Kind::Node).filter(|(_, node)| {
            let is = node.get("is").and_then(Value::text);
            is == Some("limiter") && node.owner() == Some(track)
        });
        assert_eq!(limiters.count(), 1);
        let new = loud(&open, &song, track, true);
        assert!(new <= old + 6.1, "{old} and then {new}");
    }
    for _ in 0..2 {
        asks(&mut open, tools::undo, json!({}));
    }
    assert!(all(&open) == first);
    let _ = std::fs::remove_dir_all(&at);
}

/// A Follow in the rack that goes holds the loud Pad down. It hears a third track, or the old sound in its rack. Pad is no louder once
/// a saved rack is there, nor after another one. Two undos bring it all back.
#[test]
fn what_holds_another_track_down_stays_when_its_rack_is_replaced() {
    holds_down("agents-racks-holds", false);
    holds_down("agents-racks-holds-itself", true);
}

fn holds_down(folder: &str, hears_its_own: bool) {
    let (racks, at) = saves(folder, ("tone", -10.0), &[]);
    let mut song = Song::new(translator::nodes());
    let mut draft = song.draft();
    let (old, rack) = makes(&mut draft, "Old", ("tone", -20.0), &[]);
    let (pad, _) = makes(&mut draft, "Pad", ("saw", 0.0), &[]);
    let (drone, _) = makes(&mut draft, "Drone", ("saw", 0.0), &[]);
    for track in [old, pad, drone] {
        plays(&mut draft, track);
    }
    let add = AddNode {
        place: Place::In(old),
        is: "follow".into(),
        name: "Holds".into(),
        box_name: String::new(),
        set: vec![("gain".into(), 24.0.into())],
    };
    let follow = draft.add_node(add).unwrap().node;
    draft.step(Step::set(follow, "rack", rack)).unwrap();
    let level = draft.records().own_node(pad, Part::Level).unwrap();
    let its_own = draft.records().naming_of(rack, Kind::Node).find(|id| {
        let is = draft.records().value(*id, "is");
        is == Some("notes".into())
    });
    let mut hears = vec![("to", follow.into()), ("into", "trigger".into())];
    match hears_its_own {
        true => hears.push(("from", Value::Id(its_own.unwrap()))),
        false => hears.extend([("from", Value::Id(drone)), ("tap", "raw".into())]),
    }
    let holds = vec![
        ("from", Value::Id(follow)),
        ("to", level.into()),
        ("into", "level".into()),
        ("amount", (-40.0).into()),
    ];
    for cable in [hears, holds] {
        let id = draft.new_id(Kind::Cable);
        draft.step(Step::make(id, cable)).unwrap();
    }
    let steps = draft.done().0;
    done(&mut song, steps);
    let mut open = OpenSong::new(song, Moves::Steps);
    open.has_racks(racks);
    // However slow this computer is.
    open.times_to_compare = Some([Duration::from_secs(600); 2]);
    asks(&mut open, tools::look, json!({}));
    let first = open.stage.song().records().clone();
    let was = loud(&open, &first, pad, true);
    let swaps = json!({"steps": [{"swap": "old", "saved": "Loud"}]});
    let mut louder = vec![];
    for _ in 0..2 {
        println!("{}", asks(&mut open, tools::edit, swaps.clone()));
        let song = open.stage.song().records().clone();
        louder.push(loud(&open, &song, pad, true) - was);
    }
    println!("Hears its own {hears_its_own}: Pad was at {was} LUFS, and is louder by {louder:?}");
    for _ in 0..2 {
        asks(&mut open, tools::undo, json!({}));
    }
    assert!(*open.stage.song().records() == first);
    let _ = std::fs::remove_dir_all(&at);
    // The new rack may be up to 1 dB quieter or louder, so the Follow holds Pad that much less or more.
    assert!(louder.iter().all(|by| by.abs() < 3.0), "{louder:?}");
}

/// Noise behind a usual Filter, with a clip that plays.
fn filtered_noise() -> (OpenSong, Id) {
    let mut song = Song::new(translator::nodes());
    let mut draft = song.draft();
    let track = draft.add_track(AddTrack {
        name: "Old".into(),
        ..AddTrack::default()
    });
    let track = track.unwrap();
    let mut add = |place, is: &str, name: &str, set: &[(&str, f64)]| {
        let set = set
            .iter()
            .map(|(name, to)| (name.to_string(), (*to).into()));
        let add = AddNode {
            place: Place::In(place),
            is: is.into(),
            name: name.into(),
            box_name: String::new(),
            set: set.collect(),
        };
        draft.add_node(add).unwrap().node
    };
    let around = add(track, "notes", "Voice", &[]);
    add(around, "noise", "Hiss", &[("level", -15.0)]);
    add(around, "filter", "Dark", &[("cutoff", 400.0)]);
    plays(&mut draft, track);
    let steps = draft.done().0;
    done(&mut song, steps);
    (OpenSong::new(song, Moves::Steps), track)
}

/// An agent waits until it's measured, on the song with the steps before it done.
#[test]
fn an_agents_sound_is_no_louder_than_one_behind_a_filter() {
    let (mut open, track) = filtered_noise();
    open.times_to_compare = Some([Duration::from_secs(600); 2]);
    asks(&mut open, tools::look, json!({}));
    let first = open.stage.song().records().clone();
    let was = loud(&open, &first, track, true);
    // At 2 kHz it's 9 LU louder than at 400 Hz.
    for (steps, more) in [
        (json!([{"swap": "old", "is": "saw"}]), false),
        (
            json!([{"set": {"old/dark.cutoff": "2 kHz"}}, {"swap": "old", "is": "saw"}]),
            true,
        ),
        (json!([{"swap": "old", "sound": "Snare"}]), false),
    ] {
        let says = asks(&mut open, tools::edit, json!({"steps": steps}));
        assert!(!says.contains("couldn't be measured"), "{says}");
        let song = open.stage.song().records().clone();
        if steps[0]["sound"].is_null() {
            let now = loud(&open, &song, track, true) - was;
            println!("{steps}: {now:+.1} LU");
            let range = if more { 2.0..14.0 } else { -6.0..3.0 };
            assert!(range.contains(&now), "{steps}: {now}");
        } else {
            assert!(says.contains(" dB lower than by itself"), "{says}");
        }
        asks(&mut open, tools::undo, json!({}));
        assert!(*open.stage.song().records() == first, "one undo");
    }
}

/// A sound that swells in the place of a short one hardly gets going on its notes, so as loud as that it'd be a shock on the first
/// long one. It stops 12 dB above its level on a new track.
#[test]
fn a_slow_sound_on_short_notes_is_no_shock_on_a_long_one() {
    let beats = Ticks::from_quarters;
    let mut song = Song::new(translator::nodes());
    let mut draft = song.draft();
    let (track, _) = makes(&mut draft, "Old", ("saw", 0.0), &[]);
    let notes = (0..64).map(|n| NewNote {
        at: beats(f64::from(n) / 2.0),
        pitch: 48,
        len: beats(0.1),
        vel: 100,
    });
    let clip = NewClip {
        name: "Short".into(),
        repeats: beats(32.0),
        from: Ticks(0),
        notes: notes.collect(),
        curves: vec![],
        signature: None,
        to: ClipAt::Song {
            track,
            at: Ticks(0),
            long: Some(beats(32.0)),
        },
    };
    draft.put_clip(clip).unwrap();
    let steps = draft.done().0;
    done(&mut song, steps);
    let mut open = OpenSong::new(song, Moves::Steps);
    open.times_to_compare = Some([Duration::from_secs(600); 2]);
    asks(&mut open, tools::look, json!({}));
    let first = open.stage.song().records().clone();
    let was = loud(&open, &first, track, true);
    let swap = json!({"swap": "old", "is": "notes", "name": "Slow", "set": {"attack": "2000 ms"}, "inside": [{"is": "saw"}]});
    println!("{}", asks(&mut open, tools::edit, json!({"steps": [swap]})));
    let song = open.stage.song().records().clone();
    let saw = song.of(Kind::Node).find(|(_, node)| {
        let is = node.get("is").and_then(Value::text);
        is == Some("saw")
    });
    let level = song.value(saw.unwrap().0, "set.level").unwrap();
    let level = level.number().unwrap();
    assert_eq!(level, listed("saw").unwrap() + MOST_ABOVE);
    // Four bars of one note.
    let long = What::Note {
        track,
        pitch: 48,
        velocity: 100,
        long: beats(16.0),
    };
    let heard = |song: &Records| {
        let mut rendering = open.to_hear_in(song.clone(), long.clone()).begin().unwrap();
        tools::loudness(&mut rendering, Ticks(0)).unwrap().unwrap()
    };
    let short = loud(&open, &song, track, true) - was;
    let (old, new) = (heard(&first), heard(&song));
    println!(
        "On its notes {short:+.1} LU. A long one is at {new:.1} LUFS: {:+.1} LU from the short ones before, {:+.1} LU from a long one of the old sound",
        new - was,
        new - old
    );
    assert!(short <= 1.0, "{short}");
    assert!(new <= old + 1.0, "{new}, and {old} before");
}

/// Then it's done all the same, 12 dB lower, and says so. A private try never measures.
#[test]
fn what_cant_be_measured_comes_in_lower_and_is_never_refused() {
    let swap = json!([{"swap": "old", "is": "saw"}]);
    let guess = "couldn't be measured, so Old/Saw may be quieter than it was";
    let level = |open: &OpenSong| {
        let song = open.stage.song().records();
        let saw = song
            .of(Kind::Node)
            .find(|(_, node)| node.get("is").and_then(Value::text) == Some("saw"));
        song.value(saw.unwrap().0, "set.level")
            .and_then(|level| level.number())
    };
    // Something else is being rendered all the while.
    let (mut open, _) = filtered_noise();
    open.times_to_compare = Some([Duration::ZERO; 2]);
    let (goes_on, waits) = channel::<()>();
    open.renders()
        .unwrap()
        .ask(move || waits.recv().unwrap_or_default());
    asks(&mut open, tools::look, json!({}));
    let says = asks(&mut open, tools::edit, json!({"steps": swap}));
    assert!(says.contains(guess), "{says}");
    // The Noise counts as -15 + 0.4 - 12 LUFS, and a Saw is 3.5 quieter than its level says.
    assert_eq!(level(&open), Some(-23.1));
    drop(goes_on);

    let (mut open, _) = filtered_noise();
    asks(&mut open, tools::look, json!({}));
    let says = asks(
        &mut open,
        tools::edit,
        json!({"try": "bright", "steps": swap}),
    );
    assert!(says.contains(guess), "{says}");
}

/// While the song plays and it lands later, it's measured with what's playing now, and is one edit.
#[test]
fn a_swap_that_lands_later_is_measured_when_its_asked() {
    let (mut open, track) = filtered_noise();
    open.times_to_compare = Some([Duration::from_secs(600); 2]);
    asks(&mut open, tools::look, json!({}));
    let first = open.stage.song().records().clone();
    let was = loud(&open, &first, track, true);
    open.stage.play();
    let edit = json!({"steps": [{"swap": "old", "is": "saw"}], "when": "bar 5"});
    let says = asks(&mut open, tools::edit, edit);
    assert!(!says.contains("couldn't be measured"), "{says}");
    assert!(*open.stage.sound() == first, "it waits: {says}");
    let song = open.stage.song().records().clone();
    let now = loud(&open, &song, track, true) - was;
    assert!((-6.0..3.0).contains(&now), "{now}");
}

/// An agent's swap waits for its bar, and a person sends a loud track through the limiter that it would take away (#2211).
#[test]
fn a_track_sent_in_while_a_saved_rack_waits_is_not_louder_on_its_bar() {
    let (racks, at) = saves("agents-racks-waiting", ("tone", -10.0), &[]);
    let (mut song, old, hum) = with_a_loud_track();
    // Nothing of Hum is heard until it's sent in.
    let ways = song.records().naming_of(Id::MAIN, Kind::Cable);
    let own = |id: &Id| {
        let from = song.records().value(*id, "from");
        from.and_then(|from| song.records().track_of(from.id()?)) == Some(hum)
    };
    let ways: Vec<Step> = ways.filter(own).map(Step::Remove).collect();
    assert_eq!(ways.len(), 1);
    done(&mut song, ways);
    let mut open = OpenSong::new(song, Moves::Steps);
    open.has_racks(racks);
    // However slow this computer is.
    open.times_to_compare = Some([Duration::from_secs(600); 2]);
    asks(&mut open, tools::look, json!({}));
    let before = json!({"steps": [{"set": {"old.level": -1}}]});
    asks(&mut open, tools::edit, before);
    let newest = |open: &OpenSong| open.stage.song().since(0).next_back().unwrap().number;
    let before = newest(&open);
    open.play().unwrap();
    let highest = |open: &mut OpenSong, samples: usize| {
        let mut highest = 0f32;
        let took = open.go_on(samples, |piece| {
            let all = piece.iter().flatten();
            highest = all.fold(highest, |most, x| most.max(x.abs()));
        });
        took.unwrap();
        highest
    };
    highest(&mut open, 24_000);
    let swap = json!({"when": "bar 2", "steps": [{"swap": "old", "saved": "Loud"}]});
    println!("{}", asks(&mut open, tools::edit, swap));
    let swap = newest(&open);
    let steps = open.make_steps(|song| {
        let mut draft = song.draft();
        sends(&mut draft, hum, old);
        draft.done().0
    });
    let person = Who::new("p1");
    let sent = open.edit(steps, Ask::person(By::new(&person, 0, 1)));
    let sent = sent.unwrap().unwrap().number;
    let until = highest(&mut open, 70_000);
    let after = highest(&mut open, 48_000);
    println!("the highest sample is {until} until bar 2, and then {after}");
    assert!(until > 0.05 && after < until * 1.2, "{until}, then {after}");

    let says = asks(&mut open, |call| Ok(tools::news(call)), json!({}));
    println!("{says}");
    let tells = format!(
        "Your swap on Old (#{swap}) won't happen: Hum now goes through Old/limiter, which it would have taken away, so Hum could \
         have been suddenly louder. If you still want it, send that edit again: what Hum goes through then stays."
    );
    assert_eq!(says.trim_end(), tells);
    // A person's next undo takes back the send, and the agent's what it did before the swap.
    assert_eq!(open.stage.song().next_undo(&person).0, Some(sent));
    asks(&mut open, tools::undo, json!({}));
    let song = open.stage.song();
    assert!(song.undone_by(before).is_some() && song.undone_by(swap).is_some());
    let _ = std::fs::remove_dir_all(&at);
}

/// Old has two sources, one of them through a limiter that what's sent in goes through too. Plays already.
fn with_two_sources() -> (Stage, [Id; 4]) {
    let mut song = Song::new(translator::nodes());
    let mut draft = song.draft();
    let (old, _) = makes(&mut draft, "Old", ("tone", -20.0), &[]);
    let (hum, _) = makes(&mut draft, "Hum", ("saw", 0.0), &[]);
    let low = draft.records().naming_of(old, Kind::Node).find(|id| {
        let is = draft.records().value(*id, "is");
        is == Some("notes".into())
    });
    let low = low.unwrap();
    let mut adds = |place, is: &str| {
        let add = AddNode {
            place,
            is: is.into(),
            name: is.into(),
            box_name: "Notes".into(),
            set: vec![],
        };
        draft.add_node(add).unwrap().node
    };
    adds(Place::In(old), "saw");
    let limiter = adds(Place::After(low), "limiter");
    let arrives = draft.records().own_node(old, Part::In).unwrap();
    let into = draft.records().nodes().get("limiter").unwrap().inputs[0];
    let cable = draft.new_id(Kind::Cable);
    let ends = [("from", arrives.into()), ("to", limiter.into())];
    let ends = ends.into_iter().chain([("into", into.into())]);
    draft.step(Step::make(cable, ends)).unwrap();
    plays(&mut draft, old);
    plays(&mut draft, hum);
    let steps = draft.done().0;
    done(&mut song, steps);
    let mut stage = Stage::new(song, 48_000.0);
    stage.play();
    stage.play_to(1_000);
    (stage, [old, hum, limiter, low])
}

/// One edit for this bar, or right now.
fn edits(stage: &mut Stage, who: &str, bar: Option<i64>, does: impl FnOnce(&mut SongDraft)) -> u64 {
    let steps = stage.make_steps(|song| {
        let mut draft = song.draft();
        does(&mut draft);
        draft.done().0
    });
    let by = By::new(&Who::new(who), 0, 1);
    let ask = match who {
        "p1" => Ask::person(by),
        _ => Ask::agent(by),
    };
    let ask = ask.at(bar.map_or(When::Now, When::AtBar));
    stage.edit(steps, ask).unwrap().unwrap().number
}

fn swaps(draft: &mut SongDraft, track: Id) -> Id {
    let swap = song::SwapInstrument {
        track,
        is: "tone".into(),
        name: "New".into(),
        box_name: "Notes".into(),
        set: vec![],
    };
    draft.swap_instrument(swap).unwrap().added.node
}

/// Which of them have been taken back.
fn undone(stage: &Stage, all: &[u64]) -> Vec<bool> {
    let all = all.iter();
    all.map(|n| stage.song().undone_by(*n).is_some()).collect()
}

#[test]
fn a_waiting_swap_gives_way_only_to_what_is_heard_through_its_effect_first() {
    // Who sends, for which bar, and whether the swap for bar 3 gives way.
    let cases = [
        ("p1", None, true),
        ("a1", None, true),
        ("a2", Some(2), true),
        ("a2", Some(3), false),
        ("a2", Some(4), false),
    ];
    for (who, bar, gives_way) in cases {
        let (mut stage, [old, hum, limiter, _]) = with_two_sources();
        let swap = edits(&mut stage, "a1", Some(3), |draft| {
            swaps(draft, old);
        });
        assert!(stage.song().records().get(limiter).is_none());
        let sent = edits(&mut stage, who, bar, |draft| sends(draft, hum, old));
        let all = undone(&stage, &[swap, sent]);
        assert_eq!(all, [gives_way, false], "{who} for {bar:?}");
        let told = stage.take_news().into_iter().find_map(|news| {
            let is_it = news.to == Who::new("a1") && news.number == swap;
            is_it.then_some(news.what)
        });
        let what = Told::GaveWay {
            sent: hum,
            effect: limiter,
            with: vec![],
        };
        assert_eq!(told, gives_way.then_some(what));
        // Past bar 5, so everything has landed.
        stage.play_to(5 * 96_000);
        assert!(stage.waiting().is_empty());
        assert_eq!(stage.sound().get(limiter).is_some(), gives_way);
        assert!(stage.sound() == stage.song().records());
    }
}

/// A later edit on the new sound, and a second swap of it, go along. Nothing does if a person's edit needs the swap too.
#[test]
fn a_swap_gives_way_with_all_that_needs_it() {
    let (mut stage, [old, hum, limiter, _]) = with_two_sources();
    let mut new = None;
    let first = edits(&mut stage, "a1", Some(3), |draft| {
        new = Some(swaps(draft, old));
    });
    let knob = edits(&mut stage, "a1", Some(4), |draft| {
        let set = Step::set(new.unwrap(), "set.level", -12.0);
        draft.step(set).unwrap();
    });
    let second = edits(&mut stage, "a1", Some(4), |draft| {
        swaps(draft, old);
    });
    let other = edits(&mut stage, "a1", Some(4), |draft| {
        draft.step(Step::set(hum, "name", "Hum 2")).unwrap();
    });
    let sent = edits(&mut stage, "p1", None, |draft| sends(draft, hum, old));
    let all = undone(&stage, &[first, knob, second, other, sent]);
    assert_eq!(all, [true, true, true, false, false]);
    let told = stage.take_news().into_iter().map(|news| news.what);
    let with: Vec<Vec<u64>> = told
        .filter_map(|what| match what {
            Told::GaveWay { with, .. } => Some(with),
            _ => None,
        })
        .collect();
    assert_eq!(with, [[knob, second]]);
    stage.play_to(5 * 96_000);
    assert!(stage.waiting().is_empty() && stage.sound().get(limiter).is_some());
    assert!(stage.sound() == stage.song().records());

    // The send needs the swap itself, so it isn't heard before that, and both land.
    let (mut stage, [old, hum, limiter, _]) = with_two_sources();
    let mut new = None;
    let swap = edits(&mut stage, "a1", Some(3), |draft| {
        new = Some(swaps(draft, old));
    });
    let sent = edits(&mut stage, "a1", Some(2), |draft| {
        sends(draft, hum, old);
        let set = Step::set(new.unwrap(), "set.level", -12.0);
        draft.step(set).unwrap();
    });
    assert_eq!(undone(&stage, &[swap, sent]), [false, false]);
    stage.play_to(5 * 96_000);
    assert!(stage.waiting().is_empty() && stage.sound().get(limiter).is_none());
    assert!(stage.sound() == stage.song().records());
}

/// Whoever removes the limiter by name has chosen that. A swap that's brought back for a bar gives way like any other.
#[test]
fn a_removed_limiter_still_goes_and_a_redone_swap_gives_way() {
    let (mut stage, [old, hum, limiter, _]) = with_two_sources();
    let removes = edits(&mut stage, "a1", Some(3), |draft| {
        draft.take_out(limiter).unwrap();
    });
    let sent = edits(&mut stage, "p1", None, |draft| sends(draft, hum, old));
    assert_eq!(undone(&stage, &[removes, sent]), [false, false]);

    let (mut stage, [old, hum, limiter, _]) = with_two_sources();
    let swap = edits(&mut stage, "a1", None, |draft| {
        swaps(draft, old);
    });
    let by = || By::new(&Who::new("a1"), 0, 1);
    let now = Ask::agent(by()).at(When::Now);
    let back = stage.undo(swap, now).unwrap().number;
    let later = Ask::agent(by()).at(When::AtBar(3));
    let again = stage.undo(back, later).unwrap().number;
    edits(&mut stage, "p1", None, |draft| sends(draft, hum, old));
    assert_eq!(undone(&stage, &[again]), [true]);
    stage.play_to(4 * 96_000);
    assert!(stage.sound().get(limiter).is_some());
    assert!(stage.sound() == stage.song().records());
}

/// While a swap waits for its bar, something else happens to the Follow on another track that will hear the new sound.
#[test]
fn what_a_waiting_swap_will_trigger_can_still_change() {
    for what in [
        "nothing",
        "undone",
        "removed",
        "disconnected",
        "swapped again",
    ] {
        let (mut stage, [old, hum, _, low]) = with_two_sources();
        let mut follow = None;
        edits(&mut stage, "a1", None, |draft| {
            let add = AddNode {
                place: Place::In(hum),
                is: "follow".into(),
                name: "Holds".into(),
                box_name: String::new(),
                set: vec![],
            };
            let node = draft.add_node(add).unwrap().node;
            let cable = draft.new_id(Kind::Cable);
            let ends = [("from", low.into()), ("to", node.into())];
            let ends = ends.into_iter().chain([("into", "trigger".into())]);
            draft.step(Step::make(cable, ends)).unwrap();
            follow = Some(node);
        });
        let follow = follow.unwrap();
        let hears = |song: &Records| -> Vec<Id> {
            let cables = song.naming_of(follow, Kind::Cable);
            cables
                .filter_map(|id| song.value(id, "from")?.id())
                .collect()
        };
        let swap = edits(&mut stage, "a1", Some(3), |draft| {
            swaps(draft, old);
        });
        assert_eq!(hears(stage.sound()), [low], "{what}");
        let new = hears(stage.song().records());
        assert!(new.len() == 1 && new != [low], "{what}: {new:?}");
        match what {
            "undone" => {
                let ask = Ask::agent(By::new(&Who::new("a1"), 0, 1));
                stage.undo(swap, ask.at(When::Now)).unwrap();
            }
            "removed" => {
                edits(&mut stage, "p1", None, |draft| {
                    draft.take_out(follow).unwrap()
                });
            }
            "disconnected" => {
                edits(&mut stage, "p1", None, |draft| {
                    let cable = draft.records().naming_of(follow, Kind::Cable).next();
                    draft.step(Step::Remove(cable.unwrap())).unwrap();
                });
            }
            "swapped again" => {
                edits(&mut stage, "a1", Some(4), |draft| {
                    swaps(draft, old);
                });
            }
            _ => {}
        }
        stage.play_to(5 * 96_000);
        assert!(stage.waiting().is_empty(), "{what}");
        assert!(stage.sound() == stage.song().records(), "{what}");
        let at_last = hears(stage.sound());
        match what {
            "nothing" => assert_eq!(at_last, new),
            "undone" => assert_eq!(at_last, [low]),
            "swapped again" => assert!(at_last.len() == 1 && at_last != new, "{at_last:?}"),
            _ => assert_eq!(at_last, [], "{what}"),
        }
    }
}

/// Pad is held down by the Kick's own box. Another instrument on Kick holds it down as well, by hand at once and from an agent on
/// its bar, also as a saved rack: as much as if Pad heard the whole track, which no swap touches. One undo brings it all back.
/// Kick is muted, which no trigger minds, so only Pad is heard.
#[test]
fn what_another_track_s_sound_holds_down_stays_down_with_another_instrument() {
    let follow: Set = &[("gain", 24.0)];
    let compressor: Set = &[("threshold", -40.0), ("ratio", 20.0)];
    let mut wrong = vec![];
    for (is, set) in [("follow", follow), ("compressor", compressor)] {
        for way in ["by hand", "by an agent", "a saved rack"] {
            let [box_s, track_s] = [false, true].map(|by_track| {
                let all = held_by_a_kick(is, set, by_track, way);
                let [was, now, back] = all;
                println!(
                    "{is}, hears the track {by_track}, {way}: {was:.1} dB, then {now:.1}, and undone {back:.1}"
                );
                all
            });
            let same = box_s.iter().zip(track_s).all(|(a, b)| (a - b).abs() < 1.0);
            if !same || (box_s[2] - box_s[0]).abs() > 1.0 {
                wrong.push(format!("{is}, {way}: {box_s:?}, and {track_s:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A note every half beat for eight bars, so that another instrument has one to begin with.
fn hits(draft: &mut SongDraft, track: Id) {
    let beats = Ticks::from_quarters;
    let note = |nth: i32| NewNote {
        at: beats(f64::from(nth) / 2.0),
        pitch: 48,
        len: beats(0.5),
        vel: 100,
    };
    let clip = NewClip {
        name: "Hits".into(),
        repeats: beats(32.0),
        from: Ticks(0),
        notes: (0..64).map(note).collect(),
        curves: vec![],
        signature: None,
        to: ClipAt::Song {
            track,
            at: Ticks(0),
            long: Some(beats(32.0)),
        },
    };
    draft.put_clip(clip).unwrap();
}

/// The highest Pad gets before the swap, after it, and once it's undone.
fn held_by_a_kick(is: &str, set: Set, by_track: bool, way: &str) -> [f64; 3] {
    let by_agent = way != "by hand";
    let (racks, at) = saves("agents-racks-kick", ("saw", 0.0), &[]);
    let mut song = Song::new(translator::nodes());
    let mut draft = song.draft();
    let (kick, rack) = makes(&mut draft, "Kick", ("saw", 0.0), &[]);
    let (pad, _) = makes(&mut draft, "Pad", ("tone", -40.0), &[]);
    plays(&mut draft, pad);
    hits(&mut draft, kick);
    let mute = draft.records().own_node(kick, Part::Mute).unwrap();
    draft.step(Step::set(mute, "set.mute", true)).unwrap();
    let holds = AddNode {
        place: Place::In(pad),
        is: is.into(),
        name: "Holds".into(),
        box_name: String::new(),
        set: set
            .iter()
            .map(|(name, to)| (name.to_string(), (*to).into()))
            .collect(),
    };
    let holds = draft.add_node(holds).unwrap().node;
    let its_own = draft.records().naming_of(rack, Kind::Node).next().unwrap();
    let mut cables: Vec<Vec<(&str, Value)>> =
        vec![vec![("to", holds.into()), ("into", "trigger".into())]];
    match by_track {
        true => cables[0].extend([("from", Value::Id(kick)), ("tap", "raw".into())]),
        false => cables[0].push(("from", Value::Id(its_own))),
    }
    if is == "follow" {
        let level = draft.records().own_node(pad, Part::Level).unwrap();
        cables.push(vec![
            ("from", Value::Id(holds)),
            ("to", level.into()),
            ("into", "level".into()),
            ("amount", (-40.0).into()),
        ]);
    }
    for cable in cables {
        let id = draft.new_id(Kind::Cable);
        draft.step(Step::make(id, cable)).unwrap();
    }
    let steps = draft.done().0;
    done(&mut song, steps);
    let mut open = OpenSong::new(song, Moves::Steps);
    open.has_racks(racks);
    // However slow this computer is.
    open.times_to_compare = Some([Duration::from_secs(600); 2]);
    asks(&mut open, tools::look, json!({}));
    let first = open.stage.song().records().clone();
    open.play().unwrap();
    let peak = |open: &mut OpenSong, samples: usize| {
        let mut highest = 0f32;
        let took = open.go_on(samples, |piece| {
            let all = piece.iter().flatten();
            highest = all.fold(highest, |most, x| most.max(x.abs()));
        });
        took.unwrap();
        20.0 * f64::from(highest.max(1e-5)).log10()
    };
    peak(&mut open, 48_000);
    let was = peak(&mut open, 48_000);
    if by_agent {
        let step = match way {
            "a saved rack" => json!({"swap": "kick", "saved": "Loud"}),
            _ => json!({"swap": "kick", "is": "saw"}),
        };
        let swap = json!({"when": "bar 3", "steps": [step]});
        println!("{}", asks(&mut open, tools::edit, swap));
        let waits = peak(&mut open, 90_000);
        assert!(
            (waits - was).abs() < 1.0,
            "{was}, and {waits} while it waits"
        );
        assert!(*open.stage.sound() == first);
    } else {
        let steps = open.make_steps(|song| {
            let mut draft = song.draft();
            let used = link::use_sound(
                &mut draft,
                &[],
                link::Of::Sound("saw"),
                kick,
                Fits::Reckoned,
            );
            assert!(used.is_ok());
            draft.done().0
        });
        let person = Ask::person(By::new(&Who::new("p1"), 0, 1));
        open.edit(steps, person).unwrap().unwrap();
    }
    peak(&mut open, 48_000);
    assert!(open.stage.sound().get(its_own).is_none());
    let now = peak(&mut open, 48_000);
    let number = open.stage.song().since(0).next_back().unwrap().number;
    let who = if by_agent { "a1" } else { "p1" };
    let by = By::new(&Who::new(who), 0, 1);
    let ask = if by_agent {
        Ask::agent(by)
    } else {
        Ask::person(by)
    };
    open.undo(number, ask).unwrap();
    assert!(*open.stage.song().records() == first);
    peak(&mut open, 96_000);
    let back = peak(&mut open, 48_000);
    let _ = std::fs::remove_dir_all(&at);
    [was, now, back]
}
