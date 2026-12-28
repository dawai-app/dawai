use super::*;
use crate::Moves;
use song::{
    AddNode, AddTrack, By, ClipAt, Kind, NewClip, NewNote, Part, Place, Song, SongDraft, Value, Who,
};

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
        let mut compares = open.to_compare(1, &saved, track).unwrap();
        // However slow this computer is.
        compares.most = Duration::from_secs(600);
        let instead = compares.compares(&[], &|| true);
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
    let compares = open.to_compare(1, &Arc::new(saved), track).unwrap();
    // Something else is rendered first, for as long as this test likes.
    let (goes, waits) = channel::<()>();
    open.renders().unwrap().ask(move || {
        let _ = waits.recv();
    });
    let went = compares.compares(&[], &|| false);
    assert_eq!(went, Instead { track, lower: None });
    drop(goes);
}

#[test]
fn it_goes_down_until_its_no_louder() {
    let tries = |old: f64, room: Option<f64>, new: &dyn Fn(f64) -> f64| {
        let mut times = 0;
        let by = finds(old, room, |by| {
            times += 1;
            Some(new(by))
        });
        (by.unwrap(), times)
    };
    // It's quiet enough, or each dB does as much as it says.
    assert_eq!(tries(-20.0, None, &|by| -19.5 - by), (0.0, 1));
    assert_eq!(tries(-20.0, None, &|by| -12.0 - by), (8.0, 2));
    // A ceiling that's 6 dB over what comes.
    let (by, times) = tries(-20.0, None, &|by| -12.0 - (by - 6.0).max(0.0));
    assert!(times <= RENDERS);
    assert!(-12.0 - (by - 6.0).max(0.0) <= -19.0, "{by}");
    // The limiter at the end of the song held it back for the first dB.
    let (by, _) = tries(-25.5, None, &|by| (1.7 - by).min(0.5));
    assert!((26.2..28.2).contains(&by), "{by}");
    // The ceiling goes down by 23 dB. Then its sources have to go down by so many more before anything happens.
    for held in [0.0, 12.0, 24.0, 36.0, 48.0] {
        let under = |by: f64| -5.0 - by.min(23.0) - (by - 23.0 - held).max(0.0);
        for old in [-24.0, -28.5, -29.5, -33.0, -37.5, -45.0] {
            let (by, times) = tries(old, Some(23.0), &under);
            assert!(
                times <= RENDERS && (under(by) - old).abs() <= 1.01,
                "{held}, {old}: {by}"
            );
        }
    }
    // Whatever it does, nothing happens: then it's the furthest that was tried.
    assert!(tries(-20.0, None, &|_| -10.0).0 > 10.0);
    assert_eq!(finds(-20.0, None, |_| None), None);
}
