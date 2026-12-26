//! "Keep what I'm hearing" over a real connection, with a real stage: what's asked, what's done and what comes back.
use common::{Desk, SECRET, Window};
use nodes as _;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

mod common;

/// A track with a clip over the first 8 bars, a note in each, which has been played for 9.
fn played() -> (Desk, Window, Value) {
    let desk = Desk::new();
    let mut window = desk.window();
    let (hello, _) = window.greet(SECRET, None);
    let note = |bar| json!({"at": bar * 4, "pitch": 46 + bar, "len": 1, "vel": 100});
    let notes: Vec<Value> = (0..8).map(note).collect();
    let ask = window.asks(json!({"is": "edit", "steps": [
        {"do": "add_track", "as": "?track"},
        {"do": "put_clip", "name": "Reply", "loop": 32, "from": 0, "to": {"in": "?track", "at": 0, "for": 32},
         "notes": notes},
    ]}));
    window.until(ask);
    // 120 a minute at 48,000 samples a second: a bar is 96,000.
    desk.does(|program| {
        program.stage.play();
        program.stage.play_to(96_000 * 9);
    });
    (desk, window, hello)
}

/// Its answer, and all the lists of what can be changed that were said up to it and right after.
fn answered(window: &mut Window, ask: u64) -> (Value, Vec<Value>) {
    let mut all = window.until(ask);
    let last = all.pop().expect("there's an answer");
    (last, all)
}

fn keeps(window: &mut Window) -> Value {
    loop {
        let next = window.hear().expect("it's told");
        if next["is"] == "keeps" {
            return next["keeps"].clone();
        }
    }
}

fn clips(desk: &Desk) -> Vec<String> {
    desk.does(|program| {
        let records = program.stage.song().records();
        let clips = records.of(song::Kind::Clip);
        let at = |id| records.value(id, "at").map(|at| format!("{at:?}"));
        clips.map(|(id, _)| format!("{id} {:?}", at(id))).collect()
    })
}

#[test]
fn a_keep_is_asked_about_done_changed_and_taken_back() {
    let (desk, mut window, _) = played();
    let before = clips(&desk);
    // Where they were heard, they're the song as written. The refusal says which press it was.
    let ask = window.asks(json!({"is": "would_keep", "bars": 8}));
    let (no, _) = answered(&mut window, ask);
    assert_eq!(
        no["wrong"],
        "That was the song as written, so there’s nothing new to keep."
    );
    let moment = no["moment"].clone();
    assert!(moment.as_f64().is_some_and(|at| at >= 32.0), "{no}");

    let ask = window.asks(json!({"is": "would_keep", "bars": 8, "at": 128, "moment": moment}));
    let (would, _) = answered(&mut window, ask);
    assert_eq!(
        (&would["keep"]["from"], &would["keep"]["to"]),
        (&json!(128.0), &json!(160.0)),
        "{would}"
    );
    assert_eq!(
        (would.get("number"), would["keep"].get("jumped")),
        (None, None)
    );
    assert_eq!(clips(&desk), before, "asking changes nothing");
    let examples = common::example("dawai-answer-keep");
    for field in would["keep"]
        .as_object()
        .expect("it says what it would do")
        .keys()
    {
        assert!(
            examples["keep"].get(field).is_some(),
            "no example has {field}"
        );
    }

    let ask = window.asks(json!({"is": "keep", "bars": 8, "at": 128, "moment": moment}));
    let (done, _) = answered(&mut window, ask);
    assert_eq!(done["is"], "change");
    assert_eq!(done["answer"]["keep"]["bars"], 8, "{done}");
    let number = done["change"]["edit"].as_u64().unwrap();
    assert_eq!(keeps(&mut window), json!([{"number": number, "bars": 8}]));
    assert_eq!(clips(&desk).len(), before.len() + 1);
    assert_eq!(
        done["change"]["called"],
        "kept the last 8 bars as bars 33–40"
    );

    // A change's box starts with the same again: it says what was done, and Keep then does nothing.
    for is in ["would_keep", "keep"] {
        let ask = window.asks(json!({"is": is, "bars": 8, "of": number}));
        let (same, _) = answered(&mut window, ask);
        assert_eq!(
            (&same["is"], &same["keep"]["from"]),
            (&json!("answer"), &json!(128.0)),
            "{same}"
        );
        assert_eq!(same.get("number"), None);
    }

    // Instead of it, 4 bars somewhere else: the first goes, and the answer is with the second.
    let ask = window.asks(json!({"is": "keep", "bars": 4, "at": 192, "of": number}));
    let (changed, first) = answered(&mut window, ask);
    let undid: Vec<&Value> = first.iter().filter(|one| one["is"] == "change").collect();
    assert_eq!(undid.len(), 1, "{first:?}");
    // The first keep's way out isn't a keep itself.
    assert_eq!(undid[0]["change"].get("called"), None, "{first:?}");
    let title = undid[0]["change"]["title"].as_str().unwrap();
    assert!(title.starts_with("undid"), "{title}");
    assert_eq!(changed["answer"]["keep"]["from"], 192.0, "{changed}");
    let second = changed["change"]["edit"].as_u64().unwrap();
    assert_eq!(keeps(&mut window), json!([{"number": second, "bars": 4}]));
    assert_eq!(clips(&desk).len(), before.len() + 1);

    let ask = window.asks(json!({"is": "undo", "number": second}));
    window.until(ask);
    assert_eq!(keeps(&mut window), json!([]));
    assert_eq!(clips(&desk), before, "the song is as it was");
}

