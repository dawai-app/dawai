//! Real connections to a small dawai: what's said, to whom, and in what order.
use common::{Desk, SECRET, Window, agent};
use link::{CutInto, InFolder, OfRacks, OfSongs, RackSaved, RacksNow, SongsWent, WantsExport};
use nodes as _;
use serde_json::{Value, json};
use song::saving::{Beside, BesideLine, Did, Sound, Trouble};
use song::{
    AddNode, AddTrack, By, ClipAt, CurveOf, HoldSwitch, Id, Kind, NewClip, NewNote, Place,
    PutPoints, Records, RowAt, Song, Step, Timed, Who,
};
use stage::levels::{Fits, Measuring, Tells};
use stage::{Ask, Stage, Things, When};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use time::{TICKS_PER_QUARTER, Ticks};

mod common;

/// Adds a tempo. Only one can be at each place.
fn adds(at: i64) -> Value {
    let tempo = json!({"id": "?new", "kind": "tempo", "at": at, "bpm": 90, "then": "hold"});
    json!({"is": "edit", "steps": [{ "make": tempo }]})
}

fn are(all: &[Value]) -> Vec<&str> {
    all.iter().map(|m| m["is"].as_str().unwrap()).collect()
}

#[test]
fn the_whole_song_comes_first_and_then_each_change() {
    let desk = Desk::new();
    let mut one = desk.window();
    let (hello, whole) = one.greet(SECRET, None);
    assert_eq!(
        (&hello["window"], &hello["you"]),
        (&json!("w1"), &json!("p1"))
    );
    assert_eq!(hello.get("back"), None);
    assert_eq!(
        (&whole["number"], &whole["answers"]),
        (&json!(0), &json!([]))
    );
    assert_eq!(whole["song"][0]["id"], "song");
    let mut two = desk.window();
    assert_eq!(two.greet(SECRET, None).0["window"], "w2");

    let ask = one.asks(adds(16));
    let mine = one.until(ask);
    assert_eq!(are(&mine), ["next", "change"]);
    let change = &mine[1];
    assert_eq!(change["change"]["who"], "p1");
    let made = &change["change"]["did"][0]["made"];
    assert_eq!((&made["bpm"], &made["at"]), (&json!(90.0), &json!(16)));
    assert_eq!(change["answer"]["ids"], json!({"?new": made["id"]}));
    // The other window hears of the same change, and not of an answer to something it never asked.
    assert_eq!(two.hears("next")["next"], json!({"undo": 1}));
    let theirs = two.hears("change");
    assert_eq!(
        (&theirs["change"], theirs.get("answer")),
        (&change["change"], None)
    );

    // Whoever comes later has it in the whole song.
    let whole = desk.window().greet(SECRET, None).1;
    assert_eq!(whole["number"], 1);
    assert!(whole["song"].as_array().unwrap().contains(made));
}

#[test]
fn everything_else_a_request_causes_comes_before_its_answer() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    let ask = window.asks(json!({"is": "play"}));
    let all = window.until(ask);
    assert_eq!(are(&all), ["playback", "answer"]);
    assert_eq!(all[0]["playback"]["playing"], true);
    // An agent's change waits for its bar.
    let number = desk.does(|dawai| {
        let id = dawai.stage.make_steps(|song| song.new_id(Kind::Tempo));
        let fields = [
            ("at", time::Ticks(9_600).into()),
            ("bpm", 90.0.into()),
            ("then", "hold".into()),
        ];
        let ask = Ask::agent(agent()).at(When::AtBar(9));
        let asked = dawai.stage.edit(vec![Step::make(id, fields)], ask);
        asked.unwrap().unwrap().number
    });
    let waiting = window.hears("waiting");
    assert_eq!(waiting["waiting"][0]["asked"], "bar 9");
    let change = window.hears("change");
    assert_eq!(change["change"]["edit"], number);
    assert_eq!(change["tracks"], json!([]), "a tempo is on no track");
    let ask = window.asks(json!({"is": "cancel", "number": number}));
    let all = window.until(ask);
    assert_eq!(are(&all), ["waiting", "next", "change"]);
    assert_eq!(all[0]["waiting"], json!([]));
    assert_eq!(all[2]["change"]["undoes"], json!([number]));
    // Undo takes that back, because the person did it.
    assert_eq!(all[1]["next"]["undo"], all[2]["change"]["edit"]);

    let ask = window.asks(json!({"is": "jump", "at": 32}));
    let all = window.until(ask);
    assert_eq!(are(&all), ["bars", "playback", "answer"]);
    assert_eq!(all[1]["playback"]["place"]["at"], 32.0);
}

/// It plays, and an agent can ask for a tempo at a bar.
fn plays() -> (Desk, Window) {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    (desk, window)
}

fn agents_tempo(desk: &Desk, bpm: f64, group: Option<&'static str>, bar: i64) -> u64 {
    desk.does(move |dawai| {
        let ask = Ask {
            group: group.map(Into::into),
            ..Ask::agent(agent()).at(When::AtBar(bar))
        };
        let steps = vec![Step::set(Id::new(Kind::Tempo, 1), "bpm", bpm)];
        dawai.stage.edit(steps, ask).unwrap().unwrap().number
    })
}

fn agent_undoes(desk: &Desk, number: u64, bar: i64) -> u64 {
    desk.does(move |dawai| {
        let ask = Ask::agent(agent()).at(When::AtBar(bar));
        dawai.stage.undo(number, ask).unwrap().number
    })
}

/// The numbers in the list that a window opened now is sent.
fn listed(desk: &Desk) -> Vec<u64> {
    let whole = desk.window().greet(SECRET, None).1;
    let lines = whole["waiting"].as_array().unwrap();
    lines
        .iter()
        .map(|w| w["number"].as_u64().unwrap())
        .collect()
}

/// Each line's number, and the change that undid it.
fn undone(message: &Value) -> Vec<(u64, Option<u64>)> {
    let lines = message["waiting"].as_array().unwrap().iter();
    let each = lines.map(|w| {
        (
            w["number"].as_u64().unwrap(),
            w["undone_by"]["number"].as_u64(),
        )
    });
    each.collect()
}

#[test]
fn what_is_undone_and_still_waits_is_in_the_list_and_says_who_undid_it() {
    let (desk, mut window) = plays();
    let edit = agents_tempo(&desk, 90.0, None, 5);
    assert_eq!(undone(&window.hears("waiting")), [(edit, None)]);
    window.hears("change");
    let undo = agent_undoes(&desk, edit, 2);
    let told = window.hears("waiting");
    let mut both = undone(&told);
    both.sort();
    assert_eq!(both, [(edit, Some(undo)), (undo, None)]);
    let line = &told["waiting"][1];
    assert_eq!(line["undone_by"]["who"], agent().who.id());
    assert_eq!(window.hears("change")["change"]["undoes"], json!([edit]));
    // Brought back, it's a line like any other.
    let back = agent_undoes(&desk, undo, 3);
    let mut all = undone(&window.hears("waiting"));
    all.sort();
    assert_eq!(all, [(edit, None), (undo, Some(back)), (back, None)]);
}

/// What's happened offers Redo as soon as something is undone. It's a person's, so what isn't a knob is heard at once.
#[test]
fn a_person_can_bring_back_what_an_agent_undid_before_the_undo_lands() {
    let (desk, mut window) = plays();
    let tempo = Id::new(Kind::Tempo, 1);
    let edit = desk.does(move |dawai| {
        let glides = vec![Step::set(tempo, "then", "line")];
        let asked = dawai
            .stage
            .edit(glides, Ask::agent(agent()).at(When::AtBar(5)));
        asked.unwrap().unwrap().number
    });
    let undo = agent_undoes(&desk, edit, 2);
    assert_eq!(listed(&desk), [undo, edit]);
    let ask = window.asks(json!({"is": "undo", "number": undo}));
    let all = window.until(ask);
    assert_eq!(all.last().unwrap()["change"]["undoes"], json!([undo]));
    let then = desk.does(move |dawai| {
        let sound = dawai.stage.sound();
        sound.value(tempo, "then")
    });
    assert_eq!(then, Some("line".into()));
    // It's heard, so there's nothing to wait for, although it was for bar 5.
    assert_eq!(listed(&desk), [0u64; 0]);
    assert!(desk.does(move |dawai| dawai.stage.waiting().iter().any(|w| w.number == edit)));
}

#[test]
fn what_a_person_has_turned_since_is_not_waiting() {
    let (desk, mut window) = plays();
    let edit = agents_tempo(&desk, 90.0, None, 5);
    assert_eq!(listed(&desk), [edit]);
    let turns = json!({"is": "edit", "steps": [{"set": "b1", "field": "bpm", "now": 100}]});
    let ask = window.asks(turns);
    let turned = window.until(ask).last().unwrap()["change"]["edit"].clone();
    assert_eq!(listed(&desk), [0u64; 0]);
    let bpm = |desk: &Desk| {
        desk.does(|dawai| {
            let sound = dawai.stage.sound();
            sound.value(Id::new(Kind::Tempo, 1), "bpm")
        })
    };
    assert_eq!(bpm(&desk), Some(100.0.into()));
    // Taking that back gives what was heard before it, and the agent's waits for its bar again.
    let ask = window.asks(json!({"is": "undo", "number": turned}));
    window.until(ask);
    assert_eq!(bpm(&desk), Some(120.0.into()));
    assert_eq!(listed(&desk), [edit]);
    desk.does(|dawai| drop(dawai.stage.play_to(600_000)));
    assert_eq!((bpm(&desk), listed(&desk)), (Some(90.0.into()), vec![]));
}

/// The second was cancelled first, so dawai keeps the first and its undo waiting until its moment.
#[test]
fn what_a_person_cancels_goes_at_once_or_says_that_its_undone() {
    let (desk, mut window) = plays();
    let first = agents_tempo(&desk, 90.0, None, 5);
    let second = agents_tempo(&desk, 100.0, None, 6);
    assert_eq!(listed(&desk), [first, second]);
    let mut cancel = |number| {
        let ask = window.asks(json!({"is": "cancel", "number": number}));
        window.until(ask);
        undone(&desk.window().greet(SECRET, None).1)
    };
    assert_eq!(cancel(second), [(first, None)]);
    let both = cancel(first);
    let undo = both[1].0;
    assert_eq!(both, [(first, Some(undo)), (undo, None)]);
}

#[test]
fn an_undo_stays_in_the_list_if_some_of_what_it_takes_back_was_heard() {
    let (desk, _window) = plays();
    let heard = agents_tempo(&desk, 90.0, Some("both"), 2);
    let waits = desk.does(|dawai| {
        let id = dawai.stage.make_steps(|song| song.new_id(Kind::Tempo));
        let fields = [
            ("at", time::Ticks(9_600).into()),
            ("bpm", 90.0.into()),
            ("then", "hold".into()),
        ];
        let ask = Ask {
            group: Some("both".into()),
            ..Ask::agent(agent()).at(When::AtBar(9))
        };
        let asked = dawai.stage.edit(vec![Step::make(id, fields)], ask);
        asked.unwrap().unwrap().number
    });
    assert_eq!(listed(&desk), [heard, waits]);
    desk.does(|dawai| drop(dawai.stage.play_to(100_000)));
    assert_eq!(listed(&desk), [waits]);
    let undo = agent_undoes(&desk, waits, 4);
    assert_eq!(listed(&desk), [undo, waits]);
}

#[test]
fn a_refusal_says_why_and_changes_nothing() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    let ask = window.asks(adds(16));
    window.until(ask);
    let same = window.asks(adds(16));
    let refused = window.hears("refused");
    assert_eq!(refused["ask"], same);
    assert_eq!(refused["why"], "in_the_way");
    assert_eq!(refused["id"], "?new", "it only knows its own name for it");
    assert_eq!(refused["causes"][0]["number"], 1);
    assert_eq!(refused["causes"][0]["who"], "p1");
    let edit = |step: Value| json!({"is": "edit", "steps": [step]});
    for (asks, says) in [
        (json!({"is": "edit"}), "needs its steps"),
        (edit(json!(3)), "isn't an object"),
        (edit(json!({"set": "x1"})), "doesn't say what to do"),
        (
            edit(json!({"make": {"id": "s9", "kind": "section"}})),
            "can't be called \"s9\"",
        ),
        (
            edit(json!({"make": {"id": "?a", "kind": "sofa"}})),
            "called \"sofa\"",
        ),
        (edit(json!({"remove": "?b"})), "nothing called \"?b\""),
        (
            edit(json!({"set": "song", "field": "name", "now": null})),
            "can't be read",
        ),
        (
            edit(json!({"set": "song", "field": "size", "now": 3})),
            "no 'size'",
        ),
        (json!({"is": "undo"}), "the number of a change"),
        (json!({"is": "undo", "number": 99}), "99"),
        (json!({"is": "cancel", "number": 1}), "isn't waiting"),
        (json!({"is": "jump"}), "where to"),
        (json!({"is": "play_marker"}), "where to"),
        (json!({"is": "loop", "from": 4}), "what to loop"),
        (json!({"is": "loop", "set": "on"}), "no loop to turn on"),
        (json!({"is": "dance"}), "how to do \"dance\""),
    ] {
        let ask = window.asks(asks.clone());
        let refused = window.hears("refused");
        assert_eq!(refused["ask"], ask);
        let wrong = refused["wrong"].as_str().unwrap();
        assert!(wrong.contains(says), "{asks}: {wrong}");
        assert!(!wrong.starts_with(char::is_lowercase), "{wrong}");
    }
    // What was already so is answered, and makes no change.
    let names = || edit(json!({"set": "song", "field": "name", "now": "Rain"}));
    let ask = window.asks(names());
    assert_eq!(are(&window.until(ask)), ["next", "change"]);
    let ask = window.asks(names());
    assert_eq!(are(&window.until(ask)), ["answer"]);
}

/// So that the person's next undo can try that one.
#[test]
fn a_refused_undo_of_a_persons_own_says_which_is_before_it() {
    let (desk, mut window) = plays();
    let bpm = |to: i64| json!({"is": "edit", "steps": [{"set": "b1", "field": "bpm", "now": to}]});
    let name = json!({"is": "edit", "steps": [{"set": "song", "field": "name", "now": "Rain"}]});
    let [first, second] = [name, bpm(100)].map(|asks| {
        let ask = window.asks(asks);
        window.until(ask).last().unwrap()["change"]["edit"].clone()
    });
    let agents = agents_tempo(&desk, 90.0, None, 5);
    let ask = window.asks(json!({"is": "undo", "number": second}));
    let refused = window.until(ask).pop().unwrap();
    assert_eq!(
        (&refused["is"], &refused["before"]),
        (&json!("refused"), &first)
    );
    // Now an agent's own undo is in the way of redoing the agent's change: that's no step of the person's.
    let again = agent_undoes(&desk, agents, 5);
    let ask = window.asks(json!({"is": "undo", "number": agents}));
    let refused = window.until(ask).pop().unwrap();
    assert_eq!(refused["is"], "refused");
    assert_eq!(refused["causes"][0]["number"], again);
    assert_eq!(refused.get("before"), None);
}

#[test]
fn a_drag_is_undone_as_one_and_two_windows_can_call_theirs_the_same() {
    let desk = Desk::new();
    let [mut one, mut two] = [desk.window(), desk.window()];
    one.greet(SECRET, None);
    two.greet(SECRET, None);
    let mut asked = vec![];
    for (is_first, at) in [(true, 1), (false, 2), (true, 3)] {
        let window = if is_first { &mut one } else { &mut two };
        let mut edit = adds(at);
        edit["group"] = "drag 1".into();
        let ask = window.asks(edit);
        let last = window.until(ask).pop().unwrap();
        asked.push(last["change"]["edit"].clone());
    }
    let ask = one.asks(json!({"is": "undo", "number": asked[2]}));
    let undo = one.until(ask).pop().unwrap();
    assert_eq!(undo["change"]["undoes"], json!([asked[2], asked[0]]));
}

#[test]
fn a_group_started_again_works_from_the_song_as_it_was_before_it() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    let mut ask = |more: Value| {
        let mut edit = json!({"is": "edit", "group": "panel 1"});
        edit.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let ask = window.asks(edit);
        window.until(ask)
    };
    let section =
        |at: i64| json!([{"do": "put_mark", "kind": "section", "at": at, "name": "Verse"}]);
    let sections = || {
        desk.does(|dawai| {
            let records = dawai.stage.song().records();
            let all = records.of(Kind::Section);
            let all = all.map(|(_, r)| r.get("at").and_then(song::Value::time).unwrap());
            all.collect::<Vec<_>>()
        })
    };
    ask(json!({"steps": section(4)}));
    ask(json!({"steps": section(8), "again": true}));
    let last = ask(json!({"steps": section(12), "again": true}));
    assert_eq!(sections(), [Ticks::from_quarters(12.0)]);
    let change = &last.last().unwrap()["change"];
    assert_eq!(change["group"]["place"], 3);
    assert_eq!(change["undoes"], json!([]));

    // An agent moves it, so it can't be taken back. No step is to blame, and the window is told who is.
    desk.does(|dawai| {
        let records = dawai.stage.song().records();
        let (id, _) = records.of(Kind::Section).next().unwrap();
        let steps = vec![Step::set(id, "name", "Chorus")];
        dawai.stage.edit(steps, Ask::person(agent())).unwrap();
    });
    let no = ask(json!({"steps": section(16), "again": true}));
    let no = no.iter().find(|m| m["is"] == "refused").unwrap();
    assert_eq!(no["why"], "changed_since");
    assert_eq!(no["causes"][0]["who"], agent().who.id());
    assert_eq!(no.get("step"), None);
    assert_eq!(sections(), [Ticks::from_quarters(12.0)]);
}

#[test]
fn only_a_group_can_be_started_again() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    let mut edit = adds(1);
    edit["again"] = true.into();
    let ask = window.asks(edit);
    let no = window.until(ask).pop().unwrap();
    assert_eq!(no["is"], "refused", "{no}");
}

#[test]
fn each_step_of_a_drag_says_how_far_it_went_in_all() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    let mut step = |bpm: i64| {
        let steps = json!([{"set": "b1", "field": "bpm", "now": bpm}]);
        let ask = window.asks(json!({"is": "edit", "steps": steps, "group": "drag 1"}));
        let change = window.until(ask).pop().unwrap();
        // A number and its unit have a space between them that doesn't break.
        let together = change.get("together")?.as_str().unwrap();
        Some(together.replace('\u{a0}', " "))
    };
    assert_eq!(step(130), None);
    assert_eq!(
        step(140),
        Some("changed the tempo from 120 bpm to 140 bpm".into())
    );
    assert_eq!(
        step(90),
        Some("changed the tempo from 120 bpm to 90 bpm".into())
    );
    assert_eq!(step(120), None, "it's back where it began");
}

/// Several steps can be done before the window is told of any. None says a value it didn't reach.
#[test]
fn steps_that_are_told_in_one_go_dont_say_each_others_values() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    desk.does(|dawai| {
        for bpm in [130.0, 140.0, 150.0] {
            let steps = vec![Step::set("b1".parse().unwrap(), "bpm", bpm)];
            let ask = Ask::person(agent()).in_group("drag");
            dawai.stage.edit(steps, ask).unwrap();
        }
    });
    let together = [(); 3].map(|_| window.hears("change").get("together").cloned());
    let [None, None, Some(last)] = &together else {
        panic!("{together:?}");
    };
    let words = last.as_str().unwrap().replace('\u{a0}', " ");
    assert_eq!(words, "changed the tempo from 120 bpm to 150 bpm");
}

