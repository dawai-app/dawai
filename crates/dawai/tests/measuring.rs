//! What a person has measured in the window. It has to be what `hear` says of the same bars, and never in anyone's way.
mod common;

use common::{Dawai, Place, until, window_secret};
use dawai::{Moves, OpenSong, test_song};
use link::{Dawai as _, FoundPush, Measured, Measurement, MeasurementIs, ToMeasure};
use serde_json::{Value as Json, json};
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use stage::{Ask, When};
use std::fs;
use std::time::Instant;
use time::Ticks;
use tools::Call;

#[path = "../../link/tests/common/window.rs"]
mod window;
use window::Window;

/// Two bars, or its clips go round until the end of this one.
fn open(last_bar: Option<i64>) -> OpenSong {
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
    if let Some(bar) = last_bar {
        let clips = open.stage().song().records().of(Kind::Clip);
        let long = Ticks::from_quarters(4.0 * bar as f64);
        let steps = clips.map(|(id, _)| Step::set(id, "for", long)).collect();
        edits(&mut open, steps);
    }
    open
}

fn edits(open: &mut OpenSong, steps: Vec<Step>) {
    let by = Ask::person(By::new(&Who::new("p1"), 0, 1));
    open.edit(steps, by).unwrap();
}

fn track(open: &OpenSong, name: &str) -> Id {
    let records = open.stage().song().records();
    let mut all = records.of(Kind::Track).map(|(id, _)| id);
    all.find(|id| records.name(*id) == Some(name)).unwrap()
}

fn ended(open: &OpenSong) -> Measurement {
    let now = || open.measurement().expect("there's one");
    until("it has ended", || !now().how.goes_on());
    now()
}

#[track_caller]
fn done(open: &OpenSong) -> Measured {
    match ended(open).how {
        MeasurementIs::Done(found) => *found,
        other => panic!("{other:?}"),
    }
}

/// What an agent's `hear` says of these bars.
fn hears(open: &mut OpenSong, bars: &str) -> String {
    hears_of(open, json!({ "bars": bars }))
}

fn hears_of(open: &mut OpenSong, fields: Json) -> String {
    let mut call = Call {
        by: &Who::new("Juniper"),
        name: "Juniper",
        is_new: true,
        fields: fields.as_object().unwrap(),
        here: &[],
        dawai: open,
    };
    let answer = tools::hear(&mut call).unwrap_or_else(|no| panic!("{no}"));
    answer(&|| Ok(())).unwrap_or_else(|no| panic!("{no}"))
}

fn rounded(x: f64, digits: f64) -> f64 {
    (x * digits).round() / digits + 0.0
}

/// That `hear` says each of these numbers.
#[track_caller]
fn is_what_hear_says(open: &OpenSong, found: &Measured, said: &str) {
    let mix = said.lines().find(|line| line.starts_with("Together, "));
    let mix = mix.unwrap();
    let tenths = |x: Option<f64>| rounded(x.expect("it's heard"), 10.0);
    let (loudness, peak) = (tenths(found.loudness), tenths(found.peak));
    let numbers = format!("loudness {loudness} LUFS, peak {peak} dB (");
    assert!(mix.contains(&numbers), "{numbers} in {said}");
    // From the numbers before rounding.
    let above = found.peak.unwrap() - found.loudness.unwrap();
    let side = match rounded(above, 10.0) < 0.0 {
        true => "below",
        false => "above",
    };
    let above = format!(" dB ({} dB {side} that), ", rounded(above.abs(), 10.0));
    assert!(mix.contains(&above), "{above} in {said}");
    let balance = found.balance.map(|x| match x {
        Some(x) => rounded(x, 1.0).to_string(),
        None => "none".into(),
    });
    let balance = format!("balance {}", balance.join(" "));
    assert!(mix.contains(&balance), "{balance} in {said}");
    let over = match found.over {
        0 => !mix.contains("over 0 dB"),
        many => mix.contains(&format!(", {many} sample")),
    };
    assert!(over, "{} in {said}", found.over);

    let records = open.stage().song().records();
    let name = |id: Id| records.name(id).unwrap();
    for track in &found.tracks {
        let begins = format!("{}: ", name(track.id));
        let mut lines = said.lines().filter(|line| line.starts_with(&begins));
        let line = lines.next().unwrap();
        assert_eq!(track.silent.is_some(), line.contains(": silent"), "{line}");
        if track.silent.is_none() {
            let notes = format!(", {} note", track.notes);
            assert!(line.contains(&notes), "{notes} in {line}");
        }
    }
    let clashes = found.clashes.as_ref().expect("two tracks are compared");
    let told = |line: &&str| line.contains(" Hz to ") || line.contains(" kHz to ");
    assert_eq!(said.lines().filter(told).count(), clashes.len(), "{said}");
    for clash in clashes {
        let [one, other] = clash.tracks.map(name);
        assert!(said.contains(&format!("\n{one} and {other}: ")), "{said}");
        // `hear` writes the first of them as a place: bar|beat.
        let quarters = clash.at[0].0.quarters();
        let (bar, beat) = ((quarters / 4.0).floor() + 1.0, quarters % 4.0 + 1.0);
        assert!(
            said.contains(&format!(" dB, at {bar}|{beat} to ")),
            "{said}"
        );
    }
}