#[test]
fn what_cant_be_asked_is_refused() {
    let (_desk, mut window, _) = played();
    for (ask, field) in [
        (json!({"is": "keep", "bars": 1.5}), json!("bars")),
        (
            json!({"is": "keep", "bars": 8, "of": 3, "moment": 4}),
            Value::Null,
        ),
        (
            json!({"is": "keep", "bars": 8, "moment": 100_000}),
            Value::Null,
        ),
    ] {
        let ask = window.asks(ask);
        let (no, _) = answered(&mut window, ask);
        assert_eq!(
            (&no["is"], &no["field"]),
            (&json!("refused"), &field),
            "{no}"
        );
    }
}

#[test]
fn a_window_that_comes_back_hears_what_was_kept() {
    let (desk, mut window, hello) = played();
    let before = clips(&desk);
    let ask = window.asks(json!({"is": "keep", "bars": 8, "at": 128}));
    // It has to be done before the window goes. What `desk` does gets to the program another way, and can be there first.
    let since = Instant::now();
    while clips(&desk) == before {
        assert!(
            since.elapsed() < Duration::from_secs(10),
            "nothing was kept"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(window);
    let mut window = desk.window();
    let back = json!({"run": hello["run"], "window": hello["window"], "answered": ask - 1});
    let (_, whole) = window.greet(SECRET, Some(back));
    let answer = &whole["answers"][0];
    assert_eq!(
        (&answer["ask"], &answer["keep"]["bars"]),
        (&json!(ask), &json!(8)),
        "{whole}"
    );
    assert_eq!(
        whole["keeps"],
        json!([{"number": answer["number"], "bars": 8}])
    );
}

#[test]
fn newest_counts_back_from_the_last_bar_line_although_a_clip_goes_round() {
    let (desk, mut window, _) = played();
    let track = desk.does(|program| {
        let mut tracks = program.stage.song().records().of(song::Kind::Track);
        tracks.next().expect("it has a track").0.to_string()
    });
    let ask = window.asks(json!({"is": "edit", "steps": [
        {"do": "put_clip", "name": "Rolling", "loop": 16, "from": 0, "to": {"in": track, "row": "new"},
         "notes": [{"at": 1, "pitch": 40, "len": 1, "vel": 100}]},
    ]}));
    window.until(ask);
    let clip = desk.does(|program| {
        let records = program.stage.song().records();
        let mut clips = records.of(song::Kind::Clip);
        let rolls = clips.find(|(id, _)| records.value(*id, "row").is_some());
        rolls.expect("it's in the grid").0.to_string()
    });
    // It starts on the next bar line, where bar 10 does, and plays two and a half times round.
    let ask = window.asks(json!({"is": "launch", "clip": clip}));
    window.until(ask);
    desk.does(|program| program.stage.play_to(96_000 * 19));

    let ask = window.asks(json!({"is": "would_keep", "bars": 8}));
    let (usual, _) = answered(&mut window, ask);
    let kept = &usual["keep"];
    assert_eq!(
        (&kept["from"], &kept["newer"], &kept["round"]),
        (&json!(36.0), &json!(2), &json!(clip)),
        "{usual}"
    );

    let ask = window.asks(json!({"is": "keep", "bars": 8, "newest": true}));
    let (done, _) = answered(&mut window, ask);
    let kept = &done["answer"]["keep"];
    assert_eq!(
        (&kept["from"], &kept["to"], kept.get("newer")),
        (&json!(44.0), &json!(76.0), None),
        "{done}"
    );
    assert_eq!(
        done["change"]["called"],
        "kept the last 8 bars as bars 12–19"
    );

    let number = done["change"]["edit"].as_u64().unwrap();
    let newest = json!([{"number": number, "bars": 8, "newest": true}]);
    assert_eq!(keeps(&mut window), newest);

    // Asking for the same again changes nothing.
    let ask = window.asks(json!({"is": "keep", "bars": 8, "newest": true, "of": number}));
    let (same, _) = answered(&mut window, ask);
    assert_eq!(
        (&same["is"], same.get("number")),
        (&json!("answer"), None),
        "{same}"
    );
}

/// The Change box opens with as many bars as were kept, and that's the same keep.
#[test]
fn a_newest_keep_of_fewer_bars_than_were_asked_for_is_unchanged_by_the_same_again() {
    let (desk, mut window, _) = played();
    let ask = window.asks(json!({"is": "keep", "bars": 12, "newest": true, "at": 128}));
    let (done, _) = answered(&mut window, ask);
    let number = done["change"]["edit"].as_u64().unwrap();
    // Only 9 were played.
    let newest = json!([{"number": number, "bars": 9, "newest": true}]);
    assert_eq!(keeps(&mut window), newest);
    let after = clips(&desk);
    for is in ["would_keep", "keep"] {
        let ask = window.asks(json!({"is": is, "bars": 9, "newest": true, "of": number}));
        let (same, _) = answered(&mut window, ask);
        assert_eq!(
            (&same["is"], &same["keep"], same.get("number")),
            (&json!("answer"), &done["answer"]["keep"], None),
            "{same}"
        );
    }
    assert_eq!(clips(&desk), after);
}

/// "Where I heard them", for a keep that went elsewhere, of bars that the song has there already.
#[test]
fn a_change_back_to_where_they_were_heard_says_that_they_are_written_there() {
    let (desk, mut window, _) = played();
    let ask = window.asks(json!({"is": "keep", "bars": 8, "at": 128}));
    let (done, _) = answered(&mut window, ask);
    let number = done["change"]["edit"].as_u64().unwrap();
    let after = clips(&desk);
    for is in ["would_keep", "keep"] {
        let ask = window.asks(json!({"is": is, "bars": 8, "of": number}));
        let (no, _) = answered(&mut window, ask);
        assert_eq!(
            no["wrong"],
            "Those bars are already written where you heard them, so nothing would change there.",
            "{no}"
        );
    }
    // Asked for where it is, it's still the same keep.
    let ask = window.asks(json!({"is": "would_keep", "bars": 8, "at": 128, "of": number}));
    let (same, _) = answered(&mut window, ask);
    assert_eq!(same["keep"]["from"], 128.0, "{same}");
    assert_eq!(clips(&desk), after);
}
