//! What a player is given, and what comes of what it gives back.

mod common;

use common::{LONG, ask, number, patient_helper, run, text, went, why};
use players::{
    Ask, Change, Gave, Moves, Note, Point, Runner, Setting, Stopped, Then, To, in_words,
};
use std::sync::Arc;

fn note(at: f64, pitch: f64, length: f64, velocity: f64) -> Note {
    Note {
        at,
        pitch,
        length,
        velocity,
    }
}

/// A clip with two notes, four beats long.
fn clip(inside: &str) -> Ask {
    Ask {
        to: To::Clip(vec![
            note(0.0, 60.0, 1.0, 100.0),
            note(2.5, 64.0, 0.5, 80.0),
        ]),
        ..ask(inside)
    }
}

/// A song with two tracks that have notes, and one that's empty.
fn song(inside: &str) -> Ask {
    let tracks = [
        ("Drums", vec![note(0.0, 36.0, 0.25, 110.0)]),
        ("Sub Bass", vec![note(1.0, 33.0, 2.0, 90.0)]),
    ];
    let mut tracks: Vec<_> = tracks
        .into_iter()
        .map(|(name, notes)| (name.to_string(), notes))
        .collect();
    tracks.push(("Chords".into(), vec![]));
    Ask {
        to: To::Song,
        tracks: tracks.into(),
        ..ask(inside)
    }
}

fn runner() -> Runner {
    Runner::new(patient_helper(), LONG)
}

fn notes(runner: &Runner, inside: &str) -> (Vec<Note>, Vec<(Change, usize)>) {
    let gave = run(runner, clip(inside)).unwrap_or_else(|e| panic!("{inside}: {e:?}"));
    (
        gave.notes.expect("notes"),
        gave.changed.into_iter().collect(),
    )
}

#[test]
fn a_clips_player_plays_notes() {
    let runner = runner();
    let (gave, changed) = notes(
        &runner,
        "return notes.map(x => ({...x, pitch: x.pitch + 12}))",
    );
    assert_eq!(
        gave,
        [note(0.0, 72.0, 1.0, 100.0), note(2.5, 76.0, 0.5, 80.0)]
    );
    assert_eq!(changed, []);
    // None is silence, and only `set` leaves what's written.
    assert_eq!(notes(&runner, "return []"), (vec![], vec![]));
    let gave = run(
        &runner,
        clip("return {set: {'bass/filter.cutoff': '400 Hz', 'bass/level.pan': -0.5}}"),
    );
    let set = vec![
        (
            "bass/filter.cutoff".into(),
            Moves::To(Setting::Text("400 Hz".into())),
        ),
        ("bass/level.pan".into(), Moves::To(Setting::Number(-0.5))),
    ];
    assert_eq!(
        gave,
        Ok(Gave {
            set,
            ..Gave::default()
        })
    );
}

#[test]
fn everything_is_given() {
    let runner = runner();
    let all = "return [n, bar, beats, key, notes === undefined, pitch('Ab1'), Object.keys(tracks)].join('|')";
    assert_eq!(
        text(run(
            &runner,
            Ask {
                to: To::Setting,
                ..song(all)
            }
        )),
        "7|25|4|C major|true|32|Drums,Sub Bass,Chords"
    );
    assert_eq!(
        why(went(&runner, "return pitch('H2')")).0,
        "pitch() takes a name such as \"Ab1\", from C-1 to G9, not this: H2"
    );
}

#[test]
fn a_setting_is_a_value_or_points() {
    let runner = runner();
    assert_eq!(went(&runner, "return n * 100"), number(700.0));
    assert_eq!(text(went(&runner, "return '400 Hz'")), "400 Hz");
    let points = "return [{at: 2, value: 5}, {at: 0, value: '1 kHz', then: 'line'}, {at: 3, value: 6, then: 'hold'}]";
    let point = |at, value, then| Point { at, value, then };
    let along = vec![
        point(0.0, Setting::Text("1 kHz".into()), Then::Line),
        point(2.0, Setting::Number(5.0), Then::Hold),
        point(3.0, Setting::Number(6.0), Then::Hold),
    ];
    assert_eq!(
        went(&runner, points),
        Ok(Gave {
            value: Some(Moves::Along(along)),
            ..Gave::default()
        })
    );
}