#[test]
fn the_numbers_are_those_that_hear_gives() {
    let mut open = open(None);
    let number = open.measure(ToMeasure::WholeSong).unwrap();
    let found = done(&open);
    let is = open.measurement().unwrap();
    assert_eq!((is.number, is.bars), (number, (1, 2)));
    let newest = open.stage().song().since(0).next_back().unwrap().number;
    assert_eq!(
        (is.after, is.not_landed, is.missing),
        (newest, vec![], vec![])
    );
    let said = hears(&mut open, "1-2");
    is_what_hear_says(&open, &found, &said);

    // Muted, and from where the song is.
    let mute = {
        let records = open.stage().song().records();
        records.own_node(track(&open, "Tune"), Part::Mute).unwrap()
    };
    edits(&mut open, vec![Step::set(mute, "set.mute", true)]);
    open.jump(Ticks::from_quarters(6.0)).unwrap();
    open.measure(ToMeasure::FourBars).unwrap();
    let found = done(&open);
    assert_eq!(open.measurement().unwrap().bars, (2, 5));
    let of = |name| found.tracks.iter().find(|one| one.id == track(&open, name));
    assert_eq!(of("Tune").unwrap().silent, Some("muted"));
    assert_eq!(of("Bass").unwrap().silent, None);
    assert_eq!(found.clashes, None, "only one is heard");
    let said = hears(&mut open, "2-5");
    let tenths = rounded(found.loudness.unwrap(), 10.0);
    assert!(
        said.contains(&format!("Master: loudness {tenths} LUFS")),
        "{said}"
    );
}

#[test]
fn a_track_that_goes_nowhere_is_said_to() {
    let mut open = open(None);
    let bass = track(&open, "Bass");
    let records = open.stage().song().records();
    let cables = records.of(Kind::Cable);
    let out = cables.filter(|(_, cable)| {
        let end = |name| cable.get(name).and_then(Value::id);
        end("from") == Some(bass) && end("to") == Some(Id::MAIN)
    });
    let out: Vec<Step> = out.map(|(id, _)| Step::Remove(id)).collect();
    assert_eq!(out.len(), 1);
    edits(&mut open, out);
    open.measure(ToMeasure::WholeSong).unwrap();
    for one in done(&open).tracks {
        assert_eq!(one.goes_nowhere, one.id == bass);
        assert_eq!(one.silent, None, "it plays all the same");
    }
}