/// The list of what was done before that a window opened now is sent: the number, the words, and what it undoes.
fn happened(desk: &Desk) -> Vec<(u64, String, Value)> {
    let whole = desk.window().greet(SECRET, None).1;
    let line = |one: &Value| {
        let change = &one["change"];
        assert_eq!(change.get("did"), None, "only what the list shows");
        let words = [&one["together"], &change["called"], &change["title"]];
        let words = words.into_iter().find_map(Value::as_str).unwrap();
        let number = change["edit"].as_u64().unwrap();
        (
            number,
            words.replace('\u{a0}', " "),
            change["undoes"].clone(),
        )
    };
    whole["happened"]
        .as_array()
        .unwrap()
        .iter()
        .map(line)
        .collect()
}

/// A window that opens later lists what one that was there all along does: a line for a whole drag, with where it went, also
/// once someone has set the same thing again. Undone or not.
#[test]
fn a_window_that_opens_later_is_told_what_was_done_before() {
    let desk = Desk::new();
    assert_eq!(happened(&desk), []);
    let mut window = desk.window();
    window.greet(SECRET, None);
    let drag = |window: &mut Window, name: &str, all: [i64; 3]| {
        for bpm in all {
            let steps = json!([{"set": "b1", "field": "bpm", "now": bpm}]);
            let ask = window.asks(json!({"is": "edit", "steps": steps, "group": name}));
            window.until(ask);
        }
    };
    drag(&mut window, "drag 1", [130, 135, 140]);
    drag(&mut window, "drag 2", [100, 95, 90]);
    let agents = desk.does(|dawai| {
        let by = By {
            title: Some("slowed it down".into()),
            ..agent()
        };
        let steps = vec![Step::set("b1".parse().unwrap(), "bpm", 70.0)];
        let ask = Ask::person(by);
        dawai.stage.edit(steps, ask).unwrap().unwrap().number
    });
    let first = "changed the tempo from 120 bpm to 140 bpm".to_string();
    let second = "changed the tempo from 140 bpm to 90 bpm".to_string();
    let none = json!([]);
    let mut all = vec![
        (3, first, none.clone()),
        (6, second.clone(), none.clone()),
        (agents, "slowed it down".to_string(), none),
    ];
    assert_eq!(happened(&desk), all);
    // Undone, its line still says what it was.
    for number in [agents, 6] {
        let ask = window.asks(json!({"is": "undo", "number": number}));
        let change = window.until(ask).pop().unwrap()["change"].clone();
        let title = change["title"].as_str().unwrap().replace('\u{a0}', " ");
        // Of the drag, only the change that's in the list.
        all.push((change["edit"].as_u64().unwrap(), title, json!([number])));
    }
    assert_eq!(all[4].1, format!("undid: {second}"));
    assert_eq!(happened(&desk), all);
}

/// As many lines as a window keeps. A drag of any length is one, and an undo is none.
#[test]
fn of_a_long_history_only_the_newest_is_told() {
    let desk = Desk::new();
    let numbers = desk.does(|dawai| {
        let mut to = |bpm: i64, group: Option<&'static str>| {
            let steps = vec![Step::set("b1".parse().unwrap(), "bpm", bpm as f64)];
            let ask = Ask {
                group: group.map(Into::into),
                ..Ask::person(agent())
            };
            dawai.stage.edit(steps, ask).unwrap().unwrap().number
        };
        let mut lines: Vec<u64> = (0..250).map(|n| to(60 + n % 90, None)).collect();
        lines.push(
            (0..300)
                .map(|n| to(60 + n % 90, Some("drag")))
                .last()
                .unwrap(),
        );
        let last = *lines.last().unwrap();
        let undo = dawai.stage.undo(last, Ask::person(agent())).unwrap();
        let mut newest = lines.split_off(lines.len() - 200);
        newest.push(undo.number);
        newest
    });
    let told: Vec<u64> = happened(&desk).iter().map(|line| line.0).collect();
    assert_eq!(told, numbers);
}

/// Where it is goes over the other connection. This one only has what changed.
#[test]
fn while_it_plays_the_place_alone_is_no_news() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    let ask = window.asks(json!({"is": "play"}));
    let turn = window.plays(ask)["playback"]["turn"].as_u64().unwrap();
    // The bar that begins right there is one of the next bars, and once it's under way it isn't.
    desk.does(|dawai| drop(dawai.stage.play_to(24_000)));
    let ask = window.asks(json!({"is": "jump"}));
    assert_eq!(are(&window.until(ask)), ["bars", "refused"]);
    desk.does(|dawai| drop(dawai.stage.play_to(48_000)));
    let ask = window.asks(json!({"is": "jump"}));
    assert_eq!(are(&window.until(ask)), ["refused"]);
    // Whoever comes now is told where it is now: two beats on, at 120 a minute.
    let whole = desk.window().greet(SECRET, None).1;
    let place = &whole["playback"]["place"];
    assert_eq!(
        (&place["at"], &place["running"]),
        (&json!(2.0), &json!(2.0))
    );
    let ask = window.asks(json!({"is": "pause"}));
    let paused = window.plays(ask);
    assert_eq!(paused["playback"]["turn"], turn + 1);
    assert_eq!(paused["playback"]["place"], *place);
}

/// Paused, a ramp that's stopped stays right where it is, and only what the window is told of it is different.
#[test]
fn while_paused_a_window_hears_when_only_what_moves_a_setting_is_different() {
    let desk = Desk::new();
    let mut window = desk.window();
    let (hello, _) = window.greet(SECRET, None);
    let mut places = desk.window();
    let name = &hello["window"];
    places.say(&json!({"is": "hello", "version": 1, "secret": SECRET, "window": name}));
    let track = Id::new(Kind::Track, 10);
    while !desk.sounds(&[(track, [0.5, 0.25])]) {}
    desk.sounds(&[]);
    let is = |by| {
        desk.does(|dawai| {
            let setting = "cutoff".into();
            let node = Id::new(Kind::Node, 5);
            dawai.moving = vec![stage::Moving {
                node,
                setting,
                is: 800.0,
                by: Some(by),
                next: None,
            }];
        });
        desk.sounds(&[]);
    };
    let ramp = |on_its_way| stage::Mover::Ramp {
        who: Who::new("p1"),
        on_its_way,
    };
    let mut hears = |on: bool| {
        let mut told = (0..100).map(|_| places.hears("place"));
        let told = told.find(|place| place["movers"]["n5"]["cutoff"]["on"] == on);
        let told = told.expect("it's told");
        assert_eq!(told["moving"], json!({"n5": {"cutoff": 800.0}}));
        told["movers"]["n5"]["cutoff"].clone()
    };
    is(ramp(Some((2_000.0, Ticks::from_quarters(136.5)))));
    let on = json!({"does": "ramp", "by": "p1", "on": true, "to": 2_000.0, "ends": 136.5});
    assert_eq!(hears(true), on);
    is(ramp(None));
    assert_eq!(
        hears(false),
        json!({"does": "ramp", "by": "p1", "on": false})
    );
}

/// Paused, an echo still comes back after a gap. The window hears of the gap once.
#[test]
fn after_a_pause_a_window_hears_how_loud_an_echo_is_each_time() {
    let desk = Desk::new();
    let mut window = desk.window();
    let (hello, _) = window.greet(SECRET, None);
    let mut places = desk.window();
    let name = &hello["window"];
    places.say(&json!({"is": "hello", "version": 1, "secret": SECRET, "window": name}));
    let track = Id::new(Kind::Track, 10);
    // It takes a moment until it's known, and what sounded before that doesn't count.
    while !desk.sounds(&[(track, [0.5, 0.25])]) {}
    let mut hears = || places.hears("place")["levels"].clone();
    assert_eq!(hears(), json!({"t10": [0.5, 0.25]}));
    for _ in 0..3 {
        assert!(desk.sounds(&[(track, [0.00001, 0.0])]), "it goes on asking");
    }
    assert_eq!(hears(), json!({}));
    assert!(desk.sounds(&[(track, [0.1, 0.0])]));
    assert_eq!(hears(), json!({"t10": [0.1, 0.0]}));
    // While it plays, it isn't silent only because nothing has been played since it was last asked.
    desk.does(|dawai| dawai.stage.play());
    // Each is read before the next: one that's too slow only gets the newest.
    let plays_to = |sample, loud: f32| {
        desk.does(move |dawai| dawai.stage.play_to(sample).len());
        desk.sounds(&[(track, [loud; 2])]);
    };
    plays_to(4_800, 0.2);
    assert_eq!(hears(), json!({"t10": [0.2, 0.2]}));
    plays_to(4_800, 0.0);
    let ask = window.asks(json!({"is": "save"}));
    window.until(ask); // so there's time for one to come
    plays_to(9_600, 0.3);
    assert_eq!(hears(), json!({"t10": [0.3, 0.3]}));
    plays_to(14_400, 0.0);
    assert_eq!(hears(), json!({}));
}

/// It changes with every message while someone moves it, and that alone is no news for the other connection.
#[test]
fn a_moved_tempo_comes_with_the_place() {
    let desk = Desk::new();
    let mut window = desk.window();
    let (hello, _) = window.greet(SECRET, None);
    let mut places = desk.window();
    let name = &hello["window"];
    places.say(&json!({"is": "hello", "version": 1, "secret": SECRET, "window": name}));
    let track = Id::new(Kind::Track, 10);
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    while !desk.sounds(&[(track, [0.5, 0.5])]) {}
    while places.hears("place")["levels"] == json!({}) {}
    let mut tells = |tempo| {
        desk.does(move |dawai| dawai.playback.tempo = tempo);
        desk.sounds(&[(track, [0.5, 0.5])]);
        let ask = window.asks(json!({"is": "save"}));
        let all = window.until(ask);
        assert!(!are(&all).contains(&"playback"), "{all:?}");
        places.hears("place")["place"]["tempo"].clone()
    };
    assert_eq!(tells(Some(96.504)), 96.5);
    assert_eq!(tells(Some(90.0)), 90.0);
    assert_eq!(tells(None), Value::Null);
}

/// Also one that comes when nothing plays, and when what clipped is over already.
#[test]
fn a_window_always_hears_that_master_has_clipped() {
    let desk = Desk::new();
    desk.does(|dawai| dawai.clipped = 2);
    let mut window = desk.window();
    let (hello, _) = window.greet(SECRET, None);
    let mut places = desk.window();
    let name = &hello["window"];
    places.say(&json!({"is": "hello", "version": 1, "secret": SECRET, "window": name}));
    // Nothing sounds, plays or moves. It's asked again and again, because it takes a moment until the window is known.
    let (over, began) = (AtomicBool::new(false), Instant::now());
    std::thread::scope(|threads| {
        threads.spawn(|| {
            while !over.load(Ordering::Relaxed) && began.elapsed().as_secs() < 10 {
                desk.sounds(&[]);
            }
        });
        let told = places.hears("place");
        assert_eq!((&told["clipped"], &told["levels"]), (&json!(2), &json!({})));
        desk.does(|dawai| dawai.clipped = 3);
        assert_eq!(places.hears("place")["clipped"], 3, "once each time");
        over.store(true, Ordering::Relaxed);
    });
}

/// A sound device that stops while the song plays doesn't leave the last level standing.
#[test]
#[ignore]
fn nothing_new_for_a_while_is_silence_in_full() {
    let desk = Desk::new();
    let mut window = desk.window();
    let (hello, _) = window.greet(SECRET, None);
    let mut places = desk.window();
    let name = &hello["window"];
    places.say(&json!({"is": "hello", "version": 1, "secret": SECRET, "window": name}));
    let track = Id::new(Kind::Track, 10);
    desk.does(|dawai| dawai.stage.play());
    while !desk.sounds(&[(track, [0.5, 0.5])]) {}
    while places.hears("place")["levels"] == json!({}) {}
    std::thread::sleep(std::time::Duration::from_millis(600));
    desk.sounds(&[(track, [0.0; 2])]);
    assert_eq!(places.hears("place")["levels"], json!({}));
}

#[test]
fn one_that_falls_too_far_behind_gets_the_whole_song_again() {
    let desk = Desk::new();
    let mut slow = desk.window();
    slow.greet(SECRET, None);
    // It asks for something and reads nothing, while an agent writes about 25 MB. Nobody waits for it.
    const ROUNDS: u64 = 120;
    let player = desk.does(|dawai| {
        let id = dawai.stage.make_steps(|song| song.new_id(Kind::Player));
        let fields: [(&str, song::Value); 5] = [
            ("name", "Long".into()),
            ("on", song::Id::SONG.into()),
            ("code", "".into()),
            ("seed", 1i64.into()),
            ("by", "Moss".into()),
        ];
        let steps = vec![Step::make(id, fields)];
        dawai.stage.edit(steps, Ask::agent(agent())).unwrap();
        id
    });
    let mut asks = 0;
    for round in 0..ROUNDS {
        if round == 30 {
            // By now far more waits than the system takes by itself, so the answer is thrown away with the rest.
            asks = slow.asks(adds(4));
            while desk.does(|dawai| dawai.stage.song().since(0).count()) < 32 {}
        }
        desk.does(move |dawai| {
            // What was there and what's there now: 200 KB for each change.
            let code = format!("{round}").repeat(99_000 / format!("{round}").len());
            let steps = vec![Step::set(player, "code", code)];
            dawai.stage.edit(steps, Ask::agent(agent())).unwrap();
        });
    }
    let (mut wholes, mut answered, mut number) = (0, 0, 0);
    while number < 2 + ROUNDS {
        let next = slow.hear().expect("it's still connected");
        match next["is"].as_str().unwrap() {
            "whole" => {
                wholes += 1;
                number = next["number"].as_u64().unwrap();
                answered += next["answers"].as_array().unwrap().len();
            }
            "change" => {
                let edit = next["change"]["edit"].as_u64().unwrap();
                assert_eq!(edit, number + 1, "none is left out");
                number = edit;
                answered += usize::from(next["answer"]["ask"] == asks);
            }
            _ => {}
        }
    }
    assert!(wholes > 0);
    assert_eq!(answered, 1);
    // And it goes on as before.
    let ask = slow.asks(adds(8));
    assert_eq!(slow.until(ask).last().unwrap()["answer"]["ask"], ask);
}

#[test]
fn everyone_hears_who_joins() {
    let desk = Desk::new();
    let mut window = desk.window();
    let whole = window.greet(SECRET, None).1;
    assert_eq!(whole["people"].as_array().unwrap().len(), 1);
    desk.does(|dawai| dawai.people.push(common::someone("a2", "Moss", false)));
    let people = window.hears("people");
    let moss = json!({"id": "a2", "name": "Moss", "person": false});
    assert_eq!(people["people"][1], moss);
}

#[test]
fn everyone_hears_that_saving_fails_and_works_again() {
    let desk = Desk::new();
    let mut window = desk.window();
    let whole = window.greet(SECRET, None).1;
    assert_eq!(whole["saving"], json!({"saving": "yes"}));
    let ask = window.asks(json!({"is": "save"}));
    assert_eq!(are(&window.until(ask)), ["answer"]);

    desk.does(|dawai| dawai.saving = link::Saving::Failing("The disk is full.".into()));
    let failing = json!({"saving": "failing", "why": "The disk is full."});
    assert_eq!(window.hears("saving")["saving"], failing);
    let ask = window.asks(json!({"is": "save"}));
    let refused = window.until(ask).remove(0);
    assert_eq!(refused["wrong"], "The disk is full.");

    desk.does(|dawai| dawai.saving = link::Saving::Yes);
    assert_eq!(window.hears("saving")["saving"], json!({"saving": "yes"}));
}

/// Those that are there hear it when it begins and when it's over, and one that comes later in the whole song.
#[test]
fn everyone_hears_what_is_wrong_with_the_song() {
    let desk = Desk::new();
    let mut window = desk.window();
    let whole = window.greet(SECRET, None).1;
    assert_eq!(whole["troubles"], json!([]));
    desk.does(|dawai| dawai.troubles = vec![Trouble::OldestLost, Trouble::NearlyFull]);
    let both = json!([{"what": "oldest_lost"}, {"what": "nearly_full"}]);
    assert_eq!(window.hears("troubles")["troubles"], both);
    assert_eq!(desk.window().greet(SECRET, None).1["troubles"], both);
    desk.does(|dawai| dawai.troubles.truncate(1));
    let left = json!([{"what": "oldest_lost"}]);
    assert_eq!(window.hears("troubles")["troubles"], left);
}

/// Two windows each ask for everything to be saved, at different moments. Neither holds up what's asked after it, and each hears
/// that it's saved once the disk has what was there when it asked.
#[test]
fn a_slow_disk_only_holds_up_the_answer_to_save() {
    let desk = Desk::new();
    let [mut one, mut two] = [desk.window(), desk.window()];
    one.greet(SECRET, None);
    two.greet(SECRET, None);
    desk.does(|dawai| dawai.saved = 0);
    let first = one.asks(adds(4));
    one.until(first);
    let saved = one.asks(json!({"is": "save"}));
    // It was asked later and is answered first.
    let second = one.asks(adds(8));
    assert_eq!(one.until(second).pop().unwrap()["answer"]["ask"], second);
    let theirs = two.asks(json!({"is": "save"}));
    let played = two.asks(json!({"is": "play"}));
    two.until(played);

    let number = desk.does(|dawai| {
        let all: Vec<u64> = dawai.stage.song().since(0).map(|c| c.number).collect();
        dawai.saved = all[0];
        all[1]
    });
    let is = |all: Vec<serde_json::Value>| all.last().unwrap()["is"].clone();
    assert_eq!(is(one.until(saved)), "answer");
    // The other's isn't there yet: what it asks now is answered before it.
    let paused = two.asks(json!({"is": "pause"}));
    let before = two.until(paused);
    assert!(before.iter().all(|m| m["ask"] != theirs), "{before:?}");
    desk.does(move |dawai| dawai.saved = number);
    assert_eq!(is(two.until(theirs)), "answer");
}

/// The answer that came late isn't lost with the connection, and nor is one that's still to come.
#[test]
fn a_window_that_comes_back_hears_whether_it_was_saved() {
    for saved_while_away in [true, false] {
        let desk = Desk::new();
        let mut window = desk.window();
        let (hello, _) = window.greet(SECRET, None);
        desk.does(|dawai| dawai.saved = 0);
        let first = window.asks(adds(4));
        window.until(first);
        let saved = window.asks(json!({"is": "save"}));
        let last = window.asks(adds(8));
        window.until(last);
        drop(window);
        let is_there = |dawai: &mut common::Program| dawai.saved = u64::MAX;
        if saved_while_away {
            desk.does(is_there);
        }
        let mut window = desk.window();
        let back = json!({"run": hello["run"], "window": hello["window"], "answered": last});
        let (hello, whole) = window.greet(SECRET, Some(back));
        assert_eq!(hello["back"]["until"], last);
        let mut answers = whole["answers"].as_array().unwrap().clone();
        assert_eq!(answers.len(), usize::from(saved_while_away));
        if !saved_while_away {
            desk.does(is_there);
            answers.push(window.hears("answer"));
        }
        assert_eq!(answers[0]["ask"], saved);
    }
}

