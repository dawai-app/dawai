//! `look` at `now`, and an outline of so many tracks that some only get a short line.
use super::*;
use crate::WhyFailed;
use song::Part;
use stage::Act;

const NAMES: [&str; 22] = [
    "Kick", "Snare", "Clap", "Hats", "Open hat", "Ride", "Shaker", "Toms", "Perc", "Sub", "Bass",
    "Stabs", "Chords", "Pad", "Strings", "Keys", "Pluck", "Lead", "Arp", "Choir", "Riser",
    "Impacts",
];

/// A song as large as a real one gets: 22 tracks, each with an instrument, five effects, a send, a curve and four clips.
fn full_song() -> (Made, Vec<Id>) {
    let mut made = Made::new();
    let hall = made.track("Hall", 100.0);
    let arrives = made.own(hall, Part::In);
    let mut tracks = vec![];
    for (n, name) in NAMES.iter().enumerate() {
        let track = made.track(name, n as f64);
        let voice = made.node(track, "notes", "Voice");
        let saw = made.node(voice, "saw", "Saw");
        let filter = made.node(voice, "filter", "Filter");
        made.joined(saw, filter, "sound");
        made.joined(filter, voice, "out");
        let layer = made.node(track, "notes", "Sub layer");
        let saw = made.node(layer, "saw", "Sub saw");
        let low = made.node(layer, "filter", "Sub filter");
        made.joined(saw, low, "sound");
        made.joined(low, layer, "out");
        let effects = [
            ("filter", "Tone shaping"),
            ("drive", "Warm drive"),
            ("compressor", "Glue compressor"),
            ("delay", "Tape echo"),
            ("squeeze", "Room squeeze"),
            ("drive", "Tape drive"),
            ("limiter", "Ceiling"),
        ];
        let mute = made.own(track, Part::Mute);
        let level = made.own(track, Part::Level);
        let mut layered = false;
        let mut before = voice;
        for (is, called) in effects {
            let node = made.node(track, is, called);
            made.joined(before, node, "sound");
            if !layered {
                made.joined(layer, node, "sound");
                layered = true;
            }
            before = node;
        }
        made.joined(before, mute, "sound");
        let feed = made.node(track, "feed", "Room");
        made.joined(level, feed, "sound");
        made.joined(feed, arrives, "sound");
        let mut first = None;
        for nth in 0..4 {
            let clip = made.clip(
                track,
                &format!("Part {nth}"),
                f64::from(nth) * 16.0,
                16.0,
                16.0,
            );
            made.note(clip, 0.0, 36);
            first.get_or_insert(clip);
        }
        made.make(
            Kind::Curve,
            [
                ("in", first.unwrap().into()),
                ("node", filter.into()),
                ("setting", "cutoff".into()),
            ],
        );
        tracks.push(track);
    }
    (made, tracks)
}

/// The line a track begins with, and what's indented under it.
fn said_of<'a>(reply: &'a str, name: &str) -> (&'a str, bool) {
    let start = format!("\n{name} (");
    let at = reply
        .find(&start)
        .unwrap_or_else(|| panic!("no {name}: {reply}"));
    let mut lines = reply[at + 1..].lines();
    let first = lines.next().unwrap();
    (
        first,
        lines.next().is_some_and(|next| next.starts_with("  ")),
    )
}

fn node_of(made: &Made, track: Id, name: &str) -> Id {
    let records = made.song().records();
    let mut all = records.of(Kind::Node).map(|(id, _)| id);
    let found =
        all.find(|id| records.track_of(*id) == Some(track) && records.name(*id) == Some(name));
    found.unwrap()
}

#[test]
fn an_outline_of_22_full_tracks_names_every_one() {
    let (made, _) = full_song();
    let mut seen = Seen::from_now(made.song());
    let outline = read_song(&made, &mut seen, false, &[], None).unwrap();
    println!("{} characters:\n{outline}", outline.chars().count());
    for name in NAMES.into_iter().chain(["Hall"]) {
        said_of(&outline, name);
    }
    assert!(!outline.contains("left out: "), "{outline}");
}

#[test]
fn a_track_that_someone_changed_keeps_its_lines_longest() {
    let (mut made, tracks) = full_song();
    let mut seen = Seen::from_now(made.song());
    // The last is the first to be shortened when nobody has changed anything.
    let last = tracks[21];
    let before = read_song(&made, &mut seen.clone(), false, &[], None).unwrap();
    assert!(!said_of(&before, "Impacts").1, "{before}");
    assert!(said_of(&before, "Kick").1, "{before}");
    assert!(before.contains("Some tracks have a short line"), "{before}");
    made.set(
        node_of(&made, last, "Warm drive"),
        "set.amount",
        12.0,
        "Robin",
    );
    let after = read_song(&made, &mut seen, false, &[], None).unwrap();
    assert!(said_of(&after, "Impacts").1, "{after}");
}