/// The song plays, and an agent's mute only lands at bar 2. It's in the song all the same, as in `hear`.
#[test]
fn it_says_what_waits_and_which_recording_is_missing() {
    let mut open = open(None);
    let bass = track(&open, "Bass");
    let records = open.stage().song().records();
    let mut nodes = records.of(Kind::Node);
    let is_box = |node: &song::Record| {
        let is = node.get("is").and_then(Value::text);
        is == Some("notes") && node.owner() == Some(bass)
    };
    let (notes, _) = nodes.find(|(_, node)| is_box(node)).unwrap();
    drop(nodes);
    let mute = records.own_node(bass, Part::Mute).unwrap();
    let steps = open.make_steps(|song| {
        let [sample, node, line] =
            [Kind::Sample, Kind::Node, Kind::Entry].map(|kind| song.new_id(kind));
        let sample_is: [(&str, Value); 5] = [
            ("name", "Rain".into()),
            ("file", "rain.wav".into()),
            ("rate", 48_000i64.into()),
            ("frames", 1_000i64.into()),
            ("channels", 2i64.into()),
        ];
        let node_is: [(&str, Value); 4] = [
            ("in", notes.into()),
            ("is", "sampler".into()),
            ("name", "Drops".into()),
            ("on", true.into()),
        ];
        let line_is: [(&str, Value); 4] = [
            ("in", node.into()),
            ("list", "samples".into()),
            ("order", 0.0.into()),
            ("set.sample", sample.into()),
        ];
        vec![
            Step::make(sample, sample_is),
            Step::make(node, node_is),
            Step::make(line, line_is),
        ]
    });
    edits(&mut open, steps);
    let newest = |open: &OpenSong| open.stage().song().since(0).next_back().unwrap().number;
    let adds = newest(&open);
    open.play().unwrap();
    let by = Ask::agent(By::new(&Who::new("a1"), 0, 1));
    let steps = vec![Step::set(mute, "set.mute", true)];
    open.edit(steps, by.at(When::AtBar(2))).unwrap();
    let mutes = newest(&open);
    open.measure(ToMeasure::WholeSong).unwrap();
    let found = done(&open);
    let is = open.measurement().unwrap();
    // The first of them waits for its recording.
    assert_eq!((is.after, is.not_landed), (mutes, vec![adds, mutes]));
    assert_eq!(is.missing, ["Rain"]);
    let its = found.tracks.iter().find(|one| one.id == bass);
    assert_eq!(its.unwrap().silent, Some("muted"));

    // And that's why a track is silent if it plays nothing else.
    let steps = json!({"steps": [
        {"add": "track", "name": "Drips"},
        {"add": "node", "is": "notes", "name": "Bowl", "to": "drips", "inside": [
            {"is": "sampler", "set": {"samples": [{"sample": "rain"}]}}
        ]},
        {"add": "clip", "to": "drips", "name": "Fall", "at": "1|1", "for": "1 bar", "notes": "1|1 C4 1"}
    ]});
    let mut asks = |fields: &Json, tool: fn(&mut Call) -> Result<String, tools::Refusal>| {
        let mut call = Call {
            by: &Who::new("Juniper"),
            name: "Juniper",
            is_new: true,
            fields: fields.as_object().unwrap(),
            here: &[],
            dawai: &mut open,
        };
        tool(&mut call).unwrap_or_else(|no| panic!("{no}"));
    };
    // An agent has to look before it may edit.
    asks(&json!({}), tools::look);
    asks(&steps, tools::edit);
    let drips = track(&open, "Drips");
    open.measure(ToMeasure::WholeSong).unwrap();
    let found = done(&open);
    let its = found.tracks.iter().find(|one| one.id == drips);
    assert_eq!(its.unwrap().silent, Some("not_loaded"));
}

#[test]
fn silence_has_no_loudness_and_no_peak() {
    let mut open = open(None);
    open.jump(Ticks::from_quarters(80.0)).unwrap();
    open.measure(ToMeasure::FourBars).unwrap();
    let found = done(&open);
    assert_eq!((found.loudness, found.peak, found.over), (None, None, 0));
    assert_eq!(found.balance, [None; 6]);
    assert!(found.tracks.iter().all(|one| one.silent == Some("no_clip")));
}

#[test]
fn an_agent_is_answered_meanwhile_and_cancelling_is_quick() {
    let mut open = open(Some(1_500));
    let first = open.measure(ToMeasure::WholeSong).unwrap();
    let is_going = |open: &OpenSong| matches!(open.measurement().unwrap().how, MeasurementIs::Going(done) if done > 0.0);
    until("it's under way", || is_going(&open));
    let said = hears(&mut open, "1");
    assert!(said.contains("Together, as it leaves Master: loudness "));
    assert!(
        is_going(&open),
        "it was over already, so this shows nothing"
    );

    // Another takes its place at once, and nothing that comes of the first is ever seen.
    let second = open.measure(ToMeasure::FourBars).unwrap();
    assert_ne!(first, second);
    assert!(!open.cancel_measure(first));
    assert_eq!(open.measurement().unwrap().number, second);
    done(&open);
    assert_eq!(open.measurement().unwrap().number, second);
    // One that has ended stays as it is.
    assert!(open.cancel_measure(second));
    done(&open);

    let third = open.measure(ToMeasure::WholeSong).unwrap();
    until("it's under way", || is_going(&open));
    let since = Instant::now();
    assert!(open.cancel_measure(third));
    assert_eq!(open.measurement().unwrap().how, MeasurementIs::Cancelled);
    // The next one's turn only comes once the work on it has stopped.
    open.measure(ToMeasure::FourBars).unwrap();
    done(&open);
    assert!(since.elapsed().as_secs() < 5, "{:?}", since.elapsed());
}