/// It takes longer than any disk is waited for, the window does a lot meanwhile, and its connection drops. What it asked for before and
/// after is answered like always.
#[test]
fn a_window_that_comes_back_hears_what_became_of_its_save_as() {
    for done_while_away in [true, false] {
        let desk = Desk::waiting(Song::new(common::song_tests::nodes()), Duration::ZERO);
        let mut window = desk.window();
        let (hello, whole) = window.greet(SECRET, None);
        assert_eq!(whole["song_number"], Value::Null);
        let save_as = window.asks(json!({"is": "save_as", "name": "Dusk", "at": {"save_in": 2}}));
        // Only one at a time.
        let again = window.asks(json!({"is": "save_as", "name": "Dawn"}));
        let no = window.until(again).pop().unwrap();
        assert_eq!(no["is"], "refused");
        let mut asked = desk.songs();
        let asked = asked.pop().filter(|_| asked.is_empty()).unwrap();
        let at = Some(InFolder::SaveIn(2));
        let name = "Dusk".to_string();
        assert_eq!(asked.wants, OfSongs::SaveAs { name, at });
        desk.is_at(&asked, 0.4);
        assert_eq!(window.hears("saving_as")["done"], 0.4);
        let mut last = 0;
        for n in 0..120 {
            last = window.asks(adds(n));
            let said = window.until(last);
            assert!(said.iter().all(|one| one["ask"] != save_as), "{said:?}");
        }
        drop(window);
        let went = SongsWent::SavedAs {
            song: 2,
            left_out: vec!["rain.wav".into()],
        };
        let mut came = Some((asked, went));
        if done_while_away {
            let (asked, went) = came.take().unwrap();
            desk.answers(asked, went);
        }
        let mut window = desk.window();
        let back = json!({"run": hello["run"], "window": hello["window"], "answered": last});
        let (hello, whole) = window.greet(SECRET, Some(back));
        assert_eq!(hello["back"]["until"], last);
        let mut answers = whole["answers"].as_array().unwrap().clone();
        answers.retain(|one| one["ask"] == save_as);
        assert_eq!(answers.len(), usize::from(done_while_away));
        if let Some((asked, went)) = came {
            desk.answers(asked, went);
            answers.push(window.hears("answer"));
        }
        assert_eq!(
            answers,
            [json!({"is": "answer", "ask": save_as, "song": 2, "left_out": ["rain.wav"]})]
        );
    }
}

/// Nothing happens to anyone else.
#[test]
fn a_window_can_go_before_its_saved() {
    let desk = Desk::new();
    let [mut goes, mut stays] = [desk.window(), desk.window()];
    goes.greet(SECRET, None);
    stays.greet(SECRET, None);
    desk.does(|dawai| dawai.saved = 0);
    let ask = goes.asks(adds(4));
    goes.until(ask);
    goes.asks(json!({"is": "save"}));
    goes.ping();
    drop(goes);
    desk.does(|dawai| dawai.saved = u64::MAX);
    let ask = stays.asks(json!({"is": "save"}));
    assert_eq!(are(&stays.until(ask)).pop(), Some("answer"));
}

#[test]
#[ignore]
fn after_a_second_it_says_that_the_disk_is_slow_in_full() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    desk.does(|dawai| dawai.saved = 0);
    let ask = window.asks(adds(4));
    window.until(ask);
    let since = std::time::Instant::now();
    let ask = window.asks(json!({"is": "save"}));
    // Here it only looks when something is asked of it.
    while since.elapsed().as_millis() < 1_100 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        desk.does(|_| ());
    }
    let refused = window.until(ask).pop().unwrap();
    let said = refused["wrong"].as_str().unwrap();
    assert!(said.starts_with("The disk is slow"), "{said}");
}

/// What was done before anyone was there is in the whole song, and nowhere else.
#[test]
fn a_window_that_comes_late_is_told_only_what_comes_after() {
    let desk = Desk::new();
    let adds_one = |at: i64| {
        move |dawai: &mut common::Program| {
            let id = dawai.stage.make_steps(|song| song.new_id(Kind::Section));
            let fields = [("name", "Part".into()), ("at", time::Ticks(at).into())];
            let ask = Ask::person(song::By::new(&song::Who::new("p1"), 0, 1));
            drop(dawai.stage.edit(vec![Step::make(id, fields)], ask).unwrap());
        }
    };
    desk.does(adds_one(960));
    desk.does(adds_one(1920));
    let mut window = desk.window();
    let whole = window.greet(SECRET, None).1;
    assert_eq!(
        (&whole["number"], &whole["next"]),
        (&json!(2), &json!({"undo": 2}))
    );
    // The last one goes, more is done, and another comes.
    window.say_text("this ends it");
    while window.hear().is_some() {}
    desk.does(adds_one(2880));
    let mut window = desk.window();
    let whole = window.greet(SECRET, None).1;
    assert_eq!(
        (&whole["number"], &whole["next"]),
        (&json!(3), &json!({"undo": 3}))
    );
    desk.does(adds_one(3840));
    window.hears("next");
    let change = &window.hears("change")["change"];
    assert_eq!((&change["edit"], &change["after"]), (&json!(4), &json!(3)));
}

#[test]
fn the_address_for_agents_is_only_in_the_answer_to_who_asks_for_it() {
    let desk = Desk::new();
    // While agents can only look, nobody is asked to connect one.
    for can_edit in [false, true] {
        desk.does(move |dawai| dawai.agents_can_edit = can_edit);
        let (hello, _) = desk.window().greet(SECRET, None);
        let takes = hello["takes"].as_array().unwrap();
        for one in ["address", "new_key"] {
            assert_eq!(takes.contains(&json!(one)), can_edit);
        }
    }
    let (mut one, mut two) = (desk.window(), desk.window());
    one.greet(SECRET, None);
    two.greet(SECRET, None);
    // Until there is one, it says why there isn't.
    let ask = one.asks(json!({"is": "address"}));
    let said = one.until(ask).remove(0);
    assert_eq!(said["is"], "refused");
    assert_eq!(said["wrong"], "No agents can connect here");

    let at = link::Address {
        address: "http://127.0.0.1:7373/mcp/a-key".into(),
        key: "a-key".into(),
        was_damaged: false,
        made: None,
        instructions: "Look first.",
    };
    assert!(!format!("{at:?}").contains("a-key"));
    let given = at.clone();
    desk.does(move |dawai| dawai.address = Ok(given));
    let ask = one.asks(json!({"is": "address"}));
    let said = one.until(ask);
    let answer = json!({"is": "answer", "ask": ask, "address": at.address, "key": at.key, "instructions": at.instructions});
    assert_eq!(said, [answer]);
    // A new key is made elsewhere, one at a time for all windows. It too is only in the answer.
    let new = one.asks(json!({"is": "new_key"}));
    let ask = one.asks(json!({"is": "new_key"}));
    let wrong = one.until(ask).remove(0)["wrong"].to_string();
    assert!(wrong.contains("being made already"), "{wrong}");
    let made = link::Address {
        made: Some(5),
        ..at
    };
    desk.answers(desk.songs().remove(0), SongsWent::NewKey(made));
    let said = one.until(new).remove(0);
    assert_eq!((&said["key"], &said["made"]), (&json!("a-key"), &json!(5)));
    // The other window hears nothing of it: the next it's told is this.
    let ask = one.asks(adds(16));
    one.until(ask);
    two.hears("next");
    two.hears("change");
}

#[test]
fn every_window_hears_the_persons_new_name() {
    let desk = Desk::new();
    let (mut one, mut two) = (desk.window(), desk.window());
    let (hello, whole) = one.greet(SECRET, None);
    assert!(
        hello["takes"]
            .as_array()
            .unwrap()
            .contains(&json!("your_name"))
    );
    assert_eq!(whole["your_name"], "Sam");
    two.greet(SECRET, None);
    let ask = one.asks(json!({"is": "your_name"}));
    assert_eq!(one.until(ask).remove(0)["is"], "refused");

    let first = one.asks(json!({"is": "your_name", "name": "Ana"}));
    // Two connections have no order, so the other asks once this is there.
    let since = std::time::Instant::now();
    let asked = loop {
        if let Some(asked) = desk.songs().pop() {
            break asked;
        }
        assert!(since.elapsed() < Duration::from_secs(20), "it never came");
        std::thread::sleep(Duration::from_millis(2));
    };
    // One at a time, whichever window asks.
    let ask = two.asks(json!({"is": "your_name", "name": "Eve"}));
    let wrong = two.until(ask).remove(0)["wrong"].to_string();
    assert!(wrong.contains("being changed already"), "{wrong}");
    assert_eq!(asked.wants, link::OfSongs::YourName("Ana".into()));
    desk.answers_with(asked, SongsWent::Done, |dawai| {
        dawai.your_name = "Ana".into();
    });
    let news = json!({"is": "your_name", "your_name": "Ana"});
    let answer = json!({"is": "answer", "ask": first});
    assert_eq!(one.until(first), [news.clone(), answer]);
    assert_eq!(two.hears("your_name"), news);
    assert_eq!(desk.window().greet(SECRET, None).1["your_name"], "Ana");
}

/// It comes once, after the change it names, and is there for a window that comes later. Another song has its own.
#[test]
fn every_window_hears_a_line_that_is_no_change() {
    let desk = Desk::new();
    let (mut one, mut two) = (desk.window(), desk.window());
    assert_eq!(one.greet(SECRET, None).1["beside"], json!([]));
    two.greet(SECRET, None);
    // Gives the line as windows hear it.
    let saves = |id: u64, rack: &'static str| {
        let after = desk.does(move |dawai| {
            let newest = dawai.stage.song().since(0).next_back();
            let after = newest.map_or(0, |change| change.number);
            dawai.beside.add(BesideLine {
                after,
                date: 5,
                who: Who::new("a2"),
                name: Some("Moss".into()),
                did: Did::SavedRack(rack.into()),
            });
            after
        });
        json!({"id": id, "by": "a2", "name": "Moss", "after": after, "date": 5, "saved_rack": rack})
    };
    let first = saves(1, "Growl");
    for window in [&mut one, &mut two] {
        assert_eq!(window.hears("beside")["beside"], json!([first]));
    }
    let ask = one.asks(adds(16));
    let change = one.until(ask).pop().unwrap();
    two.hears("next");
    two.hears("change");
    let second = saves(2, "Dust");
    assert_eq!(second["after"], change["change"]["edit"]);
    for window in [&mut one, &mut two] {
        assert_eq!(window.hears("beside")["beside"], json!([second]));
    }
    let whole = desk.window().greet(SECRET, None).1;
    assert_eq!(whole["beside"], json!([first, second]));

    desk.does(|dawai| {
        dawai.stage = Stage::new(Song::new(common::song_tests::nodes()), 48_000.0);
        dawai.beside = Beside::default();
        dawai.run = 1;
    });
    assert_eq!(desk.window().greet(SECRET, None).1["beside"], json!([]));
}

/// Whatever a window asked for was about the last one, also if it only gets here now.
#[test]
fn another_song_sends_every_window_away_and_the_next_has_all_of_it() {
    let desk = Desk::new();
    let mut one = desk.window();
    let (hello, _) = one.greet(SECRET, None);
    let ask = one.asks(adds(16));
    one.until(ask);
    // It asks for something just as another song is opened.
    desk.does(|program| {
        program.stage = Stage::new(Song::new(common::song_tests::nodes()), 48_000.0);
        program.run = 1;
    });
    one.asks(adds(32));
    while one.hear().is_some() {}

    let back = json!({"run": hello["run"], "window": hello["window"], "answered": 1});
    let (again, whole) = desk.window().greet(SECRET, Some(back));
    assert_eq!(again["started"], hello["started"]);
    assert_ne!(again["run"], hello["run"]);
    let by = |hello: &Value| hello.get("opened_by").cloned();
    assert_eq!((by(&hello), by(&again)), (None, Some(json!("Moss"))));
    assert_eq!(again["before"], "First song");
    assert_eq!((again.get("back"), &whole["number"]), (None, &json!(0)));
    assert_eq!(whole["answers"], json!([]));
    let tempos = whole["song"].as_array().unwrap().iter();
    assert_eq!(tempos.filter(|one| one.get("bpm").is_some()).count(), 1);
}

fn a_list() -> SongsWent {
    SongsWent::Listed(vec![("First song".into(), true), ("Rain".into(), false)])
}

#[test]
fn what_a_window_asks_about_other_songs_holds_nothing_up() {
    let desk = Desk::new();
    let [mut one, mut two] = [desk.window(), desk.window()];
    one.greet(SECRET, None);
    two.greet(SECRET, None);
    let list = one.asks(json!({"is": "songs"}));
    let new = one.asks(json!({"is": "new_song", "name": "Rain"}));
    let ask = one.asks(adds(16));
    one.until(ask);
    let asked = desk.songs();
    let wants: Vec<OfSongs> = asked.iter().map(|one| one.wants.clone()).collect();
    assert_eq!(
        wants,
        [
            OfSongs::List,
            OfSongs::New {
                name: "Rain".into(),
                at: None
            }
        ]
    );

    // Only one at a time: for each window, and for opening among all of them.
    let refused = |window: &mut Window, what: Value| {
        let ask = window.asks(what);
        window.until(ask).pop().unwrap()["is"] == "refused"
    };
    assert!(refused(&mut one, json!({"is": "songs"})));
    let ask = two.asks(json!({"is": "songs"}));
    let another = json!({"is": "open_song", "name": "Rain"});
    assert!(refused(&mut two, another.clone()));
    assert!(refused(&mut two, json!({"is": "open_song"})));
    desk.answers(desk.songs().remove(0), a_list());
    let answer = two.until(ask).pop().unwrap();
    let songs = json!([{"name": "First song", "open": true}, {"name": "Rain"}]);
    assert_eq!(answer["songs"], songs);

    let mut asked = asked.into_iter();
    desk.answers(asked.next().unwrap(), a_list());
    assert_eq!(one.until(list).pop().unwrap()["songs"], songs);
    let wrong = "There's already a song called “Rain”.".to_string();
    let taken = SongsWent::Refused {
        wrong,
        field: Some("name"),
    };
    desk.answers(asked.next().unwrap(), taken);
    assert_eq!(one.until(new).pop().unwrap()["field"], "name");
    // Now there's room for the next.
    two.asks(another);
    let ask = two.asks(json!({"is": "pause"}));
    two.until(ask);
    assert_eq!(desk.songs().len(), 1);
}

/// Or a song could open long after its window was told that it wouldn't.
#[test]
fn once_a_window_was_told_that_it_took_too_long_nothing_can_come_of_it() {
    let desk = Desk::waiting(Song::new(common::song_tests::nodes()), Duration::ZERO);
    let mut window = desk.window();
    window.greet(SECRET, None);
    let ask = window.asks(json!({"is": "new_song", "name": "Rain"}));
    let wrong = window.until(ask).pop().unwrap()["wrong"].to_string();
    assert!(wrong.contains("may turn up in your songs later"), "{wrong}");
    let asked = desk.songs().remove(0);
    assert!(!asked.is_wanted()());
    // The disk is still busy with it, so there's no room for another.
    let ask = window.asks(json!({"is": "new_song", "name": "Snow"}));
    let wrong = window.until(ask).pop().unwrap()["wrong"].to_string();
    assert!(wrong.contains("already"), "{wrong}");
    // What it says now is for nobody.
    desk.answers(asked, a_list());
    let ask = window.asks(json!({"is": "pause"}));
    let all = window.until(ask);
    assert!(all.iter().all(|one| one.get("songs").is_none()), "{all:?}");
}

#[test]
fn a_sample_is_cut_into_equal_parts_or_at_its_hits() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    for wrong in [
        json!({"is": "cut", "sample": "a1"}),
        json!({"is": "cut", "into": "hits"}),
        json!({"is": "cut", "sample": "a1", "into": "beats"}),
        json!({"is": "cut", "sample": "a1", "into": 1}),
        json!({"is": "cut", "sample": "a1", "into": 65}),
    ] {
        let ask = window.asks(wrong.clone());
        assert_eq!(window.until(ask).pop().unwrap()["is"], "refused", "{wrong}");
    }
    window.asks(common::example("window-cut"));
    let ask = window.asks(json!({"is": "pause"}));
    window.until(ask);
    let cut = OfSongs::Cut {
        sample: Id::new(Kind::Sample, 1),
        into: CutInto::Hits,
    };
    assert_eq!(desk.songs().remove(0).wants, cut);
}

#[test]
fn a_sample_is_made_of_whole_bars_of_one_thing() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    for wrong in [
        json!({"is": "make_sample", "of": "t3"}),
        json!({"is": "make_sample", "bars": {"first": 5, "last": 8}}),
        json!({"is": "make_sample", "of": "Bass", "bars": {"first": 5, "last": 8}}),
        json!({"is": "make_sample", "of": "t3", "bars": {"first": 5}}),
    ] {
        let ask = window.asks(wrong.clone());
        assert_eq!(window.until(ask).pop().unwrap()["is"], "refused", "{wrong}");
    }
    let ask = window.asks(common::example("window-make_sample"));
    // One at a time.
    let twice = window.asks(common::example("window-make_sample"));
    let busy = window.until(twice).pop().unwrap()["wrong"].to_string();
    assert!(busy.contains("still making the last sample"), "{busy}");
    let asked = desk.songs().remove(0);
    let bars = OfSongs::MakeSample {
        of: Id::new(Kind::Track, 3),
        bars: Some((5, 8)),
        tail: Some("wrap".into()),
    };
    assert_eq!(asked.wants, bars);
    let made = SongsWent::Made {
        sample: Id::new(Kind::Sample, 9),
        number: 431,
        notes: vec![],
    };
    desk.answers(asked, made);
    let answer = json!({"is": "answer", "ask": ask, "number": 431, "sample": "a9"});
    assert_eq!(window.until(ask).pop().unwrap(), answer);
    // A row goes round by itself, so it has no bars.
    window.asks(json!({"is": "make_sample", "of": "r2"}));
    let later = window.asks(json!({"is": "pause"}));
    window.until(later);
    let row = OfSongs::MakeSample {
        of: Id::new(Kind::Row, 2),
        bars: None,
        tail: None,
    };
    assert_eq!(desk.songs().remove(0).wants, row);
}

#[test]
fn an_export_is_read_whole_or_refused_and_can_be_cancelled() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    for wrong in [
        json!({"bars": {"first": 1}}),
        json!({"name": 7}),
        json!({"stems": "yes"}),
        json!({"rate": null}),
        json!({"folder": "/Volumes/Mixes/Bounces"}),
    ] {
        let mut ask = json!({"is": "export", "depth": "24-bit", "rate": 48_000});
        ask.as_object_mut()
            .unwrap()
            .extend(wrong.as_object().unwrap().clone());
        let ask = window.asks(ask);
        assert_eq!(window.until(ask).pop().unwrap()["is"], "refused", "{wrong}");
    }
    // Once something that was asked later is answered, dawai has it.
    let arrived = |window: &mut Window| {
        let later = window.asks(json!({"is": "pause"}));
        window.until(later);
        desk.songs().remove(0)
    };
    let ask = window.asks(common::example("window-export"));
    let asked = arrived(&mut window);
    let wants = |stems, bars, name: Option<&str>, depth: &str, rate| {
        OfSongs::Export(WantsExport {
            depth: depth.into(),
            rate,
            name: name.map(String::from),
            bars,
            stems,
            folder: None,
        })
    };
    let all = wants(false, Some((17, 32)), Some("Rain song"), "24-bit", 48_000);
    assert_eq!(asked.wants, all);
    let going = link::Export {
        number: 2,
        name: "Rain song.wav".into(),
        by: Who::new("a1"),
        by_name: "Moss".into(),
        bars: Some((17, 32)),
        folder: None,
        apart: Default::default(),
        how: link::ExportIs::Going(0.0),
    };
    desk.does(move |program| program.exports.push(going));
    desk.answers(asked, SongsWent::Exports(2));
    let said = window.until(ask);
    assert_eq!(said.last().unwrap()["export"], 2);
    // The answer comes after the list that has it.
    assert_eq!(said[0]["exports"][0]["by_name"], "Moss");

    window.asks(common::example("window-export-stems"));
    let stems = arrived(&mut window).wants;
    assert_eq!(stems, wants(true, None, None, "32-bit float", 44_100));

    let ask = window.asks(json!({"is": "show_export", "export": "/Songs/Rain song.wav"}));
    let no = window.until(ask).pop().unwrap();
    let wrong = no["wrong"].to_string();
    assert!(wrong.contains("which export"), "{wrong}");
    let ask = window.asks(common::example("window-show_export"));
    let shows = arrived(&mut window);
    assert_eq!(shows.wants, OfSongs::ShowExport(2));
    desk.answers(shows, SongsWent::Shown);
    let said = window.until(ask).pop().unwrap();
    assert_eq!(said, json!({"is": "answer", "ask": ask}));

    let ask = window.asks(json!({"is": "cancel_export", "export": 3}));
    assert_eq!(window.until(ask).pop().unwrap()["why"], "not_there");
    let ask = window.asks(json!({"is": "cancel_export", "export": 2}));
    let said = window.until(ask);
    assert_eq!(said[0]["exports"][0]["how"], "cancelled");
    assert_eq!(said.last().unwrap()["is"], "answer");
}