#[test]
fn capitals_dont_matter_in_a_tracks_name() {
    let runner = runner();
    let code = "const {drums} = tracks; const has = 'SUB BASS' in tracks && !('lead' in tracks) && Object.hasOwn(tracks, 'CHORDS'); \
                return {DRUMS: has ? drums : [], 'sub bass': tracks['sub Bass'], chords: undefined, set: {x: 1}}";
    let gave = run(&runner, song(code)).expect("it runs");
    let expected = vec![
        ("Drums".to_string(), vec![note(0.0, 36.0, 0.25, 110.0)]),
        ("Sub Bass".to_string(), vec![note(1.0, 33.0, 2.0, 90.0)]),
    ];
    assert_eq!(gave.tracks, expected);
    assert_eq!(gave.set.len(), 1);
    // All of them can be changed in place, copied or given back as they are.
    for code in [
        "tracks.DRUMS = []; return tracks",
        "const all = {...tracks}; all.Drums = []; return all",
    ] {
        let gave = run(&runner, song(code)).expect("it runs").tracks;
        let counts: Vec<_> = gave
            .iter()
            .map(|(name, notes)| (name.as_str(), notes.len()))
            .collect();
        assert_eq!(
            counts,
            [("Chords", 0), ("Drums", 0), ("Sub Bass", 1)],
            "{code}"
        );
    }
}

#[test]
fn a_track_that_isnt_there_is_an_error_that_lists_them() {
    let runner = runner();
    let says = "There's no track called lead. There are: Drums, Sub Bass, Chords.";
    for code in [
        "return {drums: tracks.lead}",
        "return {lead: []}",
        "tracks.lead = []; return tracks",
    ] {
        assert_eq!(why(run(&runner, song(code))).0, says, "{code}");
    }
    assert_eq!(
        why(went(&runner, "return tracks.lead")).0,
        "There's no track called lead. There are none."
    );
    // Names JavaScript itself uses are ordinary names here.
    let mut odd =
        song("return {['__proto__']: tracks['__PROTO__'], constructor: tracks.constructor}");
    let names = ["__proto__", "Constructor"];
    odd.tracks = names
        .map(|name| (name.to_string(), vec![note(0.0, 60.0, 1.0, 1.0)]))
        .to_vec()
        .into();
    let gave = run(&runner, odd).expect("it runs").tracks;
    assert_eq!(
        gave.iter()
            .map(|(name, notes)| (name.as_str(), notes.len()))
            .collect::<Vec<_>>(),
        [("__proto__", 1), ("Constructor", 1)]
    );
}

/// The chief architect's rule, on #139: what can be played is played, and what can't be heard is left out.
#[test]
fn odd_notes_are_put_right_and_counted() {
    let runner = runner();
    let one = |at: f64, pitch: f64, length: f64, velocity: f64| {
        let code = format!(
            "return [{{at: {at:?}, pitch: {pitch:?}, length: {length:?}, velocity: {velocity:?}}}]"
        );
        notes(&runner, &code)
    };
    let left_out = |why| (vec![], vec![(why, 1)]);
    // The first is in the loop and stays as it is, even past the loop's end.
    assert_eq!(
        one(3.99, 127.0, 9.0, 1.0),
        (vec![note(3.99, 127.0, 9.0, 1.0)], vec![])
    );

    // Ordinary rounding of velocity can't be heard, so it isn't counted. Somebody who thinks it goes to 1 is told.
    assert_eq!(
        one(0.0, 60.0, 1.0, 90.4),
        (vec![note(0.0, 60.0, 1.0, 90.0)], vec![])
    );
    assert_eq!(
        one(0.0, 60.0, 1.0, 127.4),
        (vec![note(0.0, 60.0, 1.0, 127.0)], vec![])
    );
    for velocity in [0.01, 0.4, 0.99] {
        let raised = (
            vec![note(0.0, 60.0, 1.0, 1.0)],
            vec![(Change::VelocityRaised, 1)],
        );
        assert_eq!(one(0.0, 60.0, 1.0, velocity), raised, "{velocity}");
    }
    assert_eq!(
        one(0.0, 60.0, 1.0, 140.5),
        (
            vec![note(0.0, 60.0, 1.0, 127.0)],
            vec![(Change::VelocityLowered, 1)]
        )
    );
    for velocity in [0.0, -0.4, -3.0] {
        assert_eq!(
            one(0.0, 60.0, 1.0, velocity),
            left_out(Change::NoVelocity),
            "{velocity}"
        );
    }
    for length in [0.0, -1.0] {
        assert_eq!(
            one(0.0, 60.0, length, 90.0),
            left_out(Change::NoLength),
            "{length}"
        );
    }
    assert_eq!(
        one(-0.25, 60.0, 1.0, 90.0),
        (
            vec![note(0.0, 60.0, 0.75, 90.0)],
            vec![(Change::CutAtTheStart, 1)]
        )
    );
    for (at, length) in [(-1.0, 1.0), (-2.0, 0.5)] {
        assert_eq!(
            one(at, 60.0, length, 90.0),
            left_out(Change::BeforeTheLoop),
            "{at}"
        );
    }
    for at in [4.0, 100.0] {
        assert_eq!(
            one(at, 60.0, 1.0, 90.0),
            left_out(Change::AfterTheLoop),
            "{at}"
        );
    }
    assert_eq!(
        one(0.0, 60.6, 1.0, 90.0),
        (
            vec![note(0.0, 61.0, 1.0, 90.0)],
            vec![(Change::PitchRounded, 1)]
        )
    );
    for pitch in [-1.0, 128.0, 127.5] {
        assert_eq!(
            one(0.0, pitch, 1.0, 90.0),
            left_out(Change::PitchTooFar),
            "{pitch}"
        );
    }
}