/// What was found for the song's aim, and the number of that.
fn finds_push(open: &mut OpenSong) -> (u64, FoundPush) {
    let number = open.measure(ToMeasure::Push).unwrap();
    match ended(open).how {
        MeasurementIs::Found(found) => (number, found),
        other => panic!("{other:?}"),
    }
}

fn set_push(open: &mut OpenSong, number: u64) -> Result<u64, String> {
    let by = Ask::person(By::new(&Who::new("p1"), 0, 1));
    let went = open.sets_push(number, by);
    let asked = went.map_err(|no| no.to_string())?;
    Ok(asked.expect("it's new").number)
}

fn limiter(open: &OpenSong) -> Id {
    open.stage().song().records().final_mix_louder().unwrap().0
}

fn push_of(open: &OpenSong) -> f64 {
    let records = open.stage().song().records();
    let push = records.value(limiter(open), "set.push");
    push.and_then(|push| push.number()).unwrap()
}

/// The song, with an aim that's a little louder than it is.
fn aims() -> (OpenSong, f64) {
    let mut open = open(None);
    open.measure(ToMeasure::WholeSong).unwrap();
    let aim = (done(&open).loudness.unwrap() + 3.0).round();
    edits(&mut open, vec![Step::set(Id::SONG, "aim", aim)]);
    (open, aim)
}

#[test]
fn the_push_is_the_one_that_hear_finds_and_setting_it_is_one_edit() {
    let (mut open, aim) = aims();
    let was = push_of(&open);
    let said = hears_of(&mut open, json!({"bars": "1-2", "aim": "song"}));
    let (number, found) = finds_push(&mut open);
    assert!(found.is_reached && (found.loudness - aim).abs() <= 0.1);
    let same = format!("+{} dB", found.push);
    assert!(said.contains(&same), "{same} in {said}");
    let is = open.measurement().unwrap();
    assert_eq!((is.aim, is.bars), (Some(aim), (1, 2)));
    assert_eq!(push_of(&open), was, "it's only found");

    let before = open.stage().song().since(0).count();
    let change = set_push(&mut open, number).unwrap();
    assert_eq!(open.stage().song().since(0).count(), before + 1);
    assert_eq!(push_of(&open), found.push);
    open.measure(ToMeasure::WholeSong).unwrap();
    let louder = done(&open).loudness.unwrap();
    assert!((louder - found.loudness).abs() < 1e-6, "{louder}");
    let by = Ask::person(By::new(&Who::new("p1"), 0, 1));
    open.undo(change, by).unwrap();
    assert_eq!(push_of(&open), was);
}