#[test]
fn a_measurement_is_begun_replaced_and_cancelled() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    for wrong in [json!({}), json!({"what": "8 bars"}), json!({"what": 4})] {
        let mut ask = json!({"is": "measure"});
        let more = wrong.as_object().unwrap().clone();
        ask.as_object_mut().unwrap().extend(more);
        let ask = window.asks(ask);
        assert_eq!(window.until(ask).pop().unwrap()["is"], "refused", "{wrong}");
    }
    for (name, what) in [
        ("window-measure", "song"),
        ("window-measure-bars", "4 bars"),
    ] {
        let ask = window.asks(common::example(name));
        let said = window.until(ask);
        // The answer comes after the message that has it.
        assert_eq!(said[0]["measuring"]["what"], what);
        assert_eq!(said[0]["measuring"]["how"], "waiting");
        assert_eq!(said[1]["measuring"], said[0]["measuring"]["measuring"]);
    }
    // The first isn't there any more.
    let ask = window.asks(json!({"is": "cancel_measure", "measuring": 1}));
    assert_eq!(window.until(ask).pop().unwrap()["why"], "not_there");
    let ask = window.asks(json!({"is": "cancel_measure", "measuring": 2}));
    let said = window.until(ask);
    assert_eq!(said[0]["measuring"]["how"], "cancelled");
    assert_eq!(said[1]["is"], "answer");
    // The push of a limiter is one more thing to look for. Only the real one finds it: see crates/dawai/tests/measuring.rs.
    let ask = window.asks(common::example("window-measure-push"));
    assert_eq!(window.until(ask)[0]["measuring"]["what"], "push");
    let ask = window.asks(common::example("window-set_push"));
    let said = window.until(ask).pop().unwrap();
    assert_eq!(said["wrong"], "This dawai can't find a push");
}

/// A song with two tracks, and an agent's clip of 8 quarters on the first: the desk, the window, both tracks and the clip.
fn with_a_clip() -> (Desk, Window, [String; 3]) {
    let mut song = Song::new(common::song_tests::all_nodes());
    let (bass, mut steps) = song.new_track("Bass 2", 1, 1.0);
    let (lead, more) = song.new_track("Lead", 2, 2.0);
    steps.extend(more);
    let clip = song.new_id(Kind::Clip);
    let long = || Ticks::from_quarters(8.0).into();
    let fields = [
        ("in", bass.into()),
        ("name", "Line".into()),
        ("at", Ticks(0).into()),
        ("for", long()),
        ("loop", long()),
        ("from", Ticks(0).into()),
    ];
    steps.push(Step::make(clip, fields));
    song.edit(steps, agent()).unwrap();
    let desk = Desk::with(song);
    let mut window = desk.window();
    window.greet(SECRET, None);
    (desk, window, [bass, lead, clip].map(|id| id.to_string()))
}

/// Also of something that's gone from the song: then only the change knows where it was.
#[test]
fn each_change_says_which_tracks_its_about() {
    let (_desk, mut window, [bass, lead, clip]) = with_a_clip();
    let mut tracks = |steps: Value| {
        let ask = window.asks(json!({"is": "edit", "steps": steps}));
        let change = window.until(ask).pop().unwrap();
        assert_eq!(change["is"], "change", "{change}");
        change["tracks"].clone()
    };
    let renamed = json!({"set": clip, "field": "name", "now": "Another"});
    assert_eq!(tracks(json!([renamed])), json!([bass]));
    let copied = json!({"do": "copy_clips", "copies": [{"id": clip, "to": {"in": lead, "at": 32}}], "as": ["?one"]});
    assert_eq!(tracks(json!([copied])), json!([lead]));
    let named = json!({"set": lead, "field": "name", "now": "Solo"});
    assert_eq!(
        tracks(json!([{"remove": clip}, named])),
        json!([bass, lead])
    );
}

fn records(desk: &Desk) -> Records {
    desk.does(|dawai| dawai.stage.song().records().clone())
}

/// What an action makes gets its name for the steps after it, and one undo takes back all of it.
#[test]
fn an_edit_can_have_actions_and_steps_about_what_they_made() {
    let (desk, mut window, [bass, lead, clip]) = with_a_clip();
    let before = records(&desk);
    let ask = window.asks(json!({"is": "edit", "steps": [
        {"do": "copy_track", "id": bass, "as": "?track"},
        {"do": "put_clip", "name": "Reply", "loop": 4, "from": 0, "to": {"in": "?track", "at": 16, "for": 8},
         "notes": [{"at": 0, "pitch": 46, "len": 1, "vel": 100}], "as": "?reply"},
        {"set": "?reply", "field": "name", "now": "Reply again"},
        {"do": "copy_clips", "copies": [
            {"id": clip, "to": {"in": lead, "at": 32}},
            {"id": clip, "to": {"in": lead, "row": "new"}},
        ], "as": ["?one", "?two"]},
        {"do": "put_mark", "kind": "tempo", "at": 16, "bpm": 90, "then": "hold", "as": "?tempo"},
        {"do": "reorder", "id": lead, "place": "first"},
    ]}));
    let answer = window.until(ask).pop().unwrap();
    assert_eq!(answer["is"], "change", "{answer}");
    let answer = &answer["answer"];
    let id = |name: &str| answer["ids"][name].as_str().expect(name).to_string();
    let after = records(&desk);
    let name = |of: &str| after.name(of.parse().unwrap()).unwrap().to_string();
    assert_eq!(name(&id("?track")), "Bass 3");
    assert_eq!(name(&id("?reply")), "Reply again");
    let row = after.value(id("?two").parse().unwrap(), "row").unwrap();
    assert_eq!(name(&row.id().unwrap().to_string()), "Scene 1");
    assert!(after.get(id("?tempo").parse().unwrap()).is_some());
    assert_eq!(
        answer["outcome"]["copied"],
        json!([
            {"id": bass, "copy": id("?track")},
            {"id": clip, "copy": id("?one")},
            {"id": clip, "copy": id("?two")},
        ])
    );
    let ask = window.asks(json!({"is": "undo", "number": records_number(&desk)}));
    window.until(ask);
    assert!(before == records(&desk));

    // The tempo at this place is like that already: nothing is changed, and the name is for that one.
    let start = before.of(Kind::Tempo).next().unwrap().0;
    let ask = window.asks(json!({"is": "edit", "steps": [
        {"do": "move_marks", "moves": [{"id": start.to_string(), "at": 0}]},
    ]}));
    assert_eq!(
        window.until(ask).pop().unwrap(),
        json!({"is": "answer", "ask": ask})
    );
}

/// The newest change.
fn records_number(desk: &Desk) -> u64 {
    desk.does(|dawai| dawai.stage.song().since(0).next_back().unwrap().number)
}

/// Puts other names in for some, wherever they are.
fn renamed(json: &mut Value, names: &[(&str, String)]) {
    match json {
        Value::String(text) => {
            if let Some((_, name)) = names.iter().find(|(from, _)| from == text) {
                *text = name.clone();
            }
        }
        Value::Array(all) => all.iter_mut().for_each(|one| renamed(one, names)),
        Value::Object(all) => all.values_mut().for_each(|one| renamed(one, names)),
        _ => {}
    }
}

/// An agent's edit that waits goes, in the change that the answer is in. With nothing of an agent's there's no change.
#[test]
fn a_window_stops_the_agents() {
    let (desk, mut window) = plays();
    let waits = agents_tempo(&desk, 100.0, None, 9);
    let ask = window.asks(json!({"is": "stop_agents"}));
    let answer = window.until(ask).pop().unwrap();
    assert_eq!(answer["is"], "change", "{answer}");
    let stopped = json!({"cancelled": 1, "ramps": 0, "players": 0, "stays": []});
    assert_eq!(answer["answer"]["stopped"], stopped, "{answer}");
    let undoes = json!([waits]);
    assert_eq!(answer["change"]["undoes"], undoes);

    let ask = window.asks(json!({"is": "stop_agents"}));
    let answer = window.until(ask).pop().unwrap();
    assert_eq!(answer["is"], "answer");
    assert_eq!(answer["stopped"]["cancelled"], 0);
}

/// Each example in messages/ that has an action, on a song with something for all of them.
#[test]
fn every_example_of_an_action_is_done() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/messages");
    let mut done = 0;
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        // A sound is made of real nodes, which this crate's tests don't have: crates/dawai/tests/sounds.rs does that one.
        if !text.contains("\"do\"") || text.contains("add_sound") {
            continue;
        }
        let mut song = Song::new(common::song_tests::nodes_with_a_macro());
        let mut draft = song.draft();
        let mut track = |name: &str| {
            let name = name.into();
            draft
                .add_track(AddTrack {
                    name,
                    ..AddTrack::default()
                })
                .unwrap()
        };
        let tracks = [track("Bass"), track("Lead")];
        let clip = |at: f64, long: f64| NewClip {
            name: "Line".into(),
            repeats: Ticks::from_quarters(4.0),
            from: Ticks(0),
            notes: vec![],
            curves: vec![],
            signature: None,
            to: ClipAt::Song {
                track: tracks[0],
                at: Ticks::from_quarters(at),
                long: Some(Ticks::from_quarters(long)),
            },
        };
        let first = draft.put_clip(clip(0.0, 16.0)).unwrap().clip;
        let second = draft.put_clip(clip(24.0, 8.0)).unwrap().clip;
        let verse = vec![("name", "Verse".into())];
        let section = draft
            .put_mark(Kind::Section, Ticks::from_quarters(16.0), verse)
            .unwrap();
        let rows = ["Row 1", "Row 2"].map(|name| draft.add_row(name).unwrap());
        let add = AddNode {
            place: Place::In(tracks[0]),
            is: "wobbler".into(),
            name: "It".into(),
            box_name: String::new(),
            set: vec![],
        };
        let node = draft.add_node(add).unwrap().node;
        let add = AddNode {
            place: Place::In(tracks[0]),
            is: "loud".into(),
            name: "After it".into(),
            box_name: String::new(),
            set: vec![],
        };
        let second_node = draft.add_node(add).unwrap().node;
        let add = AddNode {
            place: Place::In(tracks[0]),
            is: "crate".into(),
            name: "Drums".into(),
            box_name: String::new(),
            set: vec![],
        };
        let drums = draft.add_node(add).unwrap().node;
        let drum = draft.new_id(Kind::Entry);
        let fields = [
            ("in", drums.into()),
            ("list", "rows".into()),
            ("order", 1.0.into()),
            ("set.note", 46i64.into()),
        ];
        draft.step(Step::make(drum, fields)).unwrap();
        let quarters = Ticks::from_quarters;
        let note = |at: f64, pitch| NewNote {
            at: quarters(at),
            pitch,
            len: quarters(0.5),
            vel: 90,
        };
        let notes = vec![note(0.0, 46), note(1.0, 50)];
        draft.put_notes(first, notes).unwrap();
        let points = vec![Timed {
            at: quarters(4.0),
            value: 30.0.into(),
            line: false,
        }];
        let of = CurveOf {
            node,
            setting: "depth".into(),
            clip: None,
        };
        let put = PutPoints {
            of,
            points,
            jump: false,
        };
        let curve = draft.put_points(put).unwrap().unwrap();
        let hold = HoldSwitch {
            track: tracks[0],
            node: Some(node),
            is: "wobbler".into(),
            name: String::new(),
            switch: "hold".into(),
            with: vec![("count".into(), 5i64.into())],
            from: quarters(8.0),
            until: quarters(12.0),
        };
        draft.hold_switch(hold).unwrap();
        // For what's done to a rack that's there, the first two devices are one.
        let rack = text
            .contains("\"k1\"")
            .then(|| draft.group(&[node, second_node], "It too").unwrap());
        let steps = draft.done().0;
        song.edit(steps, agent()).unwrap();
        let of = |id, kind| song.records().naming_of(id, kind).collect::<Vec<Id>>();
        let (notes, points) = (of(first, Kind::Note), of(curve, Kind::Point));
        let names = [
            ("x1", notes[0]),
            ("x2", notes[1]),
            ("p1", points[0]),
            ("i1", drum),
            ("t1", tracks[0]),
            ("t2", tracks[1]),
            ("c1", first),
            ("c2", second),
            ("s1", section),
            ("r1", rows[0]),
            ("n1", node),
            ("n2", second_node),
        ];
        let racks = rack.map(|rack| ("k1", rack));
        let names = names.into_iter().chain(racks);
        let names: Vec<_> = names.map(|(name, id)| (name, id.to_string())).collect();
        let mut asks = serde_json::from_str(&text).unwrap();
        renamed(&mut asks, &names);
        let desk = Desk::with(song);
        let mut window = desk.window();
        window.greet(SECRET, None);
        let ask = window.asks(asks);
        let answer = window.until(ask).pop().unwrap();
        assert_eq!(answer["is"], "change", "{}: {answer}", path.display());
        done += 1;
    }
    assert_eq!(done, 41);
}

/// The change says which bars were moved, so a window can take its loop along. So does the change that takes it back.
#[test]
fn a_change_says_which_bars_it_put_in_or_took_out() {
    let (desk, mut window, [bass, _, clip]) = with_a_clip();
    let mut moved = |ask: Value| {
        let ask = window.asks(ask);
        let answer = window.until(ask).pop().unwrap();
        assert_eq!(answer["is"], "change", "{answer}");
        answer["change"].get("moved_bars").cloned()
    };
    let edit = |steps: Value| json!({"is": "edit", "steps": steps});
    let bars = |by: i64| Some(json!([{"at": 4, "by": by * 4, "bar": 2, "bars": by}]));
    let undo = || json!({"is": "undo", "number": records_number(&desk)});
    let put_in = json!({"do": "insert_bars", "at": 4, "long": 8});
    let taken_out = json!({"do": "remove_bars", "from": 4, "until": 16});
    assert_eq!(moved(edit(json!([put_in]))), bars(2));
    assert_eq!(moved(undo()), bars(-2));
    assert_eq!(moved(edit(json!([taken_out]))), bars(-3));
    // The clip was 8 quarters long, and all but the first bar of it is gone.
    let long = records(&desk).value(clip.parse().unwrap(), "for").unwrap();
    assert_eq!(long, Ticks::from_quarters(4.0).into());
    assert_eq!(moved(undo()), bars(3));
    let named = json!({"set": bass, "field": "name", "now": "Low"});
    assert_eq!(moved(edit(json!([named]))), None);
    // Started again with one bar more: what it had put in comes out, and then both go in.
    let again = |long: i64| {
        let step = json!({"do": "insert_bars", "at": 4, "long": long});
        json!({"is": "edit", "group": "more bars", "again": true, "steps": [step]})
    };
    assert_eq!(moved(again(4)), bars(1));
    let both = [bars(-1), bars(2)].map(|one| one.unwrap()[0].clone());
    assert_eq!(moved(again(8)), Some(json!(both)));
}

/// Bars are put in and taken out whole, and nothing that isn't known is passed over.
#[test]
fn bars_that_cant_be_put_in_or_taken_out_are_refused() {
    let (desk, mut window, [bass, ..]) = with_a_clip();
    let before = records(&desk);
    for (step, wrong) in [
        (
            json!({"do": "insert_bars", "at": 5, "long": 4}),
            "inside bar 2",
        ),
        (
            json!({"do": "insert_bars", "at": 4, "long": 3}),
            "whole bars",
        ),
        (
            json!({"do": "remove_bars", "from": 4, "until": 7}),
            "inside bar 2",
        ),
        (json!({"do": "insert_bars", "at": 4}), "long"),
        (
            json!({"do": "remove_bars", "from": 4, "until": 8, "bars": 1}),
            "bars",
        ),
        (
            json!({"do": "insert_bars", "at": 4, "long": 4, "fills": [{"node": bass}]}),
            "switch",
        ),
    ] {
        let ask = window.asks(json!({"is": "edit", "steps": [step]}));
        let answer = window.until(ask).pop().unwrap();
        assert_eq!(answer["is"], "refused", "{answer}");
        assert!(
            answer["wrong"].as_str().unwrap().contains(wrong),
            "{answer}"
        );
        assert!(before == records(&desk), "{answer}");
    }
}

#[test]
fn a_refused_action_leaves_the_song_as_it_was_and_says_which_step() {
    let (desk, mut window, [bass, lead, clip]) = with_a_clip();
    let before = records(&desk);
    let mut refused = |steps: Value| {
        let ask = window.asks(json!({"is": "edit", "steps": steps}));
        let answer = window.until(ask).pop().unwrap();
        assert_eq!(answer["is"], "refused", "{answer}");
        assert!(before == records(&desk), "{answer}");
        answer
    };
    let track = json!({"do": "add_track", "as": "?new"});
    let split = json!({"do": "split_clip", "id": clip, "at": 20});
    let answer = refused(json!([track, split, track]));
    // Two can't have one name, and that's looked at before anything is done.
    assert_eq!(answer.get("step"), None);
    let answer = refused(json!([track, split]));
    assert_eq!(
        (&answer["step"], &answer["id"], &answer["name"]),
        (&json!(1), &json!(clip), &json!("\"Line\" on Bass 2"))
    );
    // Only the song as a whole refuses this one: the action before it makes many steps.
    let bad = json!({"set": lead, "field": "colour", "now": 99});
    let answer = refused(json!([track, bad]));
    assert_eq!((&answer["step"], &answer["id"]), (&json!(1), &json!(lead)));
    // An action after a step that left a clip without something it needs, or with a time that no song has.
    let half = |without: &str| {
        let mut clip = json!({"id": "?half", "kind": "clip", "in": bass, "name": "Half", "loop": 4, "from": 0, "at": 16, "for": 8});
        clip.as_object_mut().unwrap().remove(without);
        json!({"make": clip})
    };
    let split_half = json!({"do": "split_clip", "id": "?half", "at": 20});
    let cleared = json!({"set": clip, "field": "from"});
    let trim = json!({"do": "trim_clip", "id": clip, "at": 2, "until": 6});
    let some_bars = json!({"do": "clear", "tracks": [bass], "from": 2, "until": 4});
    let far = |field: &str| json!({"set": clip, "field": field, "now": 1e18});
    let middle = json!({"do": "split_clip", "id": clip, "at": 4});
    for steps in [
        json!([half("from"), split_half]),
        json!([half("loop"), split_half]),
        json!([half("in"), split_half]),
        json!([cleared, trim]),
        json!([cleared, some_bars]),
        json!([far("from"), trim]),
        json!([far("for"), middle]),
        json!([far("at"), far("for"), middle]),
        json!([far("at"), far("for"), some_bars]),
    ] {
        refused(steps);
    }
    // Nothing that isn't known is left out in silence.
    for wrong in [
        json!({"do": "make_coffee"}),
        json!({"do": "clear", "tracks": [bass], "from": 0, "until": 4, "gently": true}),
        json!({"do": "clear", "tracks": [bass], "from": 0}),
        json!({"do": "clear", "tracks": [bass], "from": 0, "until": 1e18}),
        json!({"do": "move_clips", "moves": [{"id": clip, "to": {"in": lead, "at": 0, "row": "new"}}]}),
        json!({"do": "copy_clips", "copies": [], "as": ["?one"]}),
        json!({"do": "copy_bars", "tracks": [bass], "from": 0, "until": 4, "to": 8, "as": ["?one"]}),
        json!({"do": "put_mark", "kind": "section", "at": 4, "name": "Verse", "bpm": 90}),
        json!({"do": "reorder", "id": lead, "place": "somewhere"}),
        json!({"do": "shape", "in": clip, "tool": "make_coffee"}),
        json!({"do": "shape", "in": clip, "tool": "transpose", "with": {"semitones": "up"}}),
        json!({"do": "shape", "in": clip, "tool": "transpose", "from": 0}),
        json!({"do": "shape", "in": clip, "tool": "transpose", "notes": [], "from": 0, "until": 4}),
    ] {
        refused(json!([track, wrong]));
    }
}