#[test]
fn what_was_put_right_is_said_in_words() {
    let gave = run(
        &runner(),
        clip("return [0, 0, 200, 0.7, 90].map(velocity => ({...notes[0], velocity}))"),
    )
    .expect("it runs");
    let said: Vec<_> = gave
        .changed
        .into_iter()
        .map(|(change, notes)| in_words(change, notes))
        .collect();
    assert_eq!(
        said,
        [
            "2 notes left out: velocity 0 or below",
            "1 note changed: velocity below 1, so it's 1. It goes from 1 to 127",
            "1 note changed: velocity above 127, so it's 127",
        ]
    );
    assert_eq!(gave.notes.map(|notes| notes.len()), Some(3));
}

#[test]
fn nonsense_is_an_error_that_says_what_and_where() {
    let runner = runner();
    let one = "at: 0, pitch: 60, length: 1, velocity: 90";
    let cases = [
        (
            "",
            "loop gave nothing back. For silence, return an empty list.",
        ),
        (
            "return 5",
            "A clip's player gives notes, or {notes, set}. This is 5.",
        ),
        (
            "return null",
            "A clip's player gives notes, or {notes, set}. This is null, NaN, undefined or endless.",
        ),
        (
            "return {bass: []}",
            "A clip's player gives notes, or {notes, set}. This also has bass.",
        ),
        (
            "return {notes: 'C4'}",
            "notes is a list, and this is \"C4\".",
        ),
        (
            "return {set: []}",
            "set is {\"track/node.setting\": value}, and this is a list.",
        ),
        (
            "return {set: {'a/b.c': true}}",
            "a/b.c in set needs a number, or text such as \"400 Hz\", and this is true.",
        ),
        (
            "return {set: {'a/b.c': []}}",
            "a/b.c in set is an empty list. It needs a value, or at least one point.",
        ),
        (
            "return {set: {'a/b.c': [{at: 0}]}}",
            "Point 1 of a/b.c in set has no value.",
        ),
        (
            "return {set: {'a/b.c': [{at: 0, value: 1, then: 'curve'}]}}",
            "Point 1 of a/b.c in set has a then that isn't \"hold\" or \"line\": \"curve\".",
        ),
        (
            "return [...notes, 60]",
            "Note 3 should be {at, pitch, length, velocity}, and this is 60.",
        ),
        (
            "return [{at: 0, pitch: 60, length: 1}]",
            "Note 1 has no velocity.",
        ),
        (
            &format!("return [{{{one}, pitch: 'Ab1'}}]"),
            "Note 1: pitch isn't a number, it's \"Ab1\". pitch(\"Ab1\") gives its number.",
        ),
        (
            &format!("return [{{{one}, at: 0 / 0}}]"),
            "Note 1: at isn't a number, it's null, NaN, undefined or endless.",
        ),
    ];
    for (code, says) in cases {
        assert_eq!(why(run(&runner, clip(code))).0, says, "{code}");
    }
    let songs = [
        (
            "return []",
            "A player on the song gives notes for each track, such as {bass: [...]}. This is a list.",
        ),
        (
            "return {drums: 1}",
            "Drums needs a list of notes, and this is 1.",
        ),
        (
            "return {drums: [], DRUMS: []}",
            "It gave notes for Drums twice. Capitals don't matter in a name.",
        ),
        ("return {drums: [{}]}", "Note 1 in Drums has no at."),
    ];
    for (code, says) in songs {
        assert_eq!(why(run(&runner, song(code))).0, says, "{code}");
    }
    assert_eq!(
        why(went(&runner, "return []")).0,
        "What loop gave is an empty list. It needs a value, or at least one point."
    );
    assert_eq!(why(went(&runner, "")).0, "loop gave nothing back.");
    for (code, says) in [
        ("function other() {}", "There's no function called loop."),
        (
            "async function loop() { return [] }",
            "loop can't be async: there's nothing here to wait for.",
        ),
    ] {
        assert_eq!(
            why(run(
                &runner,
                Ask {
                    code: code.into(),
                    ..ask("")
                }
            ))
            .0,
            says
        );
    }
    // And after all that, it still runs.
    assert_eq!(went(&runner, "return n"), number(7.0));
}

