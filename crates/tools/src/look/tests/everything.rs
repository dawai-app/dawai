//! One song with something of everything in it, and all that `look` says about it.
use super::*;

fn everything() -> (Made, Seen) {
    let mut made = Made::new();
    made.set(Id::SONG, "name", "All of it", "Robin");
    let tempo = made.song().records().of(Kind::Tempo).next().unwrap().0;
    made.set(tempo, "then", "line", "Robin");
    let later = [
        ("at", quarters(32.0)),
        ("bpm", 140.0.into()),
        ("then", "hold".into()),
    ];
    made.make(Kind::Tempo, later);

    let sample = [
        ("name", "break".into()),
        ("file", "a.wav".into()),
        // From someone else's song: it has to stay on one line.
        ("source", "my\nbreak.wav".into()),
        ("rate", 44_100i64.into()),
        ("frames", 66_150i64.into()),
        ("channels", 2i64.into()),
    ];
    let sample = made.make(Kind::Sample, sample);
    let slices = [44_100i64, 0].map(|at| {
        let fields = [
            ("in", sample.into()),
            ("list", "slices".into()),
            ("set.at", at.into()),
        ];
        made.make(Kind::Entry, fields)
    });

    let drums = made.track("Drums", 1.0);
    let bass = made.track("Bass", 2.0);
    let group = made.track("Group", 3.0);
    let hall = made.track("Hall", 4.0);

    let kit = made.node(drums, "notes", "Kit");
    let hit = made.node(kit, "sampler", "Hit");
    made.joined(hit, kit, "out");
    made.joined(kit, made.own(drums, song::Part::Mute), "sound");
    // The second slice, which was made first.
    made.set(hit, "set.recording", slices[0], "Robin");
    for (order, name, note) in [(2.0, "Snare", 38i64), (1.0, "Kick", 36)] {
        let fields = [
            ("in", kit.into()),
            ("list", "rows".into()),
            ("order", order.into()),
            ("set.name", name.into()),
            ("set.note", note.into()),
        ];
        made.make(Kind::Entry, fields);
    }

    let voice = made.node(bass, "notes", "Voice");
    let saw = made.node(voice, "saw", "Saw");
    made.joined(saw, voice, "out");
    let filter = made.node(bass, "filter", "Filter");
    let squash = made.node(bass, "compressor", "Squash");
    made.joined(voice, filter, "sound");
    made.joined(filter, squash, "sound");
    made.joined(squash, made.own(bass, song::Part::Mute), "sound");
    made.set(squash, "on", false, "Robin");
    made.node(bass, "saw", "Spare");
    let out = made
        .song()
        .records()
        .naming_of(bass, Kind::Cable)
        .next()
        .unwrap();
    made.set(out, "to", group, "Robin");
    let feed = made.node(bass, "feed", "Hall");
    let tap = |tap: &'static str, from: Id, to: Id| {
        [
            ("from", from.into()),
            ("tap", tap.into()),
            ("to", to.into()),
        ]
    };
    let [from, tapped, to] = tap("before", bass, feed);
    made.make(Kind::Cable, [from, tapped, to, ("into", "sound".into())]);
    made.make(
        Kind::Cable,
        [("from", Value::Id(feed)), ("to", hall.into())],
    );
    let [from, tapped, to] = tap("after", drums, squash);
    made.make(Kind::Cable, [from, tapped, to, ("into", "trigger".into())]);
    let [from, tapped, to] = tap("after", drums, saw);
    let into = ("into", "tune".into());
    made.make(
        Kind::Cable,
        [from, tapped, to, into, ("amount", (-7.0).into())],
    );

    // On the timeline from bar 5 up to the start of bar 12.
    made.clip(bass, "Long", 16.0, 28.0, 16.0);
    // Only a clip in the grid has a signature of its own. Four bars of 7/8 are 14 quarter notes.
    let row = made.make(Kind::Row, [("name", "Row 1".into()), ("order", 1.0.into())]);
    let line = made.grid_clip(bass, "Line", row);
    let seven = [("top", 7i64), ("bottom", 8)].map(|(field, to)| Step::set(line, field, to));
    let round = Step::set(line, "loop", quarters(14.0));
    made.edit(seven.into_iter().chain([round]).collect(), "Robin");
    for (at, pitch) in [(0.0, 36), (3.5, 38), (7.0, 40), (10.5, 41), (14.0, 43)] {
        made.note(line, at, pitch);
    }
    let curve = [
        ("in", line.into()),
        ("node", filter.into()),
        ("setting", "cutoff".into()),
    ];
    let curve = made.make(Kind::Curve, curve);
    for (at, value, then) in [
        (0.0, 400.0, "line"),
        (3.5, 900.0, "hold"),
        (7.0, 500.0, "line"),
        (10.5, 600.0, "hold"),
    ] {
        let point = [
            ("in", curve.into()),
            ("at", quarters(at)),
            ("value", value.into()),
            ("then", then.into()),
        ];
        made.make(Kind::Point, point);
    }

    let seen = Seen::from_now(made.song());
    let undone = made.set(filter, "set.kind", "High", "Kim");
    made.stage.undo(undone, Ask::person(by("Kim"))).unwrap();
    let steps = [drums, bass, group, hall].into_iter().flat_map(|track| {
        let level = made.own(track, song::Part::Level);
        [
            Step::set(level, "set.level", -3.0),
            Step::set(level, "set.pan", 10.0),
            Step::set(track, "colour", 5i64),
        ]
    });
    let steps = steps
        .chain([Step::set(filter, "set.cutoff", 700.0)])
        .collect();
    let mut titled = by("Robin");
    titled.title = Some("make room".into());
    made.stage.edit(steps, Ask::agent(titled)).unwrap();
    (made, seen)
}

#[test]
fn all_that_look_says_about_a_song_with_everything_in_it() {
    let (made, mut seen) = everything();
    let mut look = |at: &[&str], bars| read_song(&made, &mut seen, false, at, bars).unwrap();
    let mut all = vec![look(&[], None)];
    all.push(look(&["song", "samples", "drums", "bass", "group"], None));
    // Bar 2 of the clip begins on one note and point, and bar 3 on the next.
    all.push(look(&["bass/line"], Some("2")));
    // Long plays from 5|1 to 12|1.
    for bars in ["1-4", "5", "11", "12-20"] {
        let there = look(&["bass"], Some(bars)).contains("Bass/Long (");
        all.push(format!(
            "Bars {bars}: {there}, {}",
            look(&[], Some(bars)).contains("Clips: Long (")
        ));
    }
    let all = all.join("\n\n---\n\n");
    let says = include_str!("everything.txt");
    assert_eq!(all, says.trim_end(), "\n{all}");
}