/// A wobbler on Bass, and its curve, whose first point is at 4.
fn with_a_curve() -> (Desk, Window, [String; 3]) {
    let (desk, mut window, [bass, ..]) = with_a_clip();
    let track: Id = bass.parse().unwrap();
    let node = desk.does(move |dawai| {
        let mut made = None;
        let steps = dawai.stage.make_steps(|song| {
            let mut draft = song.draft();
            let add = AddNode {
                place: Place::In(track),
                is: "wobbler".into(),
                name: "It".into(),
                box_name: String::new(),
                set: vec![],
            };
            made = Some(draft.add_node(add).unwrap().node);
            draft.done().0
        });
        dawai.stage.edit(steps, Ask::person(agent())).unwrap();
        made.unwrap().to_string()
    });
    let put = json!({"do": "put_points", "as": "?curve", "node": node, "setting": "depth", "points": [
        {"at": 4, "value": 20, "then": "line"}, {"at": 8, "value": 60.5, "then": "hold"},
    ]});
    let ask = window.asks(json!({"is": "edit", "steps": [put]}));
    let answer = window.until(ask).pop().unwrap();
    let curve = answer["answer"]["ids"]["?curve"].as_str().unwrap().into();
    (desk, window, [bass, node, curve])
}

/// Each point of a curve in quarter notes, with its value.
fn points(desk: &Desk, curve: &str) -> Vec<(f64, f64)> {
    let song = records(desk);
    let all = song.naming_of(curve.parse().unwrap(), Kind::Point);
    let all = all.map(|id| {
        let of = |field| song.value(id, field).unwrap();
        let at = of("at").time().unwrap().0 as f64 / TICKS_PER_QUARTER as f64;
        (at, of("value").number().unwrap())
    });
    let mut all: Vec<(f64, f64)> = all.collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

/// The window's numbers are often written as whole ones, such as 40 for 40.0.
#[test]
fn a_whole_number_is_a_point_like_any_other() {
    let (desk, mut window, [_, node, curve]) = with_a_curve();
    // The same value on a point that has it already makes no jump.
    let same = json!({"do": "put_points", "node": node, "setting": "depth", "jump": true,
        "points": [{"at": 4, "value": 20, "then": "line"}]});
    let ask = window.asks(json!({"is": "edit", "steps": [same]}));
    assert_eq!(window.until(ask).pop().unwrap()["is"], "answer");
    // A line that's cut has the value it had there: halfway from 20 to 60.5.
    let cut = json!({"do": "replace_stretch", "node": node, "setting": "depth", "from": 6, "until": 7,
        "points": [{"at": 6, "value": 90, "then": "hold"}]});
    let ask = window.asks(json!({"is": "edit", "steps": [cut]}));
    assert_eq!(window.until(ask).pop().unwrap()["is"], "change");
    let all = points(&desk, &curve);
    let values: Vec<f64> = all.iter().map(|(_, value)| value.round()).collect();
    assert_eq!(values, [20.0, 40.0, 90.0, 50.0, 61.0], "{all:?}");
}

/// A setting that's recorded in several edits with one group, as a window does.
#[test]
fn a_recorded_knob_goes_on_only_in_its_own_group() {
    let (_desk, mut window, [_, node, _]) = with_a_curve();
    let mut records = |setting: &str, from: i64, group: &str| {
        let take = json!({"do": "replace_stretch", "node": node, "setting": setting, "from": from, "until": from + 1,
            "points": [{"at": from, "value": 5, "then": "hold"}], "goes_on": true});
        let ask = window.asks(json!({"is": "edit", "steps": [take], "group": group}));
        let answer = window.until(ask).pop().unwrap();
        assert_eq!(answer["is"], "change", "{answer}");
        answer["answer"]["outcome"]["came_back"].clone()
    };
    let came_back = |setting: &str| json!([{"node": node, "setting": setting}]);
    assert_eq!(records("speed", 16, "take 1"), Value::Null);
    assert_eq!(records("speed", 20, "take 1"), Value::Null);
    assert_eq!(records("speed", 24, "take 2"), came_back("speed"));
    assert_eq!(records("depth", 16, "take 3"), came_back("depth"));
}

/// Plain steps aren't looked at before all of an edit is done, so an action can come upon anything.
#[test]
fn an_action_refuses_what_an_earlier_step_left_unfinished() {
    let (desk, mut window, [bass, node, curve]) = with_a_curve();
    let before = records(&desk);
    let mut ids = before.naming_of(curve.parse().unwrap(), Kind::Point);
    let point = ids.next().unwrap().to_string();
    drop(ids);
    let clear = |field: &str| json!({"set": point, "field": field});
    let far = |field: &str| json!({"set": point, "field": field, "now": 1e18});
    let move_it = json!({"do": "move_points", "moves": [{"id": point, "at": 5, "value": 60}]});
    let cut = json!({"do": "replace_stretch", "node": node, "setting": "depth", "from": 6, "until": 7, "points": []});
    let clip = json!({"do": "put_clip", "as": "?clip", "name": "Odd", "loop": 4, "from": 0, "to": {"in": bass, "at": 32},
        "notes": [{"at": 0, "pitch": 46, "len": 1, "vel": 100}]});
    let odd = |field: &str, now: Value| json!({"set": "?clip", "field": field, "now": now});
    let snap = json!({"do": "shape", "in": "?clip", "tool": "snap"});
    let odd_note = json!({"make": {"id": "?note", "kind": "note", "in": "?clip", "at": 1e18, "pitch": i64::MAX, "len": 1e18, "vel": i64::MAX}});
    for steps in [
        json!([clear("at"), move_it]),
        json!([clear("value"), move_it]),
        json!([clear("then"), move_it]),
        json!([far("at"), move_it]),
        json!([far("at"), cut]),
        json!([clip, odd("top", 0.into()), odd("bottom", 0.into()), snap]),
        json!([clip, odd("loop", 1e18.into()), snap]),
        json!([clip, odd("loop", (-4).into()), snap]),
        json!([clip, odd_note, snap]),
    ] {
        let ask = window.asks(json!({"is": "edit", "steps": steps}));
        let answer = window.until(ask).pop().unwrap();
        assert_eq!(answer["is"], "refused", "{answer}");
        assert!(before == records(&desk), "{answer}");
    }
}

/// A line between two whole numbers gets a step for each number it passes, so one far outside the range is refused before that.
#[test]
fn many_values_are_only_made_few_if_the_setting_can_have_them() {
    let (desk, mut window, [_, node, _]) = with_a_curve();
    let before = records(&desk);
    let mut take = |setting: &str, to: Value| {
        let take = json!({"do": "replace_stretch", "node": node, "setting": setting, "from": 16, "until": 20, "within": 0.01,
            "points": [{"at": 16, "value": 1, "then": "line"}, {"at": 19, "value": to, "then": "hold"}]});
        let ask = window.asks(json!({"is": "edit", "steps": [take]}));
        window.until(ask).pop().unwrap()
    };
    for (setting, to) in [
        ("count", 2_000.into()),
        ("depth", 101.into()),
        ("count", "a".into()),
    ] {
        let answer = take(setting, to);
        // Without that look, the refusal would come at the very end, and be about a point.
        assert_eq!(
            (&answer["is"], &answer["id"]),
            (&json!("refused"), &json!(node)),
            "{answer}"
        );
        assert!(before == records(&desk));
    }
    assert_eq!(take("count", 8.into())["is"], "change");
}

/// The same limit as for agents: everyone waits while the notes are worked out.
#[test]
fn note_tools_take_so_many_notes_in_one_edit() {
    let (_desk, mut window, [_, _, clip]) = with_a_clip();
    let notes: Vec<Value> = (0..2_600)
        .map(|n| json!({"at": (n / 100) as f64 / 8.0, "pitch": n % 100, "len": 0.1, "vel": 90}))
        .collect();
    let put = json!({"do": "put_notes", "in": clip, "notes": notes});
    let ask = window.asks(json!({"is": "edit", "steps": [put]}));
    assert_eq!(window.until(ask).pop().unwrap()["is"], "change");
    let up = json!({"do": "shape", "in": clip, "tool": "transpose", "with": {"semitones": 1}});
    let ask = window.asks(json!({"is": "edit", "steps": [up, up]}));
    let answer = window.until(ask).pop().unwrap();
    assert_eq!(answer["is"], "refused", "{answer}");
    let ask = window.asks(json!({"is": "edit", "steps": [up]}));
    assert_eq!(window.until(ask).pop().unwrap()["is"], "change");
}

#[test]
fn a_loop_that_is_doubled_says_how_much_past_its_end_was_removed() {
    let (_desk, mut window, [_, _, clip]) = with_a_clip();
    let notes = [0, 7, 9, 10].map(|at| json!({"at": at, "pitch": 40, "len": 2, "vel": 90}));
    let put = json!({"do": "put_notes", "in": clip, "notes": notes});
    let ask = window.asks(json!({"is": "edit", "steps": [put]}));
    window.until(ask);
    let double = json!({"do": "double_loop", "id": clip});
    let mut doubled = || {
        let ask = window.asks(json!({"is": "edit", "steps": [double]}));
        window.until(ask).pop().unwrap()
    };
    let answer = doubled();
    let told = &answer["answer"]["outcome"]["past_end"];
    let should = json!([{"id": clip, "notes": 2, "points": 0}]);
    assert_eq!(told, &should, "{answer}");
    assert_eq!(doubled()["answer"].get("outcome"), None);
}

/// What else it cost is in the lines.
#[test]
fn a_larger_action_is_told_as_what_the_person_did() {
    let (_desk, mut window, [_, _, clip]) = with_a_clip();
    let split = json!({"do": "split_clip", "id": clip, "at": 4});
    let ask = window.asks(json!({"is": "edit", "steps": [split]}));
    let answer = window.until(ask).pop().unwrap();
    let title = &answer["change"]["title"];
    assert_eq!(title, "split \"Line\" on Bass 2 at bar 2", "{answer}");
}

/// A plain edit has an outcome too, and is refused in the words it always was: with who is behind it.
#[test]
fn a_plain_edit_says_what_it_cost_and_is_refused_as_before() {
    let (desk, mut window, [bass, lead, clip]) = with_a_clip();
    let (from, to) = (bass.clone(), lead.clone());
    desk.does(move |dawai| {
        let steps = dawai.stage.make_steps(|song| {
            let mut draft = song.draft();
            let add = AddNode {
                place: Place::In(to.parse().unwrap()),
                is: "wobbler".into(),
                name: "Duck".into(),
                box_name: String::new(),
                set: vec![],
            };
            let node = draft.add_node(add).unwrap().node;
            let cable = draft.new_id(Kind::Cable);
            let fields = [
                ("from", Id::into(from.parse().unwrap())),
                ("tap", "raw".into()),
                ("to", node.into()),
                ("into", "trigger".into()),
            ];
            draft.step(Step::make(cable, fields)).unwrap();
            draft.done().0
        });
        dawai.stage.edit(steps, Ask::person(agent())).unwrap();
    });
    let clips = json!({"make": {"id": "?over", "kind": "clip", "in": bass, "name": "Over", "loop": 4, "from": 0, "at": 4, "for": 4}});
    let ask = window.asks(json!({"is": "edit", "steps": [clips]}));
    let refused = window.until(ask).pop().unwrap();
    assert_eq!(
        (
            &refused["id"],
            &refused["step"],
            &refused["causes"][0]["id"],
            &refused["causes"][0]["who"]
        ),
        (&json!("?over"), &json!(0), &json!(clip), &json!("a2"))
    );
    let ask = window.asks(json!({"is": "edit", "steps": [{ "remove": bass }]}));
    let answer = window.until(ask).pop().unwrap();
    let lost = answer["answer"]["outcome"]["lost_trigger"]
        .as_array()
        .unwrap();
    assert_eq!(lost.len(), 1, "{answer}");
    let ask = window
        .asks(json!({"is": "edit", "steps": [{"set": lead, "field": "name", "now": "Solo"}]}));
    let answer = window.until(ask).pop().unwrap();
    assert_eq!(
        answer["answer"],
        json!({ "ask": ask }),
        "it did nothing else"
    );
}

/// A song with a node whose speed can be turned.
fn with_a_knob() -> (Desk, Id) {
    let mut song = Song::new(common::song_tests::nodes());
    let (track, mut steps) = song.new_track("Bass", 1, 1.0);
    let node = song.new_id(Kind::Node);
    let fields = [
        ("in", track.into()),
        ("is", "wobbler".into()),
        ("name", "It".into()),
        ("on", true.into()),
    ];
    steps.push(Step::make(node, fields));
    song.edit(steps, agent()).unwrap();
    (Desk::with(song), node)
}

#[test]
fn every_window_hears_where_a_hand_has_a_knob_and_then_of_one_edit() {
    let (desk, node) = with_a_knob();
    let [mut one, mut two] = [desk.window(), desk.window()];
    one.greet(SECRET, None);
    two.greet(SECRET, None);
    let hand = |is: &str, now: i64| json!({"is": is, "group": "turn 1", "all": [{"set": node.to_string(), "field": "set.speed", "now": now}]});
    for now in [900, 950] {
        let ask = one.asks(hand("turn", now));
        assert_eq!(are(&one.until(ask)), ["moved", "answer"]);
        let moved = &two.hears("moved")["moved"][0];
        assert_eq!(moved["now"].as_f64(), Some(now as f64));
        assert_eq!(moved["on"], true);
    }
    let ask = one.asks(hand("let_go", 1_000));
    let last = one.until(ask).pop().unwrap();
    assert_eq!(last["change"]["did"][0]["now"].as_f64(), Some(1_000.0));
    assert_eq!(one.hears("moved")["moved"], json!([]), "after the change");

    // Escape.
    let ask = one.asks(hand("turn", 50));
    one.until(ask);
    let mut back = hand("let_go", 0);
    back["all"][0].as_object_mut().unwrap().remove("now");
    back["back"] = true.into();
    let ask = one.asks(back);
    assert_eq!(are(&one.until(ask)), ["moved", "answer"]);
    // A hand moves nothing but numbers.
    let mut wrong = hand("turn", 0);
    wrong["all"][0]["now"] = "fast".into();
    // Nor nothing, one twice, or more than 64.
    let with = |all: Vec<Value>| json!({"is": "turn", "group": "turn 1", "all": all});
    let speed = json!({"set": node.to_string(), "field": "set.speed", "now": 70});
    let many =
        (0..65).map(|i| json!({"set": format!("n{}", 900 + i), "field": "set.speed", "now": 1}));
    let twice = with(vec![speed.clone(), speed.clone()]);
    for wrong in [wrong, with(vec![]), twice, with(many.collect())] {
        let ask = one.asks(wrong);
        assert_eq!(are(&one.until(ask)), ["refused"]);
    }
}

#[test]
fn a_window_that_goes_with_a_hand_on_a_knob_leaves_one_edit() {
    let (desk, node) = with_a_knob();
    let [mut one, mut two] = [desk.window(), desk.window()];
    one.greet(SECRET, None);
    let (_, whole) = two.greet(SECRET, None);
    let mut last = 0;
    for now in [900, 950] {
        last = one.asks(json!({"is": "turn", "group": "turn 1", "all": [{"set": node.to_string(), "field": "set.speed", "now": now}]}));
    }
    one.until(last);
    drop(one);
    let change = loop {
        let next = two.hear().unwrap();
        if next["is"] == "change" {
            break next;
        }
    };
    assert_eq!(change["change"]["after"], whole["number"]);
    assert_eq!(change["change"]["did"][0]["now"].as_f64(), Some(950.0));
    assert_eq!(two.hears("moved")["moved"], json!([]));
}

/// One marker for every window. The song stays where it is, and it's no edit.
#[test]
fn a_window_moves_the_play_marker_and_every_window_is_told() {
    let desk = Desk::new();
    let [mut window, mut other] = [desk.window(), desk.window()];
    let whole = window.greet(SECRET, None).1;
    assert_eq!(whole["play_marker"], json!({"at": 0.0}));
    other.greet(SECRET, None);
    let ask = window.asks(json!({"is": "play_marker", "at": 64}));
    let all = window.until(ask);
    // While nothing plays, the bars that come next are those that Play would give.
    assert_eq!(are(&all), ["play_marker", "bars", "answer"]);
    assert_eq!(all[0]["play_marker"], json!({"at": 64.0}));
    assert_eq!(other.hears("play_marker"), all[0]);
    desk.does(|dawai| assert_eq!(dawai.stage.now().song, Ticks(0)));
    // The same place again is no news.
    let ask = window.asks(json!({"is": "play_marker", "at": 64}));
    assert_eq!(are(&window.until(ask)), ["answer"]);
    assert_eq!(
        desk.window().greet(SECRET, None).1["play_marker"],
        json!({"at": 64.0})
    );
}

/// Everyone sees one loop, and the bars that come next.
#[test]
fn a_window_loops_some_bars_and_is_told_what_comes() {
    let (desk, mut window) = plays();
    let ask = window.asks(json!({"is": "loop", "from": 0, "to": 7}));
    let all = window.until(ask);
    assert_eq!(are(&all), ["loop", "bars", "answer"]);
    // Out to whole bars.
    let now = json!({"from": 0.0, "to": 8.0, "on": true, "by": "p1", "switched_by": "p1"});
    assert_eq!(all[0]["loop"], json!({ "now": now }));
    let bars = all[1]["bars"].as_array().unwrap();
    assert_eq!(bars.len(), 8);
    let goes: Vec<i64> = bars
        .iter()
        .map(|bar| bar["bar"].as_i64().unwrap())
        .collect();
    assert!(goes.windows(2).all(|two| two[0] + two[1] == 3), "{goes:?}");
    // The first one is right here, where it already is.
    for bar in bars {
        let goes = bar["bar"] == 1 && bar["running"] != 0.0;
        assert_eq!(bar.get("goes").is_some(), goes, "{bar}");
    }
    // Anywhere else it waits for the next bar line.
    desk.does(|dawai| drop(dawai.stage.play_to(24_000)));
    let ask = window.asks(json!({"is": "loop", "from": 32, "to": 36}));
    let mut all = window.until(ask);
    assert_eq!(all.remove(0)["is"], "bars"); // the first one is under way
    assert_eq!(
        are(&all),
        ["waiting", "loop", "play_marker", "bars", "answer"]
    );
    assert_eq!(all[0]["waiting"][0]["title"], "loop bar 9");
    assert_eq!(all[1]["loop"]["waiting"]["from"], 32.0);
    // Play begins with the bars that a person has chosen, from now on.
    assert_eq!(all[2]["play_marker"], json!({"at": 32.0}));
    assert_eq!(all[3]["bars"][0]["bar"], 9);
    assert_eq!(all[3]["bars"][0]["waits"], true);
    let ask = window.asks(json!({"is": "loop", "set": "off"}));
    let all = window.until(ask);
    assert_eq!(all[1]["loop"]["now"]["on"], false);
}

/// It plays a song with a track that has one clip in a row of the grid: the desk, the window, the track, the clip and the row.
fn with_a_clip_in_the_grid() -> (Desk, Window, [String; 3]) {
    let mut song = Song::new(common::song_tests::all_nodes());
    let (track, steps) = song.new_track("Bass", 1, 1.0);
    song.edit(steps, agent()).unwrap();
    let mut draft = song.draft();
    let clip = NewClip {
        name: "Idea".into(),
        repeats: Ticks::from_quarters(4.0),
        from: Ticks(0),
        notes: vec![],
        curves: vec![],
        signature: None,
        to: ClipAt::Grid {
            track,
            row: RowAt::New("Loops".into()),
        },
    };
    let clip = draft.put_clip(clip).unwrap().clip;
    let steps = draft.steps().to_vec();
    drop(draft);
    song.edit(steps, agent()).unwrap();
    let row = song.records().value(clip, "row").unwrap().id().unwrap();
    let desk = Desk::with(song);
    let mut window = desk.window();
    window.greet(SECRET, None);
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    (desk, window, [track, clip, row].map(|id| id.to_string()))
}

#[test]
fn a_window_is_told_what_is_soloed_by_whom_and_what_cant_be_heard_for_it() {
    let (desk, mut window, [bass, ..]) = with_a_clip_in_the_grid();
    let solo = |desk: &Desk, act: stage::Act| {
        desk.does(move |dawai| {
            let ask = Ask::agent(agent()).at(When::Now);
            dawai.stage.cue("Solo", vec![act], ask).unwrap();
        })
    };
    // A second track, which then can't be heard.
    let add = json!({"do": "add_track", "as": "?kick"});
    let ask = window.asks(json!({"is": "edit", "steps": [add]}));
    let all = window.until(ask);
    let kick = last(&all, "change")["answer"]["ids"]["?kick"].clone();
    assert!(kick.is_string(), "{all:?}");
    let track: Id = bass.parse().unwrap();
    solo(&desk, stage::Act::Solo { track });
    let ask = window.asks(json!({"is": "play"}));
    let all = window.until(ask);
    let told = &last(&all, "solo")["solo"];
    let by = agent().who.id().to_string();
    assert_eq!(told["tracks"], json!([{"track": bass, "by": by}]));
    assert_eq!(told["unheard"], json!([kick]));
    // One that connects now is told with the whole song.
    let mut other = desk.window();
    let (_, whole) = other.greet(SECRET, None);
    assert_eq!(&whole["solo"], told);
    solo(&desk, stage::Act::Unsolo { track: None });
    let ask = window.asks(json!({"is": "play"}));
    let all = window.until(ask);
    assert_eq!(
        last(&all, "solo")["solo"],
        json!({"tracks": [], "unheard": []})
    );
}

#[test]
fn a_window_solos_at_once_and_hears_that_a_soloed_track_went_only_after_its_removal() {
    let (desk, mut window, [bass, ..]) = with_a_clip_in_the_grid();
    desk.does(|dawai| drop(dawai.stage.play_to(24_000)));
    // Without a moment it's now, though the song plays.
    let ask = window.asks(json!({"is": "solo", "track": bass}));
    let all = window.until(ask);
    let told = &last(&all, "solo")["solo"]["tracks"];
    assert_eq!(told, &json!([{"track": bass, "by": "p1"}]), "{all:?}");
    let ask = window.asks(json!({"is": "unsolo", "track": bass}));
    let all = window.until(ask);
    assert_eq!(last(&all, "solo")["solo"]["tracks"], json!([]));
    let ask = window.asks(json!({"is": "solo", "track": bass}));
    window.until(ask);
    let ask = window.asks(json!({"is": "unsolo", "all": true}));
    let all = window.until(ask);
    assert_eq!(last(&all, "solo")["solo"]["tracks"], json!([]));
    let ask = window.asks(json!({"is": "solo", "track": bass}));
    window.until(ask);
    let ask = window.asks(json!({"is": "edit", "steps": [{"remove": bass}]}));
    let mut all = window.until(ask);
    // It's after the change, which the answer is inside, so it's there by the next answer.
    let next = window.asks(json!({"is": "play"}));
    all.extend(window.until(next));
    let at = |is: &str| all.iter().position(|one| one["is"] == is);
    assert!(
        at("change").is_some() && at("change") < at("solo"),
        "{all:?}"
    );
}

/// The newest message of one kind.
fn last<'a>(all: &'a [Value], is: &str) -> &'a Value {
    let found = all.iter().rev().find(|one| one["is"] == is);
    found.unwrap_or_else(|| panic!("no {is} in {:?}", are(all)))
}