#[test]
fn a_short_line_says_what_s_wrong() {
    let (mut made, tracks) = full_song();
    let track = tracks[21];
    made.set(made.own(track, Part::Mute), "set.mute", true, "Robin");
    let drive = node_of(&made, track, "Warm drive");
    let empty = made.track("Empty", 50.0);
    let failed = [Failed {
        node: drive,
        why: WhyFailed::Stopped,
    }];
    let room = Room {
        cant_save: None,
        busy: None,
        tries: None,
        versions: None,
        stage: &made.stage,
        is_playing: false,
        volume: None,
        while_playing: true,
        failed: &failed,
        not_loaded: &[],
        chosen: None,
        at: made.stage.now().song,
        heard_up_to: made.stage.now().running,
        unheard: &[],
        here: &[],
        name_of: &name_of,
    };
    let mut seen = Seen::from_now(made.song());
    let outline = read(&room, &who("me"), &mut seen, &Asked::default()).unwrap();
    let (line, _) = said_of(&outline, "Impacts");
    for part in ["level 0 dB, muted, 4 clips", "Impacts/Warm drive failed"] {
        assert!(line.contains(part), "{part}: {line}");
    }
    let (line, _) = said_of(&outline, "Empty");
    let empty = made.song().records().name(empty).unwrap();
    assert!(
        line.contains("Nothing on it makes a sound yet"),
        "{empty}: {line}"
    );
}

/// What an agent writes over without knowing is what it was never shown.
#[test]
fn a_short_line_never_counts_as_having_seen_the_track() {
    let (mut made, tracks) = full_song();
    let filter = node_of(&made, tracks[21], "Filter");
    made.set(filter, "set.cutoff", 300.0, "Robin");
    // After a restart with nothing kept, only what a reply shows counts.
    let mut seen = Seen::forgotten(made.song());
    for at in [&[][..], &["now"][..]] {
        let says = read_song(&made, &mut seen, false, at, None).unwrap();
        assert!(at.is_empty() == says.contains("\nImpacts ("), "{says}");
        let unseen = seen.unseen(made.song(), &who("me"), filter, "set.cutoff");
        assert!(unseen.is_some(), "{at:?}");
    }
}

#[test]
fn now_has_what_s_going_on_and_counts_only_what_it_lists() {
    let mut desk = desk();
    let (filter, made) = (desk.song.filter, &mut desk.song.made);
    made.set(Id::SONG, "about", "Slow and dark.", "Robin");
    for n in 0..200 {
        made.set(filter, "set.cutoff", 100.0 + f64::from(n), "Robin");
    }
    // The last change, which doesn't fit in the first list.
    let level = made.own(desk.song.bass, Part::Level);
    made.set(level, "set.pan", 20.0, "Robin");
    let now = desk.look(&["now"]);
    assert!(now.starts_with("Night Bus: 120 bpm"), "{now}");
    assert!(now.contains("\nNot playing."), "{now}");
    assert!(
        now.contains("Changed by others since you last looked:"),
        "{now}"
    );
    assert!(now.contains("which your next look goes on with"), "{now}");
    assert!(now.contains("look {\"at\": [\"song\"]} shows it"), "{now}");
    for never in [
        "Slow and dark",
        "Macros:",
        "Sections:",
        "Sound: ",
        "level 0 dB",
    ] {
        assert!(!now.contains(never), "{never}: {now}");
    }
    let (me, song) = (who("me"), desk.song.made.song());
    assert!(!desk.seen.knows_about(song));
    assert!(desk.seen.unseen(song, &me, level, "set.pan").is_some());
    // The next one goes on where this one stopped, to the end.
    for _ in 0..20 {
        desk.look(&["now"]);
    }
    let song = desk.song.made.song();
    assert!(desk.seen.unseen(song, &me, level, "set.pan").is_none());
    assert!(
        desk.look(&["now"])
            .contains("Nobody else has changed anything")
    );
}

#[test]
fn now_comes_first_beside_what_else_is_asked_for() {
    let mut desk = desk();
    let says = desk.look(&["bass", "Now"]);
    assert!(says.starts_with("Night Bus: "), "{says}");
    let (now, bass) = says.split_once("\nBass (").unwrap();
    assert!(now.contains("Nobody else has changed anything"), "{says}");
    assert!(bass.contains("Sound: "), "{says}");
}

#[test]
fn now_says_what_a_track_plays_from_the_grid() {
    let mut desk = desk();
    let (made, clip) = (&mut desk.song.made, desk.song.idea);
    let ask = Ask::person(by("Robin"));
    let launch = vec![Act::Launch { clip }];
    made.stage.cue("launch", launch, ask).unwrap();
    let says = desk.look(&["now"]);
    assert!(says.contains("): plays "), "{says}");
}