/// A push for another song than this one could be suddenly loud.
#[test]
fn a_push_is_not_set_once_it_is_cancelled_or_the_song_or_the_knob_has_moved() {
    let (mut open, _) = aims();
    let was = push_of(&open);
    let refused = |open: &mut OpenSong, number, why: &str| {
        let no = set_push(open, number).expect_err("it was set");
        assert!(no.contains(why), "{why} in {no}");
        assert_eq!(push_of(open), was);
    };

    // Cancelled just as it was found.
    let (number, _) = finds_push(&mut open);
    assert!(open.cancel_measure(number));
    refused(&mut open, number, "isn't there any more");

    let (number, _) = finds_push(&mut open);
    let records = open.stage().song().records();
    let level = records.own_node(track(&open, "Bass"), Part::Level).unwrap();
    edits(&mut open, vec![Step::set(level, "set.level", 6.0)]);
    refused(&mut open, number, "The song has changed");

    // A hand on it is no change yet.
    let (number, _) = finds_push(&mut open);
    let drag = Ask::person(By::new(&Who::new("p1"), 0, 1)).in_group("drag");
    let to = Step::set(limiter(&open), "set.push", was + 1.0);
    open.turns(vec![to], drag.clone()).unwrap();
    refused(&mut open, number, "has it right now");
    assert!(open.measure(ToMeasure::Push).is_err());
    open.gives_up(vec![(limiter(&open), "set.push".into())], drag);

    // Another has taken its place.
    let (number, _) = finds_push(&mut open);
    open.measure(ToMeasure::WholeSong).unwrap();
    refused(&mut open, number, "isn't there any more");
    let off = Step::set(limiter(&open), "on", false);
    edits(&mut open, vec![off]);
    let no = open.measure(ToMeasure::Push).unwrap_err();
    assert_eq!(no, "The limiter is off. Turn it on first");

    // The same for a rack that it's in.
    let id = limiter(&open);
    let steps = open.make_steps(|song| {
        let mut draft = song.draft();
        draft.step(Step::set(id, "on", true)).unwrap();
        let rack = draft.group(&[id], "Loud").unwrap();
        draft.switch_rack(rack, false).unwrap();
        draft.done().0
    });
    edits(&mut open, steps);
    let no = open.measure(ToMeasure::Push).unwrap_err();
    assert_eq!(no, "The limiter's rack “Loud” is off. Turn it on first");
}

/// A node that goes wrong as soon as it plays.
mod broken {
    use kit::*;
    node! {
        id: "test_broken", name: "Broken", about: "Only for tests.", takes: [sound], gives: Sound,
        settings: {}
    }
    pub struct State<const V: usize>;
    impl<const V: usize> Node<V> for State<V> {
        type Settings<'a> = Settings<'a, V>;
        fn new(_: SampleRate) -> Self {
            State
        }
        fn run(&mut self, _: &Settings<V>, io: &mut Io<V>) {
            io.sound = [Stereo::both(Wide::all(f32::NAN)); BLOCK];
        }
    }
}

#[test]
fn a_node_that_breaks_on_the_way_fails_it_and_is_named() {
    // So long that it would take minutes if it played on.
    let mut open = open(Some(1_500));
    let bass = track(&open, "Bass");
    let mute = open.stage().song().records().own_node(bass, Part::Mute);
    let (node, cable) = open.make_steps(|song| (song.new_id(Kind::Node), song.new_id(Kind::Cable)));
    let fields: [(&str, Value); 4] = [
        ("in", bass.into()),
        ("is", "test_broken".into()),
        ("name", "Grains".into()),
        ("on", true.into()),
    ];
    let ends: [(&str, Value); 3] = [
        ("from", node.into()),
        ("to", mute.unwrap().into()),
        ("into", "sound".into()),
    ];
    let steps = vec![Step::make(node, fields), Step::make(cable, ends)];
    edits(&mut open, steps);
    open.measure(ToMeasure::WholeSong).unwrap();
    let MeasurementIs::Failed { why, broke } = ended(&open).how else {
        panic!("it gave numbers");
    };
    assert_eq!(why, "Bass/Grains broke on the way");
    let broke = broke.unwrap();
    assert_eq!((broke.node, broke.track), (node, Some(bass)));
}