#[test]
fn a_window_launches_a_clip_stops_its_track_and_gives_it_back() {
    let (desk, mut window, [track, clip, row]) = with_a_clip_in_the_grid();
    // On the next bar line, so until then it waits, and says for which track.
    desk.does(|dawai| drop(dawai.stage.play_to(24_000)));
    let ask = window.asks(json!({"is": "launch", "clip": clip}));
    let all = window.until(ask);
    let waits = &last(&all, "waiting")["waiting"][0];
    assert_eq!(waits["title"], "Launch “Idea” on Bass");
    assert_eq!(waits["who"], "p1");
    assert_eq!(waits["asked"], "bar");
    assert_eq!(waits["does"], json!([{ "launch": clip }]));
    assert_eq!(last(&all, "answer")["ask"], ask);
    // A bar later it plays, since the running tick it landed on.
    desk.does(|dawai| drop(dawai.stage.play_to(200_000)));
    let ask = window.asks(json!({"is": "stop", "track": track, "when": "now"}));
    let all = window.until(ask);
    let launched = all.iter().find(|one| one["is"] == "plays").unwrap();
    let line = &launched["plays"][0];
    assert_eq!(
        (&line["track"], &line["clip"]),
        (&json!(track), &json!(clip))
    );
    assert_eq!((&line["by"], &line["at"]), (&json!("p1"), &line["since"]));
    assert!(line["since"].as_f64().unwrap() > 0.0, "{line}");
    let stopped = &last(&all, "plays")["plays"][0];
    assert_eq!(stopped["nothing"], true);
    assert_eq!(stopped.get("clip"), None);
    let ask = window.asks(json!({"is": "back", "all": true, "when": "now"}));
    let all = window.until(ask);
    assert_eq!(last(&all, "plays")["plays"], json!([]));
    // A row launches each of its clips.
    let ask = window.asks(json!({"is": "launch", "row": row, "when": "4 bars"}));
    let all = window.until(ask);
    let waits = &last(&all, "waiting")["waiting"][0];
    assert_eq!(waits["title"], "Launch scene “Loops”");
    assert_eq!(waits["does"], json!([{ "launch": clip }]));
}

#[test]
fn a_track_that_is_to_be_removed_can_still_be_stopped_and_soloed() {
    let (desk, mut window, [track, clip, _]) = with_a_clip_in_the_grid();
    let ask = window.asks(json!({"is": "launch", "clip": clip, "when": "now"}));
    window.until(ask);
    let id: Id = track.parse().unwrap();
    let waits = desk.does(move |dawai| {
        drop(dawai.stage.play_to(24_000));
        let ask = Ask::agent(agent()).at(When::AtBar(90));
        let removal = dawai.stage.edit(vec![Step::Remove(id)], ask);
        removal.unwrap().unwrap().waiting.is_some()
    });
    assert!(waits);
    let is_stopped = |desk: &Desk| {
        desk.does(|dawai| {
            let all = dawai.stage.tracks().into_iter();
            let mut plays = all.map(|one| one.plays);
            plays.any(|plays| matches!(plays, stage::OnTrack::Nothing { .. }))
        })
    };
    let is_soloed = |desk: &Desk| desk.does(|dawai| !dawai.stage.soloed().is_empty());
    for (ask, stopped, soloed) in [
        (json!({"is": "solo", "track": track}), false, true),
        (json!({"is": "unsolo", "track": track}), false, false),
        (
            json!({"is": "stop", "track": track, "when": "now"}),
            true,
            false,
        ),
        (
            json!({"is": "back", "track": track, "when": "now"}),
            false,
            false,
        ),
        (
            json!({"is": "stop", "all": true, "when": "now"}),
            true,
            false,
        ),
    ] {
        let number = window.asks(ask.clone());
        let all = window.until(number);
        assert!(!are(&all).contains(&"refused"), "{ask} {all:?}");
        assert_eq!(
            (is_stopped(&desk), is_soloed(&desk)),
            (stopped, soloed),
            "{ask}"
        );
    }
}

#[test]
fn a_launch_that_cant_be_read_says_why() {
    let (desk, mut window, [track, clip, _]) = with_a_clip_in_the_grid();
    for (ask, why) in [
        (json!({"is": "launch"}), "That scene isn't in the song"),
        (
            json!({"is": "launch", "clip": track}),
            "That clip isn't in the song",
        ),
        (
            json!({"is": "launch", "clip": clip, "when": "bar 9"}),
            "It doesn't say a moment that there is",
        ),
        (json!({"is": "stop"}), "That track isn't in the song"),
        (
            json!({"is": "stop", "track": clip}),
            "That track isn't in the song",
        ),
        (json!({"is": "back"}), "That track isn't in the song"),
    ] {
        let number = window.asks(ask.clone());
        let all = window.until(number);
        let refused = last(&all, "refused");
        assert_eq!(refused["wrong"], why, "{ask}");
    }
    let waiting = desk.does(|dawai| dawai.stage.waiting().len());
    assert_eq!(waiting, 0);
}

/// Who goes into whom, by name.
fn joins(records: &Records) -> Vec<String> {
    let name = |id: Id| records.name(id).unwrap_or("own").to_string();
    let cables = records.of(Kind::Cable).filter_map(|(_, cable)| {
        let from = cable.get("from")?.id()?;
        let to = cable.get("to")?.id()?;
        Some(format!("{}>{}", name(from), name(to)))
    });
    let mut all: Vec<String> = cables.collect();
    all.sort();
    all
}

#[test]
fn a_box_is_taken_out_copied_and_moved_and_one_undo_brings_it_back() {
    let mut song = Song::new(common::song_tests::all_nodes());
    let (track, steps) = song.new_track("Bass", 1, 1.0);
    song.edit(steps, agent()).unwrap();
    let mut draft = song.draft();
    let mut add = |place, is: &str, name: &str| {
        let add = AddNode {
            place,
            is: is.into(),
            name: name.into(),
            box_name: String::new(),
            set: vec![],
        };
        draft.add_node(add).unwrap().node
    };
    // On the track: Saw into A, B and C. In a box beside it: Kick into D, E and F.
    let saw = add(Place::In(track), "tape", "Saw");
    let on_track = ["A", "B", "C"].map(|name| add(Place::In(track), "wobbler", name));
    let around = add(Place::In(track), "crate", "Kit");
    let kick = add(Place::In(around), "tape", "Kick");
    let in_box = ["D", "E", "F"].map(|name| add(Place::In(around), "wobbler", name));
    let steps = draft.done().0;
    song.edit(steps, agent()).unwrap();
    let own = song.records().own_node(track, song::Part::Mute).unwrap();
    let desk = Desk::with(song);
    let mut window = desk.window();
    window.greet(SECRET, None);
    let before = records(&desk);

    let mut does = |step: Value, gone: &[&str], new: &[&str]| {
        let was = joins(&before);
        let ask = window.asks(json!({"is": "edit", "steps": [step]}));
        let answer = window.until(ask).pop().unwrap();
        assert_eq!(answer["is"], "change", "{step}: {answer}");
        let is = joins(&records(&desk));
        let less: Vec<_> = was.iter().filter(|one| !is.contains(one)).collect();
        let more: Vec<_> = is.iter().filter(|one| !was.contains(one)).collect();
        assert_eq!(less, gone, "{step}");
        assert_eq!(more, new, "{step}");
        let ask = window.asks(json!({"is": "undo", "number": records_number(&desk)}));
        window.until(ask);
        assert!(before == records(&desk), "{step}");
    };
    for (source, [first, middle, last]) in [(saw, on_track), (kick, in_box)] {
        let named = |id: Id| before.name(id).unwrap().to_string();
        let (s, a, b, c) = (named(source), named(first), named(middle), named(last));
        // What C goes into: the track's level on the track, and the box's way out in it.
        let end = joins(&before)
            .iter()
            .find_map(|one| one.strip_prefix(&format!("{c}>")).map(String::from))
            .unwrap();
        let [first, middle, last] = [first, middle, last].map(|id| id.to_string());
        does(
            json!({"do": "take_out", "id": middle}),
            &[&format!("{a}>{b}"), &format!("{b}>{c}")],
            &[&format!("{a}>{c}")],
        );
        does(
            json!({"do": "copy_node", "as": "?copy", "id": middle}),
            &[&format!("{b}>{c}")],
            &[&format!("{b} 2>{c}"), &format!("{b}>{b} 2")],
        );
        does(
            json!({"do": "copy_node", "id": source.to_string()}),
            &[],
            &[&format!("{s} 2>{a}")],
        );
        // Later, and earlier: the two change places.
        does(
            json!({"do": "move_node", "id": middle, "after": last}),
            &[
                &format!("{a}>{b}"),
                &format!("{b}>{c}"),
                &format!("{c}>{end}"),
            ],
            &[
                &format!("{a}>{c}"),
                &format!("{b}>{end}"),
                &format!("{c}>{b}"),
            ],
        );
        // On the track, all that plays or comes in goes into the first effect, and then into the one that's first.
        let into_a = format!(">{a}");
        let heads: Vec<String> = joins(&before)
            .iter()
            .filter_map(|one| one.strip_suffix(&into_a).map(String::from))
            .collect();
        assert!(heads.contains(&s), "{heads:?}");
        let mut gone = vec![format!("{a}>{b}"), format!("{b}>{c}")];
        let mut new = vec![format!("{a}>{c}"), format!("{b}>{a}")];
        gone.extend(heads.iter().map(|head| format!("{head}>{a}")));
        new.extend(heads.iter().map(|head| format!("{head}>{b}")));
        gone.sort();
        new.sort();
        let gone: Vec<&str> = gone.iter().map(String::as_str).collect();
        let new: Vec<&str> = new.iter().map(String::as_str).collect();
        does(
            json!({"do": "move_node", "id": first, "after": middle}),
            &gone,
            &new,
        );
    }

    // Only a node is taken out, and never one of the track's own.
    for (id, said) in [
        (own, "Every track keeps its level"),
        (track, "`id` is a node"),
    ] {
        let ask =
            window.asks(json!({"is": "edit", "steps": [{"do": "take_out", "id": id.to_string()}]}));
        let answer = window.until(ask).pop().unwrap();
        assert_eq!(answer["wrong"], said, "{answer}");
        assert!(before == records(&desk));
    }
}

#[test]
fn a_window_is_told_what_was_taken_from_the_song_and_can_give_it_back() {
    let (desk, mut window, [_, node, _]) = with_a_curve();
    let id: Id = node.parse().unwrap();
    // A hand takes the one with a curve, and an agent ramps the one without.
    let hand = json!({"is": "edit", "steps": [{"set": node, "field": "set.depth", "now": 30}]});
    let ask = window.asks(hand);
    window.until(ask);
    // The ramp is put there as it is: this node has no cable, so the stage can't hear where a cue's would start.
    desk.does(move |dawai| {
        let ramp = stage::Taker::Ramp {
            cue: 1,
            from: (Ticks(0), 800.0),
            to: (Ticks::from_quarters(8.0), 2_000.0),
        };
        assert!(dawai.stage.takes(id, "speed", ramp, &Who::new("a2")));
    });
    let taken = loop {
        let told = window.hear().unwrap();
        if told["is"] == "taken" && told["taken"].as_array().unwrap().len() == 2 {
            break told["taken"].clone();
        }
    };
    let of = |field: &str| {
        let mut all = taken.as_array().unwrap().iter();
        all.find(|one| one["field"] == field).unwrap().clone()
    };
    assert_eq!(
        of("set.depth"),
        json!({"set": node, "field": "set.depth", "by": "p1", "does": "hand", "on": false, "back": "curve", "file": "curve"})
    );
    let ramp = of("set.speed");
    assert_eq!((&ramp["does"], &ramp["by"]), (&json!("ramp"), &json!("a2")));
    assert_eq!(ramp["back"], "song");
    assert!(ramp["ends"].as_f64().unwrap() > 0.0, "{ramp}");

    // "Turn automation back on" is for what has automation.
    let ask = window.asks(json!({"is": "give_back", "all": true}));
    let all = window.until(ask);
    // What the hand had isn't moved any more either.
    assert_eq!(are(&all), ["moved", "taken", "turned_on", "answer"]);
    assert_eq!(all[1]["taken"], json!([ramp]));
    // Its line for What's happened, which a window that comes later gets too. The ramp goes on, so nothing ended.
    let line = &all[2]["turned_on"];
    let newest = desk.does(|dawai| dawai.stage.song().since(0).next_back().unwrap().number);
    let expected = json!([{"id": 1, "by": "p1", "after": newest, "ended": [], "left": []}]);
    assert_eq!(*line, expected);
    let (_, whole) = desk.window().greet(SECRET, None);
    assert_eq!(whole["turned_on"], expected);
    // And one setting's way back is for it, curve or not.
    let ask = window.asks(json!({"is": "give_back", "set": node, "field": "set.speed"}));
    let all = window.until(ask);
    assert_eq!(are(&all), ["taken", "answer"]);
    assert_eq!(all[0]["taken"], json!([]));

    let hand = json!({"is": "edit", "steps": [{"set": node, "field": "set.depth", "now": 40}]});
    let ask = window.asks(hand);
    window.until(ask);
    window.hears("moved");
    window.hears("taken");
    let ask = window.asks(json!({"is": "give_back", "set": node, "field": "set.depth"}));
    let all = window.until(ask);
    assert_eq!(are(&all), ["moved", "taken", "answer"]);
    assert_eq!(
        (&all[0]["moved"], &all[1]["taken"]),
        (&json!([]), &json!([]))
    );
}

/// A window at a song with these samples.
fn with_samples(names: &[&str]) -> (Desk, Window) {
    let desk = Desk::new();
    let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    desk.does(move |dawai| {
        let steps = names.into_iter().map(|name| {
            let id = dawai.stage.make_steps(|song| song.new_id(Kind::Sample));
            let fields = [
                ("name", name.into()),
                ("file", format!("{id}.wav").into()),
                ("rate", 48_000i64.into()),
                ("frames", 100i64.into()),
                ("channels", 1i64.into()),
            ];
            Step::make(id, fields)
        });
        let steps = steps.collect();
        let person = Ask::person(By::new(&Who::new("p1"), 0, 1));
        dawai.stage.edit(steps, person).unwrap();
    });
    let mut window = desk.window();
    window.greet(SECRET, None);
    (desk, window)
}