/// The player from plan/evidence/experiments/seven-tools/jobs.md, which changes every part.
#[test]
fn an_ordinary_player_gives_the_same_notes_from_the_same_seed() {
    let restless = "return {drums: tracks.drums.filter(x => x.pitch != 42 || random() > 0.25), 'sub bass': tracks['Sub Bass'].map(x => \
                    ({...x, pitch: x.pitch + (random() > 0.5 ? 12 : 0), velocity: x.velocity - Math.floor(random() * 15)}))}";
    let loops = |runner: Runner, seed| -> Vec<Result<Gave, Stopped>> {
        (1..=8)
            .map(|n| {
                run(
                    &runner,
                    Ask {
                        seed,
                        n,
                        ..song(restless)
                    },
                )
            })
            .collect()
    };
    let first = loops(runner(), 5);
    assert!(first.iter().all(Result::is_ok), "{first:?}");
    assert_eq!(loops(runner(), 5), first);
    assert_ne!(loops(runner(), 6), first);
}

#[test]
fn a_track_can_be_called_set() {
    let runner = runner();
    let named = |inside: &str| {
        let mut ask = song(inside);
        Arc::make_mut(&mut ask.tracks)[2].0 = "set".into();
        run(&runner, ask).expect("it runs")
    };
    let tracks = |gave: &Gave| {
        gave.tracks
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>()
    };
    let gave = named("return tracks");
    assert_eq!(
        (tracks(&gave), gave.set.len()),
        (vec!["Drums".into(), "Sub Bass".into(), "set".into()], 0)
    );
    // An object there is still settings.
    let gave = named("return {drums: [], set: {'a/b.c': 1}}");
    assert_eq!((tracks(&gave), gave.set.len()), (vec!["Drums".into()], 1));
}

/// What it costs to hand over a big song isn't the player's doing.
#[test]
fn a_big_song_never_stops_a_small_player() {
    let runner = runner();
    let mut ask = song("return {drums: tracks.drums.slice(0, 3)}");
    Arc::make_mut(&mut ask.tracks)[0].1 = (0..20_000)
        .map(|i| note(i as f64 / 5000.0, 42.0, 0.1, 90.0))
        .collect();
    for _ in 0..2 {
        assert_eq!(
            run(&runner, ask.clone()).expect("it runs").tracks[0]
                .1
                .len(),
            3
        );
    }
    // It can still take as much memory as beside a small song. How much that is depends on the system, so it's looked for.
    // It's taken all at once and never filled, so that it takes no time: a busy computer could use that up first.
    let fits = |song: &Ask, blocks: usize| {
        let code = format!("function loop() {{ new ArrayBuffer({blocks} * 65536); return {{}} }}");
        match run(
            &runner,
            Ask {
                code,
                ..song.clone()
            },
        ) {
            Ok(_) => true,
            Err(Stopped::Failed { message, .. }) if message.contains("16 MB of memory") => false,
            other => panic!("{blocks} blocks: {other:?}"),
        }
    };
    let small = song("");
    let (mut most, mut too_many) = (0, 300);
    while too_many - most > 1 {
        let blocks = (most + too_many) / 2;
        if fits(&small, blocks) {
            most = blocks
        } else {
            too_many = blocks
        }
    }
    // 20,000 notes take the room of about 50 blocks, so 10 fewer than fit still tells.
    assert!(most > 100, "only {most} fit beside a small song");
    assert!(
        fits(&ask, most - 10),
        "{most} fit beside a small song, and 10 fewer don't beside a big one"
    );
}