/// A real dawai and its window, up to another song. The new one is empty.
#[test]
fn a_window_asks_for_it_and_another_song_ends_it() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let greets = || {
        let mut window = Window::at(dawai.window, None).expect("it's let in");
        let whole = window.greet(&window_secret(&place.at("data")), None).1;
        (window, whole)
    };
    let (mut window, whole) = greets();
    assert_eq!(whole["measuring"], Json::Null);
    let ask = window.asks(json!({"is": "measure", "what": "4 bars"}));
    let answer = window.until(ask).pop().unwrap();
    let number = answer["measuring"].as_u64().expect("its number");
    let told = loop {
        let next = window.hear().expect("it goes on");
        let told = &next["measuring"];
        if next["is"] == "measuring"
            && !["waiting", "going"].contains(&told["how"].as_str().unwrap())
        {
            break told.clone();
        }
    };
    assert_eq!(
        (&told["how"], &told["measuring"]),
        (&"done".into(), &number.into())
    );
    assert_eq!(told["bars"], json!({"first": 1, "last": 4}));
    assert!(
        told["found"]["loudness"].as_f64().is_some_and(|x| x < 0.0),
        "{told}"
    );
    // Somebody who comes later is told as well.
    assert_eq!(greets().1["measuring"], told);

    let ask = window.asks(json!({"is": "measure", "what": "song"}));
    window.until(ask);
    window.asks(json!({"is": "new_song", "name": "Empty"}));
    while window.hear().is_some() {} // it's sent away, and comes back to the new song
    let (mut window, whole) = greets();
    assert_eq!(whole["measuring"], Json::Null);
    let ask = window.asks(json!({"is": "measure", "what": "song"}));
    let refused = window.until(ask).pop().unwrap();
    let why = "There's nothing on the timeline, so there's nothing to measure";
    assert_eq!(
        (&refused["is"], &refused["wrong"]),
        (&"refused".into(), &why.into())
    );
}

/// So many tracks, each with notes that go round for this many beats at 120.
fn large(tracks: usize, beats: f64) -> Song {
    let mut song = Song::new(translator::nodes());
    let by = || By::new(&Who::new("p1"), 0, 1);
    for order in 0..tracks {
        let (track, steps) = song.new_track(&format!("Track {order}"), 1, order as f64);
        song.edit(steps, by()).unwrap();
        let mute = song.records().own_node(track, Part::Mute).unwrap();
        let mut steps = vec![];
        let mut make = |kind, fields: Vec<(&'static str, Value)>| {
            let id = song.new_id(kind);
            steps.push(Step::make(id, fields));
            id
        };
        let mut node = |holder: Id, is: &'static str| {
            let fields = vec![
                ("in", holder.into()),
                ("is", is.into()),
                ("name", is.into()),
                ("on", true.into()),
            ];
            make(Kind::Node, fields)
        };
        let voices = node(track, "notes");
        let (saw, filter) = (node(voices, "saw"), node(voices, "filter"));
        for (from, to, into) in [
            (saw, filter, "sound"),
            (filter, voices, "out"),
            (voices, mute, "sound"),
        ] {
            let ends = vec![
                ("from", from.into()),
                ("to", to.into()),
                ("into", into.into()),
            ];
            make(Kind::Cable, ends);
        }
        let quarters = |n: f64| Value::from(Ticks::from_quarters(n));
        let clip = make(
            Kind::Clip,
            vec![
                ("in", track.into()),
                ("name", "Clip".into()),
                ("at", quarters(0.0)),
                ("for", quarters(beats)),
                ("loop", quarters(4.0)),
                ("from", quarters(0.0)),
            ],
        );
        for i in 0..4 {
            let note = vec![
                ("in", clip.into()),
                ("at", quarters(f64::from(i))),
                ("len", quarters(0.5)),
                ("pitch", (36 + order as i64 + 3 * i64::from(i)).into()),
                ("vel", 60i64.into()),
            ];
            make(Kind::Note, note);
        }
        song.edit(steps, by()).unwrap();
    }
    song
}

/// The most memory this program has had, in MB. Only Linux says.
fn most_memory() -> Option<u64> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with("VmHWM:"))?;
    let kilobytes: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kilobytes / 1_000)
}

/// All at once it would be 3.5 GB of sound. checks/deep/measuring-a-long-song runs it.
#[test]
#[ignore = "it takes two minutes"]
fn all_of_a_long_song_fits_in_memory() {
    let mut open = OpenSong::new(large(30, 600.0), Moves::Steps);
    let (before, since) = (most_memory(), Instant::now());
    open.measure(ToMeasure::WholeSong).unwrap();
    while matches!(
        open.measurement().unwrap().how,
        MeasurementIs::Waiting | MeasurementIs::Going(_)
    ) {
        assert!(since.elapsed().as_secs() < 600, "it takes too long");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let found = done(&open);
    assert!(found.loudness.is_some() && found.tracks.len() == 30);
    let more = before.zip(most_memory()).map(|(before, now)| now - before);
    println!(
        "30 tracks, 5 minutes: {:?}, {more:?} MB more",
        since.elapsed()
    );
    assert!(more.is_none_or(|more| more < 500), "{more:?} MB");
}