fn answer(window: &mut Window, what: Value) -> Value {
    let ask = window.asks(what);
    window.until(ask).pop().unwrap()
}

/// What's found, each by what it is and its id.
fn found(window: &mut Window, what: Value) -> Vec<(String, String)> {
    let answer = answer(window, what);
    let found = answer["found"]
        .as_array()
        .unwrap_or_else(|| panic!("{answer}"));
    let word = |one: &Value, name: &str| one[name].as_str().unwrap().to_string();
    found
        .iter()
        .map(|one| (word(one, "is"), word(one, "id")))
        .collect()
}

/// What `stage`'s search gives for these words, without what nobody can add.
fn searched(desk: &Desk, asked: &'static str) -> Vec<(String, String)> {
    desk.does(move |dawai| {
        let things = Things::of(dawai.stage.song().records());
        let found = things.search(asked);
        assert!(!found.is_exact, "{asked}");
        let shown = found.items.iter().filter(|item| !item.is_hidden);
        shown
            .map(|item| (item.is.kind().to_string(), item.id.clone()))
            .collect()
    })
}

#[test]
fn a_window_finds_what_the_search_of_agents_finds() {
    let (desk, mut window) = with_samples(&["Dark break", "Kick 1", "Kick 2"]);
    let mut kinds = std::collections::BTreeSet::new();
    for words in ["dark", "wobble", "slow echo", "octave"] {
        let theirs = searched(&desk, words);
        assert!(!theirs.is_empty() && theirs.len() <= 50, "{words}");
        let mine = found(&mut window, json!({"is": "find", "for": words}));
        assert_eq!(mine, theirs, "{words}");
        kinds.extend(mine.into_iter().map(|one| one.0));
    }
    assert_eq!(Vec::from_iter(kinds), ["node", "note tool", "sample"]);

    // What a node is found by, and nothing that's empty.
    let answer = answer(&mut window, json!({"is": "find", "for": "cutoff"}));
    let all = answer["found"].as_array().unwrap();
    let filter = all.iter().find(|one| one["id"] == "filter").unwrap();
    assert_eq!(
        (&filter["name"], &filter["by"]),
        (&json!("Filter"), &json!(["cutoff", "resonance"]))
    );
    let dark = &found_in_full(&mut window, "break")[0];
    assert_eq!((dark.get("about"), dark.get("by")), (None, None), "{dark}");
}

fn found_in_full(window: &mut Window, words: &str) -> Vec<Value> {
    let answer = answer(window, json!({"is": "find", "for": words}));
    answer["found"].as_array().unwrap().clone()
}

/// One that has a file, of this crate's made-up nodes.
const HANDS: &str = r#"{"dawai":"sound","version":1,"name":"Hands","sort":"drum","short":"Two","about":"A wobbly noise.","words":["snap"]}
{"id":"n1","kind":"node","in":"t1","is":"wobbler","name":"Hand","on":true}
{"id":"w1","kind":"cable","from":"n1","to":"t1"}"#;

#[test]
fn a_window_finds_a_sound_and_adds_it() {
    let nodes = common::song_tests::all_nodes();
    let desk = Desk::with(Song::new(nodes.clone()));
    let hands = Sound::read("hands", HANDS, &nodes).unwrap();
    desk.does(move |dawai| dawai.stage = dawai.stage.clone().with_sounds([hands].into()));
    let mut window = desk.window();
    window.greet(SECRET, None);
    let hands = || ("sound".to_string(), "hands".to_string());
    for words in ["Hands", "snap", "drum"] {
        let all = found(&mut window, json!({"is": "find", "for": words}));
        assert!(all.contains(&hands()), "{words}: {all:?}");
    }
    let only = json!({"is": "find", "for": "wobbly", "kind": "sound"});
    assert_eq!(found(&mut window, only), [hands()]);
    let step = json!({"do": "add_sound", "sound": "hands", "as": "?t"});
    let answer = answer(&mut window, json!({"is": "edit", "steps": [step]}));
    assert_eq!(answer["is"], "change", "{answer}");
    let names = desk.does(|dawai| {
        let records = dawai.stage.song().records();
        let track = records.of(Kind::Track).map(|(id, _)| id);
        let track = track.max().unwrap();
        let on_it = records.naming_of(track, Kind::Node);
        let hand = on_it
            .filter_map(|id| records.name(id))
            .any(|name| name == "Hand");
        (records.name(track).unwrap().to_string(), hand)
    });
    assert_eq!(names, ("Hands".into(), true));
}

#[test]
fn an_exact_name_comes_first_and_hides_nothing() {
    let (desk, mut window) = with_samples(&["Kick 1", "Kick 2"]);
    let all = found(&mut window, json!({"is": "find", "for": " Kick "}));
    assert_eq!(all[0], ("node".into(), "kick".into()), "{all:?}");
    let samples = |all: &[(String, String)]| all.iter().filter(|one| one.0 == "sample").count();
    assert_eq!(samples(&all), 2, "{all:?}");
    let only = found(
        &mut window,
        json!({"is": "find", "for": "kick", "kind": "sample"}),
    );
    assert_eq!((only.len(), samples(&only)), (2, 2), "{only:?}");
    let nodes = found(
        &mut window,
        json!({"is": "find", "for": "kick", "kind": "node"}),
    );
    assert!(nodes.iter().all(|one| one.0 == "node"), "{nodes:?}");

    // What nobody can add isn't there, also by its exact name.
    let (name, id) = desk.does(|dawai| {
        let things = Things::of(dawai.stage.song().records());
        let hidden = things.all.iter().find(|item| item.is_hidden).unwrap();
        (hidden.name.clone(), hidden.id.clone())
    });
    let all = found(&mut window, json!({"is": "find", "for": name}));
    assert!(!all.contains(&("node".into(), id)), "{name}: {all:?}");
}