#[test]
fn a_loop_gives_5000_notes_at_most() {
    let runner = runner();
    let many = |notes: usize| format!("Array.from({{length: {notes}}}, () => note)");
    let note = "const note = {at: 0, pitch: 60, length: 1, velocity: 90};";
    let (most, more) = (many(5_000), many(5_001));
    let went = run(&runner, clip(&format!("{note} return {most}")));
    assert_eq!(went.expect("it runs").notes.map(|x| x.len()), Some(5_000));
    // All tracks together, and the points of settings with them.
    let (half, set) = (many(2_500), "set: {'a/b.c': [{at: 0, value: 1}]}");
    let both = |rest: &str| format!("{note} return {{drums: {half}, chords: {rest}, {set}}}");
    assert!(run(&runner, song(&both(&many(2_499)))).is_ok());
    let over = format!("{note} return {{drums: {half}, chords: {half}, 'sub bass': [note]}}");
    for ask in [
        clip(&format!("{note} return {more}")),
        clip(&format!("{note} return {{notes: {more}}}")),
        song(&over),
        song(&both(&half)),
    ] {
        let went = run(&runner, ask);
        assert_eq!(went, Err(Stopped::TooManyNotes(5_001)));
        let says = went.expect_err("too many").to_string();
        assert_eq!(
            says,
            "It gave 5,001 notes and points, and 5,000 is the most."
        );
    }
}

/// Somebody can add a second "Drums" in the middle of a performance.
#[test]
fn a_name_two_tracks_have_is_refused_only_when_its_used() {
    let runner = runner();
    for second in ["Drums", "DRUMS"] {
        let went = |inside: &str| {
            let mut ask = song(inside);
            Arc::make_mut(&mut ask.tracks)[2].0 = second.into();
            run(&runner, ask)
        };
        let says =
            "Two tracks are called Drums, so it isn't clear which is meant. Rename one of them.";
        for code in [
            "return {'sub bass': tracks.drums}",
            "return {x: 'drums' in tracks}",
            "return {drums: []}",
            "tracks.Drums = []; return {}",
        ] {
            assert_eq!(why(went(code)).0, says, "{second}: {code}");
        }
        // Going through them all leaves both out, so they play as if this player weren't there.
        for code in [
            "return tracks",
            "return {...tracks}",
            "return Object.fromEntries(Object.entries(tracks))",
            "const all = {}; for (const name of Object.keys(tracks)) all[name] = tracks[name]; return all",
        ] {
            let gave = went(code).expect("it runs").tracks;
            assert_eq!(
                gave.iter()
                    .map(|(name, _)| name.as_str())
                    .collect::<Vec<_>>(),
                ["Sub Bass"],
                "{second}: {code}"
            );
        }
    }
}

/// A name can be nearly a megabyte. dawai's own side reads it, where nothing would stop a slow one.
#[test]
fn endless_names_cost_nothing_and_are_cut_short() {
    let runner = runner();
    let long = "const long = 'x'.repeat(45000); ";
    let points = "return {set: {[long]: Array.from({length: 300}, () => ({at: 0, value: 1}))}}";
    let gave = run(&runner, clip(&format!("{long}{points}"))).expect("it runs");
    assert_eq!(gave.set[0].0.len(), 45_000);
    let song_too = ["return {[long]: []}", "return {drums: tracks[long]}"]
        .map(|code| song(&format!("{long}{code}")));
    let clip_too = [
        "return {[long]: 1}",
        "return {set: {[long]: null}}",
        "return {set: {[long]: [{at: long, value: 1}]}}",
    ];
    let clip_too = clip_too.map(|code| clip(&format!("{long}{code}")));
    for ask in song_too.into_iter().chain(clip_too) {
        let code = ask.code.clone();
        let (message, _) = why(run(&runner, ask));
        assert!(message.len() < 300, "{code}: {} letters", message.len());
        assert!(!message.contains("50 ms"), "{code}: {message}");
    }
}