#[test]
fn a_window_is_told_only_the_best_of_each_sort_and_how_many_others_there_are() {
    let names: Vec<String> = (1..=60).map(|n| format!("Effect {n}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (desk, mut window) = with_samples(&names);
    // The samples have the word in their names, so all of them are better than any effect.
    let theirs = searched(&desk, "effect");
    let samples: Vec<_> = theirs.iter().filter(|one| one.0 == "sample").collect();
    assert_eq!(samples.len(), 60);
    assert_eq!(theirs[..60].iter().collect::<Vec<_>>(), samples);
    let others = theirs.len() - 60;
    assert!((1..=50).contains(&others), "{theirs:?}");

    let answer = answer(&mut window, json!({"is": "find", "for": "effect"}));
    let mine = found(&mut window, json!({"is": "find", "for": "effect"}));
    // Ten samples too many. No effect is pushed out by them.
    assert_eq!(answer["more"], 10);
    let kept = theirs.iter().filter(|one| !samples[50..].contains(one));
    assert_eq!(mine, kept.cloned().collect::<Vec<_>>());
}

#[test]
fn a_search_that_is_too_long_or_for_an_unknown_kind_is_refused() {
    let (_desk, mut window) = with_samples(&[]);
    let long = "é".repeat(81);
    let refused = answer(&mut window, json!({"is": "find", "for": long}));
    assert_eq!(
        refused["wrong"],
        "A search can't be longer than 80 characters"
    );
    assert_eq!(refused["fix"], "Use a few words");
    let fits = answer(&mut window, json!({"is": "find", "for": "é".repeat(80)}));
    assert_eq!((&fits["found"], &fits["more"]), (&json!([]), &json!(0)));
    for kind in [json!("help"), json!("effect"), json!(1), json!(null)] {
        let refused = answer(
            &mut window,
            json!({"is": "find", "for": "kick", "kind": kind}),
        );
        assert_eq!(refused["is"], "refused", "{kind}");
    }
}

/// A key: each note belongs to the window that asked for it, and goes with its connection.
#[test]
fn a_window_tries_a_note_and_lets_go_of_it() {
    let desk = Desk::new();
    let [mut window, mut other] = [desk.window(), desk.window()];
    window.greet(SECRET, None);
    other.greet(SECRET, None);
    let asks = |window: &mut Window, what: Value| {
        let ask = window.asks(what);
        let mut answer = window.until(ask).pop().unwrap();
        answer.as_object_mut().unwrap().remove("ask");
        answer
    };
    let down = |note: u64| json!({"is": "try_note", "track": "t1", "pitch": 60, "velocity": 100, "note": note});
    let up = |note: u64| json!({"is": "let_go_note", "note": note});
    let held = |desk: &Desk| -> Vec<u64> {
        desk.does(|dawai| dawai.held.iter().map(|((_, note), _)| *note).collect())
    };
    let done = json!({"is": "answer"});
    assert_eq!(asks(&mut window, down(7)), done);
    assert_eq!(asks(&mut other, down(8)), done);
    let first = desk.does(|dawai| dawai.held[0].1);
    assert_eq!((first.pitch, first.velocity), (60, 100));
    // It has its own numbers.
    assert_eq!(asks(&mut other, up(7)), done);
    assert_eq!(held(&desk), [7, 8]);
    assert_eq!(asks(&mut window, up(7)), done);
    assert_eq!(held(&desk), [8]);

    desk.does(|dawai| dawai.silent = Ok(Some(link::Silent::NotSoloed)));
    let answer = asks(&mut window, down(9));
    assert_eq!(answer, json!({"is": "answer", "silent": "not soloed"}));
    desk.does(|dawai| dawai.silent = Err("there's nothing that could play it".into()));
    let answer = asks(&mut window, down(10));
    let wrong = "There's nothing that could play it";
    assert_eq!(answer, json!({"is": "refused", "wrong": wrong}));
    for (field, value) in [
        ("pitch", json!(128)),
        ("velocity", json!(0)),
        ("note", json!(-1)),
        ("track", json!("bass")),
    ] {
        let mut bad = down(11);
        bad[field] = value;
        assert_eq!(asks(&mut window, bad)["is"], "refused", "{field}");
    }
    assert_eq!(held(&desk), [8, 9]);

    // Whoever goes lets go of its own.
    other.close();
    while held(&desk) != [9] {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// The same for a sound that isn't in the song: one of the list or a recording, and its pitch may be left out.
#[test]
fn a_window_tries_a_sound_and_lets_go_of_it() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    let mut asks = |what: Value| {
        let ask = window.asks(what);
        let mut answer = window.until(ask).pop().unwrap();
        answer.as_object_mut().unwrap().remove("ask");
        answer
    };
    let held = || desk.does(|dawai| dawai.held_sounds.clone());
    let done = json!({"is": "answer"});
    let listed = json!({"is": "try_sound", "sound": "synth", "velocity": 90, "note": 1});
    let recording =
        json!({"is": "try_sound", "sample": "s4", "pitch": 0, "velocity": 1, "note": 2});
    assert_eq!(asks(listed.clone()), done);
    assert_eq!(asks(recording), done);
    let all = held();
    let which: Vec<_> = all.iter().map(|((_, note), what)| (*note, what)).collect();
    let (synth, sample) = (("synth".into(), None, 90), ("s4".into(), Some(0), 1));
    assert_eq!(which, [(1, &synth), (2, &sample)]);
    assert_eq!(asks(json!({"is": "let_go_note", "note": 1})), done);
    assert_eq!(held().len(), 1);

    for (field, value) in [
        ("pitch", json!(128)),
        ("pitch", json!("C3")),
        ("velocity", json!(0)),
        ("note", json!(null)),
        ("sample", json!("s4")), // both
        ("sound", json!(null)),  // neither
    ] {
        let mut bad = listed.clone();
        bad[field] = value;
        assert_eq!(asks(bad)["is"], "refused", "{field}");
    }
    desk.does(|dawai| dawai.silent = Ok(Some(link::Silent::NotLoaded)));
    let answer = asks(listed);
    assert_eq!(answer, json!({"is": "answer", "silent": "not loaded"}));
}

/// One from a folder is read first, and nothing waits for that: what's asked later is answered before it.
#[test]
fn a_window_tries_a_sound_from_a_folder_and_hears_later_what_came_of_it() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    let press = common::example("window-try_sound-in-folder");
    let first = window.asks(press.clone());
    let mut again = press.clone();
    (again["note"], again["in_folder"]) = (json!(9), json!(5));
    let second = window.asks(again);
    let other = window.asks(json!({"is": "let_go_note", "note": 100}));
    let before = window.until(other);
    let is_early = |one: &Value| one["ask"] == first || one["ask"] == second;
    assert!(!before.iter().any(is_early), "{before:?}");
    let all = desk.does(|dawai| dawai.in_folders.clone());
    let right = link::TryInFolder {
        sound: press["in_folder"].as_u64().unwrap(),
        pitch: None,
        velocity: 100,
    };
    assert_eq!((all.len(), all[0].1), (2, right));

    let (one, two) = (all[0].0, all[1].0);
    desk.does(move |dawai| {
        let not = link::NotHeard {
            wrong: "that sound isn't there now".into(),
            fix: Some(
                "Look whether its disk is connected, and then look again in its folder".into(),
            ),
        };
        dawai.read = vec![(two, Err(not)), (one, Ok(None))];
    });
    let mut no = common::example("dawai-refused-in-folder");
    no["ask"] = second.into();
    assert_eq!(window.hears("refused"), no);
    assert_eq!(
        window.hears("answer"),
        json!({"is": "answer", "ask": first})
    );

    // What can't be known, or can't be now, is refused at once.
    for (field, value) in [
        ("in_folder", json!("kick.wav")),
        ("sound", json!("synth")), // both
        ("saved", json!(3)),
        ("velocity", json!(0)),
        ("pitch", json!(200)),
        ("note", json!(null)),
    ] {
        let mut bad = press.clone();
        bad[field] = value;
        let ask = window.asks(bad);
        assert_eq!(window.until(ask).pop().unwrap()["is"], "refused", "{field}");
    }
    desk.does(|dawai| dawai.silent = Err("there's nothing that could play it".into()));
    let ask = window.asks(press);
    let no = window.until(ask).pop().unwrap();
    assert_eq!(no["wrong"], "There's nothing that could play it");
    assert_eq!(desk.does(|dawai| dawai.in_folders.len()), 2);

    // A saved rack goes the same way.
    desk.does(|dawai| dawai.silent = Ok(None));
    let rack = window.asks(common::example("window-try_sound-saved"));
    let other = window.asks(json!({"is": "let_go_note", "note": 100}));
    window.until(other);
    let (by, tried) = desk.does(|dawai| dawai.tried_racks[0]);
    assert_eq!((tried.sound, tried.pitch, tried.velocity), (3, None, 100));
    desk.does(move |dawai| dawai.read = vec![(by, Ok(None))]);
    assert_eq!(window.hears("answer"), json!({"is": "answer", "ask": rack}));
}

/// It's for the press that asked for it, and comes after that press's own answer, also when both are there at once.
#[test]
fn only_the_window_that_pressed_is_told_the_waveform_and_after_the_answer() {
    let desk = Desk::new();
    let (mut window, mut other) = (desk.window(), desk.window());
    window.greet(SECRET, None);
    other.greet(SECRET, None);
    let first = window.asks(common::example("window-try_sound"));
    window.until(first);
    let folder = window.asks(common::example("window-try_sound-in-folder"));
    let later = window.asks(json!({"is": "let_go_note", "note": 100}));
    window.until(later);
    let by = desk.does(|dawai| {
        let by = dawai.held_sounds[0].0;
        let parts = vec![1.0, 0.123_4];
        let its = |by| {
            (
                by,
                link::Waveform {
                    seconds: 1.234_56,
                    parts: parts.clone(),
                },
            )
        };
        dawai.read = vec![(dawai.in_folders[0].0, Ok(None))];
        // One is for a connection that isn't there any more.
        dawai.waveforms = vec![its((by.0 + 1_000, 1)), its(by)];
        by
    });
    assert_eq!(window.hears("answer")["ask"], folder);
    let told = json!({"is": "waveform", "note": by.1, "seconds": 1.235, "parts": [1.0, 0.12]});
    assert_eq!(window.hears("waveform"), told);
    let ask = other.asks(json!({"is": "let_go_note", "note": 1}));
    assert_eq!(other.until(ask).len(), 1);
}

/// What windows are told of Volume, up to the answer to this.
fn volume_until(window: &mut Window, ask: u64) -> Vec<Value> {
    let all = window.until(ask).into_iter();
    all.filter(|one| one["is"] == "volume")
        .map(|one| one["volume"].clone())
        .collect()
}

#[test]
fn volume_is_one_for_all_windows_and_only_a_request_moves_it() {
    let desk = Desk::new();
    let (mut one, mut two) = (desk.window(), desk.window());
    let start = json!({"db": -24.0});
    assert_eq!(one.greet(SECRET, None).1["volume"], start);
    let (hello, whole) = two.greet(SECRET, None);
    assert_eq!(whole["volume"], start);

    let ask = one.asks(json!({"is": "volume", "to": -6.5}));
    let now = json!({"db": -6.5, "moved": true});
    assert_eq!(volume_until(&mut one, ask), [now.clone()]);
    assert_eq!(two.hears("volume")["volume"], now);
    // It's no edit: there's nothing to undo and nothing that happened.
    assert_eq!(desk.does(|dawai| dawai.stage.song().since(0).count()), 0);

    // One that closes and comes back changes nothing, and is told how it is.
    two.close();
    let back = json!({"run": hello["run"], "window": hello["window"], "answered": 0});
    let mut two = desk.window();
    assert_eq!(two.greet(SECRET, Some(back)).1["volume"], now);
    let ask = one.asks(json!({"is": "volume", "to": "off"}));
    let off = json!({"db": "off", "moved": true});
    assert_eq!(volume_until(&mut one, ask), [off.clone()]);
    assert_eq!(two.hears("volume")["volume"], off);
}

#[test]
fn volume_over_the_songs_own_level_or_no_number_is_refused_and_changes_nothing() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    for to in [
        json!(0.01),
        json!(24),
        json!("full"),
        json!(null),
        json!([0]),
    ] {
        let ask = window.asks(json!({"is": "volume", "to": to}));
        let all = window.until(ask);
        assert_eq!(are(&all), ["refused"], "{all:?}");
    }
    let ask = window.asks(json!({"is": "volume"}));
    assert_eq!(are(&window.until(ask)), ["refused"]);
    let now = desk.does(|dawai| dawai.volume);
    assert_eq!((now.db, now.was_moved), (Some(-24.0), false));
    for (to, db) in [(json!(0), json!(0.0)), (json!(-61), json!("off"))] {
        let ask = window.asks(json!({"is": "volume", "to": to}));
        assert_eq!(volume_until(&mut window, ask)[0]["db"], db);
    }
}

/// Each becomes the cue an agent's would be, and one that can't be done says why.
#[test]
fn a_window_ramps_a_setting_and_stops_it() {
    let (desk, mut window) = plays();
    let node = desk.does(|dawai| {
        let mut made = None;
        let steps = dawai.stage.make_steps(|song| {
            let mut draft = song.draft();
            let track = AddTrack {
                name: "Bass".into(),
                ..AddTrack::default()
            };
            let add = AddNode {
                place: Place::In(draft.add_track(track).unwrap()),
                is: "wobbler".into(),
                name: "It".into(),
                box_name: String::new(),
                set: vec![],
            };
            made = Some(draft.add_node(add).unwrap().node);
            draft.done().0
        });
        let person = Ask::person(By::new(&Who::new("p1"), 0, 1));
        dawai.stage.edit(steps, person).unwrap();
        made.unwrap().to_string()
    });
    let ramp = |to: f64, bars: Value| json!({"is": "ramp", "set": node, "field": "set.depth", "to": to, "bars": bars});
    for (asks, says) in [
        (ramp(200.0, json!(4)), "range"),
        (ramp(90.0, json!(0)), "whole bars"),
        (ramp(90.0, json!(1.5)), "whole bars"),
        (ramp(90.0, json!(4_000_000_000u32)), "longer than a song"),
    ] {
        let refused = answer(&mut window, asks);
        assert_eq!(refused["is"], "refused", "{refused}");
        assert!(refused.to_string().contains(says), "{refused}");
    }

    // At the very start the next bar line is now, so nothing would wait.
    let ask = window.asks(json!({"is": "jump", "at": 1}));
    window.until(ask);
    let ask = window.asks(ramp(90.0, json!(4)));
    let all = window.until(ask);
    let waiting = all.iter().rfind(|m| m["is"] == "waiting").unwrap();
    let line = &waiting["waiting"][0];
    let title = line["title"].as_str().unwrap();
    assert!(title.starts_with("Fade Bass depth to "), "{title}");
    assert!(title.ends_with(" over 4 bars"), "{title}");
    let at = |value: &Value| value.as_f64().unwrap();
    assert_eq!(at(&line["ramp_ends"]), at(&line["lands"]["running"]) + 16.0);

    // With nothing under way it's no refusal.
    let stop = json!({"is": "stop_ramp", "set": node, "field": "set.depth"});
    let done = answer(&mut window, stop);
    assert_eq!(done["is"], "answer", "{done}");
    let done = answer(&mut window, json!({"is": "stop_ramp", "tempo": true}));
    assert_eq!(done["is"], "answer", "{done}");
}

/// Many recordings arrive one by one while a song opens. Each makes another list, so windows get one now and then, and the last.
#[test]
fn a_window_hears_how_loading_goes_now_and_then_and_always_how_it_ended() {
    const MANY: u64 = 300;
    let desk = Desk::new();
    let sample = |n: u64| Id::new(Kind::Sample, n);
    desk.does(move |program| {
        let all = (1..=MANY).map(|n| (sample(n), link::NotHere::Loading));
        program.not_loaded = all.collect();
    });
    let mut window = desk.window();
    let (_, whole) = window.greet(SECRET, None);
    assert_eq!(whole["not_loaded"].as_array().unwrap().len(), MANY as usize);
    let since = Instant::now();
    for _ in 1..MANY {
        desk.does(|program| program.not_loaded.remove(0));
    }
    desk.does(|program| program.not_loaded[0].1 = link::NotHere::Missing);
    let left = json!([{"sample": sample(MANY).to_string(), "how": "missing"}]);
    let mut told = 0;
    // Nobody does anything after the last, and still it's told.
    loop {
        told += 1;
        if window.hears("not_loaded")["not_loaded"] == left {
            break;
        }
    }
    let most = since.elapsed().as_millis() as usize / 100 + 2;
    assert!(told <= most, "{told} lists, and {most} at most");
    // One that can't be heard any more is told at once: that isn't loading on.
    desk.does(move |program| program.not_loaded.push((sample(1), link::NotHere::Missing)));
    assert_eq!(
        window.hears("not_loaded")["not_loaded"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

/// Whoever made one finds it in the list when the answer comes. Until they're known, nobody hears of any.
#[test]
fn a_new_version_is_in_the_list_before_the_answer() {
    let row = |version, name: Option<&str>| link::VersionRow {
        version,
        name: name.map(String::from),
        date: 1_798_453_200_000,
        by: "You".into(),
        cant: None,
    };
    let desk = Desk::new();
    let [mut one, mut two] = [desk.window(), desk.window()];
    (one.hears_versions, two.hears_versions) = (true, true);
    one.greet(SECRET, None);
    two.greet(SECRET, None);
    desk.does(|dawai| dawai.versions = Some((1, link::VersionsNow::default())));
    let none = json!({"is": "versions", "versions": []});
    assert_eq!(
        [one.hears("versions"), two.hears("versions")],
        [none.clone(), none]
    );

    let make = one.asks(common::example("window-new_version"));
    // One at a time for each window.
    let busy = one.asks(common::example("window-name_version"));
    let busy = one.until(busy).pop().unwrap()["wrong"].to_string();
    assert!(busy.contains("busy with the last version"), "{busy}");
    let asked = desk.songs().remove(0);
    let wants = OfSongs::Versions(link::OfVersions::New(Some("Warmer bass".into())));
    assert_eq!(asked.wants, wants);
    let went = SongsWent::Version {
        version: 1,
        same: false,
    };
    let all = vec![row(1, Some("Warmer bass"))];
    desk.answers_with(asked, went, move |dawai| {
        let on = Some((1, false));
        dawai.versions = Some((2, link::VersionsNow { all, on }));
    });
    let said = one.until(make);
    assert_eq!(are(&said), ["versions", "answer"]);
    assert_eq!(said[0]["on"], json!({"version": 1, "changed": false}));
    assert_eq!(said[1]["version"], 1);
    assert_eq!(said[1].get("same"), None);
    assert_eq!(two.hears("versions"), said[0]);

    // A new window gets them right after the song.
    let mut three = desk.window();
    three.hears_versions = true;
    three.greet(SECRET, None);
    assert_eq!(three.hears("versions"), said[0]);
}

/// Whoever saved it finds it in the list when the answer comes. Until they've been read, nobody is told that there are none.
#[test]
fn a_saved_rack_is_in_the_list_before_the_answer() {
    let desk = Desk::new();
    let [mut one, mut two] = [desk.window(), desk.window()];
    let reading = json!({"how": "reading"});
    assert_eq!(one.greet(SECRET, None).1["racks"], reading);
    assert_eq!(two.greet(SECRET, None).1["racks"], reading);
    let none = json!({"is": "racks", "racks": {"how": "read", "racks": []}});
    desk.does(|dawai| dawai.racks = (2, RacksNow::Read(vec![])));
    assert_eq!(one.hears("racks"), none);

    let save = one.asks(common::example("window-save_rack"));
    // One at a time for each window, whatever it is.
    let busy = one.asks(common::example("window-remove_rack"));
    let busy = one.until(busy).pop().unwrap()["wrong"].to_string();
    assert!(busy.contains("busy with the last rack"), "{busy}");
    let asked = desk.songs().remove(0);
    let rack = Id::new(Kind::Rack, 1);
    assert_eq!(asked.wants, OfSongs::Racks(OfRacks::Save(rack)));
    let row = link::SavedRow {
        number: 3,
        name: "Growl".into(),
        by: None,
        has: Err(link::CantUse::Newer),
    };
    let went = RackSaved {
        number: 3,
        name: "Growl".into(),
        beside: None,
        without: vec![],
    };
    // As when it's saved on another thread: nobody has said yet that the list is another one.
    desk.answers_with(asked, SongsWent::Saved(went), move |dawai| {
        dawai.racks = (3, RacksNow::Read(vec![Arc::new(row)]));
    });
    assert_eq!(are(&one.until(save)), ["racks", "answer"]);
    two.hears("racks");
    assert_eq!(two.hears("racks")["racks"]["racks"][0]["saved"], 3);

    let asks = |window: &mut Window, name: &str| {
        let ask = window.asks(common::example(name));
        // Once this is answered, that has been read too.
        let pause = window.asks(json!({"is": "pause"}));
        window.until(pause);
        ask
    };
    let remove = asks(&mut one, "window-remove_rack");
    let no = SongsWent::NotDone {
        wrong: "It can't".into(),
        fix: "Don't".into(),
    };
    desk.answers(desk.songs().remove(0), no);
    let no = one.until(remove).remove(0);
    let words = (&no["is"], &no["wrong"], &no["fix"]);
    assert_eq!(
        words,
        (&json!("refused"), &json!("It can't"), &json!("Don't"))
    );
    let rename = asks(&mut one, "window-rename_rack");
    let no = SongsWent::NotRenamed {
        wrong: "“Growl” is taken already".into(),
        fix: "Choose another name".into(),
        beside: Some(3),
    };
    desk.answers(desk.songs().remove(0), no);
    let mut taken = common::example("dawai-refused-rename");
    taken["ask"] = rename.into();
    assert_eq!(one.until(rename).remove(0), taken);
    let back = asks(&mut one, "window-bring_back_rack");
    desk.answers(desk.songs().remove(0), SongsWent::Done);
    assert_eq!(one.until(back).remove(0)["is"], "answer");
}

/// Only what the windows show now is asked for, and after a pause nothing is left standing.
#[test]
fn the_numbers_of_watched_devices_come_with_the_levels_and_end_at_rest() {
    let desk = Desk::new();
    let mut window = desk.window();
    let (hello, _) = window.greet(SECRET, None);
    let takes = hello["takes"].as_array().unwrap();
    assert!(takes.contains(&json!("readings")));
    let mut places = desk.window();
    let name = &hello["window"];
    places.say(&json!({"is": "hello", "version": 1, "secret": SECRET, "window": name}));
    // It gets no answer, so something that does comes after it.
    let watches = |window: &mut Window, what: Value| {
        window.say(&what);
        let ask = window.asks(json!({"is": "save"}));
        window.until(ask);
        desk.does(|dawai| dawai.watched.iter().map(Id::to_string).collect::<Vec<_>>())
    };
    let mut other = desk.window();
    other.greet(SECRET, None);
    let these = json!({"is": "watches", "nodes": ["n3", "nonsense", 4, "t10", "n40"]});
    assert_eq!(watches(&mut other, these), ["n3", "n40"]);
    let all = common::example("window-watches");
    assert_eq!(watches(&mut window, all.clone()), ["n3", "n12", "n40"]);
    let many: Vec<_> = (100..200).map(|n| format!("n{n}")).collect();
    let many = json!({"is": "watches", "nodes": many});
    assert_eq!(watches(&mut window, many).len(), 2 + 64);
    let none = json!({"is": "watches", "nodes": []});
    assert_eq!(watches(&mut window, none), ["n3", "n40"]);
    watches(&mut window, all);

    let (track, node) = (Id::new(Kind::Track, 10), Id::new(Kind::Node, 12));
    let sounds = |loud: f32, readings: &[[f32; 2]]| {
        let shown = |span: &[f32; 2]| (node, "turned_down", *span);
        let readings = readings.iter().map(shown).collect();
        desk.does(move |dawai| dawai.readings = readings);
        desk.sounds(&[(track, [loud; 2])])
    };
    // It takes a moment until the second connection is known.
    while !sounds(0.5, &[[-0.01, 2.06]]) {}
    let mut hears = || places.hears("place")["readings"].clone();
    let turned_down = |span: [f64; 2]| json!({"n12": {"turned_down": span}});
    // More than one can have been told by then.
    sounds(0.5, &[[-0.01, 7.06]]);
    let newest = (0..10).any(|_| hears() == turned_down([0.0, 7.1]));
    assert!(newest);

    // It plays, and nobody hears the track any more. What the device does still counts.
    desk.does(|dawai| dawai.stage.play());
    let plays_to = |sample| desk.does(move |dawai| dawai.stage.play_to(sample).len());
    plays_to(4_800);
    sounds(0.5, &[[3.0, 4.0]]);
    assert_eq!(hears(), turned_down([3.0, 4.0]));
    // The song is further on, but nothing new was played yet. That isn't rest, unless it goes on for half a second.
    let is_told = (2..20).any(|n| {
        let began = Instant::now();
        plays_to(n * 4_800);
        sounds(0.5, &[[3.0, 4.0]]);
        assert_eq!(hears(), turned_down([3.0, 4.0]));
        plays_to(n * 4_800 + 2_400);
        sounds(0.0, &[]);
        let told = hears();
        // On a slow computer it can have been that long.
        let is_slow = began.elapsed().as_millis() >= 500;
        assert!(told == Value::Null || is_slow, "{told}");
        !is_slow
    });
    assert!(is_told);
    // The last thing told was that nothing new had been played, and then the song stops. That does end at rest.
    desk.does(|dawai| dawai.stage.pause());
    sounds(0.0, &[]);
    assert_eq!(hears(), json!({}));
    desk.does(|dawai| dawai.stage.play());
    sounds(0.5, &[[3.0, 4.0]]);
    assert_eq!(hears(), turned_down([3.0, 4.0]));

    // It's silent already as the song is paused, and the device was still letting go.
    desk.does(|dawai| {
        dawai.stage.pause();
        dawai.levels.clear();
    });
    assert!(sounds(0.0, &[[5.0, 6.0]]));
    assert_eq!(hears(), json!({}));
    // At rest it isn't told again: what comes next is the next thing that sounds.
    sounds(0.0, &[[0.0, 0.0]]);
    sounds(0.25, &[[1.0, 1.0]]);
    assert_eq!(hears(), turned_down([1.0, 1.0]));
    sounds(0.0, &[]);
    assert_eq!(hears(), json!({}));
    // One message can take the place of another before it's read, so any that comes now says it too.
    desk.does(|dawai| dawai.clipped += 1);
    sounds(0.0, &[]);
    assert_eq!(hears(), json!({}));
    // Something comes into sight while nothing plays. It's told once that it's at rest, whatever it showed before.
    watches(&mut window, json!({"is": "watches", "nodes": ["n12"]}));
    assert!(sounds(0.0, &[[5.0, 6.0]]));
    assert_eq!(hears(), json!({}));
    sounds(0.0, &[[5.0, 6.0]]);
    sounds(0.25, &[[2.0, 2.0]]);
    assert_eq!(hears(), turned_down([2.0, 2.0]));

    // A window that goes away counts no more.
    drop(other);
    drop(window);
    let began = Instant::now();
    while desk.does(|dawai| !dawai.watched.is_empty()) {
        assert!(began.elapsed().as_secs() < 10, "it's still asked for");
    }
}

/// While the song stands still a message comes for these only when one is elsewhere, and it has all of them.
#[test]
fn where_cables_have_settings_is_told_once_each_time_it_changes_while_the_song_stands_still() {
    let desk = Desk::new();
    let mut window = desk.window();
    let (hello, _) = window.greet(SECRET, None);
    assert!((hello["takes"].as_array().unwrap()).contains(&json!("swings")));
    let mut places = desk.window();
    let name = &hello["window"];
    places.say(&json!({"is": "hello", "version": 1, "secret": SECRET, "window": name}));
    let (one, other) = (Id::new(Kind::Node, 5), Id::new(Kind::Node, 6));
    let looks = |hz: f32| {
        let swings = vec![
            (one, "cutoff", [640.24, hz]),
            (other, "pan", [-0.00001, 0.06254]),
        ];
        desk.does(move |dawai| dawai.swings = swings);
        desk.sounds(&[])
    };
    let told = |hz: f64| json!({"n5": {"cutoff": [640.2, hz]}, "n6": {"pan": [0.0, 0.0625]}});
    // It takes a moment until the second connection is known.
    while !desk.sounds(&[(Id::new(Kind::Track, 10), [0.5; 2])]) {}
    looks(2_209.6);
    while places.hears("place")["swings"] != told(2_210.0) {}
    // Nothing that shows in four digits has changed, so what's heard next is what comes after that.
    looks(2_209.7);
    looks(2_209.6);
    looks(2_300.0);
    let said = places.hears("place");
    assert_eq!(said["swings"], told(2_300.0));
    assert_eq!(said["moving"], json!({}), "a hand never begins there");
    // The last cable goes, and that's told too.
    desk.does(|dawai| dawai.swings.clear());
    desk.sounds(&[]);
    assert_eq!(places.hears("place")["swings"], json!({}));
}

/// A dawai with a sound on a track, and the edit that puts it there anew in the place of that one.
fn uses_hands() -> (Desk, Id, Value) {
    let nodes = common::song_tests::all_nodes();
    let desk = Desk::with(Song::new(nodes.clone()));
    let hands = Arc::new([Sound::read("hands", HANDS, &nodes).unwrap()]);
    let track = desk.does(move |dawai| {
        dawai.stage = dawai.stage.clone().with_sounds(hands.clone());
        let mut made = None;
        link::Dawai::draft(dawai, &mut |song| {
            let mut draft = song.draft();
            let of = link::Of::Sound("hands");
            let track = link::add_sound(&mut draft, &hands[..], of, None).ok();
            let track = track.unwrap();
            // Nothing is measured without a level and a note.
            let tape = AddNode {
                place: Place::In(track),
                is: "tape".into(),
                name: "Tape".into(),
                box_name: String::new(),
                set: vec![],
            };
            draft.add_node(tape).unwrap();
            let note = NewNote {
                at: Ticks(0),
                pitch: 60,
                len: Ticks(480),
                vel: 100,
            };
            let clip = NewClip {
                name: "Line".into(),
                repeats: Ticks(3840),
                from: Ticks(0),
                notes: vec![note],
                curves: vec![],
                signature: None,
                to: ClipAt::Song {
                    track,
                    at: Ticks(0),
                    long: None,
                },
            };
            draft.put_clip(clip).unwrap();
            made = Some((track, draft.done().0));
        });
        let (track, steps) = made.unwrap();
        let by = By::new(&Who::new("p1"), 0, 1);
        dawai.stage.edit(steps, Ask::person(by)).unwrap();
        track
    });
    let step =
        json!({"do": "add_sound", "sound": "hands", "to": track.to_string(), "instead": true});
    (desk, track, json!({"is": "edit", "steps": [step]}))
}

fn measures(desk: &Desk) -> Tells {
    let until = Instant::now() + Duration::from_secs(600);
    let (tells, measuring) = Measuring::new(until);
    desk.does(|dawai| dawai.measures.push(measuring));
    tells
}

/// Its answer comes once the old sound is measured, and nothing else waits for that.
#[test]
fn a_sound_in_the_place_of_another_waits_until_that_is_measured() {
    let (desk, track, edit) = uses_hands();
    let mut window = desk.window();
    window.greet(SECRET, None);
    let sources = move |desk: &Desk| {
        desk.does(move |dawai| {
            let song = dawai.stage.song().records();
            let all = song.of(Kind::Node).map(|(id, _)| id);
            let all = all.filter(|id| song.track_of(*id) == Some(track));
            all.collect::<Vec<Id>>()
        })
    };
    let old = sources(&desk);
    let tells = measures(&desk);
    let newest =
        |desk: &Desk| desk.does(|dawai| dawai.stage.song().since(0).next_back().unwrap().number);
    let first = newest(&desk);
    let ask = window.asks(edit);
    let play = window.asks(json!({"is": "jump", "at": 4}));
    let before = window.until(play);
    assert!(before.iter().all(|one| one["ask"] != ask), "{before:?}");
    assert_eq!(newest(&desk), first);
    tells.tell(Fits::AboveNew(5.0));
    desk.does(|_| ()); // it looks after each thing it does
    let all = window.until(ask);
    assert_ne!(all.last().unwrap()["is"], "refused", "{all:?}");
    assert!(newest(&desk) > first);
    assert_ne!(sources(&desk), old);
}

/// An undo that's pressed meanwhile comes after it, and doesn't wait either.
#[test]
fn an_undo_while_its_measured_comes_after_it() {
    let (desk, _, edit) = uses_hands();
    let mut window = desk.window();
    window.greet(SECRET, None);
    let tells = measures(&desk);
    let before = desk.does(|dawai| dawai.stage.song().records().clone());
    let first = desk.does(|dawai| dawai.stage.song().since(0).next_back().unwrap().number);
    let ask = window.asks(edit);
    let undo = window.asks(json!({"is": "undo", "number": first + 1}));
    window.until(ask);
    let undone = window.until(undo);
    assert_ne!(undone.last().unwrap()["is"], "refused", "{undone:?}");
    assert!(desk.does(move |dawai| *dawai.stage.song().records() == before));
    assert!(!tells.goes_on(), "nobody wants it any more");
}
