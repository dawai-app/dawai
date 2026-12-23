//! Throwaway, by reviewer-94: odd requests, and whether the song's thread lives.
use common::{Desk, SECRET, Window};
use serde_json::{Value, json};
use song::random::Dice;

mod common;

fn edit(steps: Value) -> Value {
    json!({"is": "edit", "steps": steps})
}

/// The answer, or nothing if the song's thread has gone.
fn answer(window: &mut Window, ask: Value) -> Option<Value> {
    let ask = window.asks(ask);
    loop {
        let next = window.hear()?;
        if next["ask"] == ask || next["answer"]["ask"] == ask {
            return Some(next);
        }
    }
}

fn lives(desk: &Desk) -> bool {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| desk.does(|_| ()))).is_ok()
}

fn setup(window: &mut Window) -> Value {
    let steps = json!([
        {"make": {"id": "?t", "kind": "track", "name": "Bass", "colour": 1, "order": 1}},
        {"make": {"id": "?c", "kind": "clip", "in": "?t", "name": "A", "loop": 4, "from": 0, "at": 0, "for": 4}},
        {"make": {"id": "?x", "kind": "note", "in": "?c", "at": 1, "pitch": 40, "len": 1, "vel": 100}}]);
    let made = answer(window, edit(steps)).expect("alive");
    assert!(made["answer"]["ids"].is_object(), "{made}");
    made["answer"]["ids"].clone()
}

#[test]
fn a_two_mistakes() {
    for (top, bottom) in [(4, 0), (0, 4), (4, 10_000)] {
        for on_signature in [false, true] {
            let desk = Desk::new();
            let mut window = desk.window();
            let whole = window.greet(SECRET, None).1;
            let ids = setup(&mut window);
            let all = whole["song"].as_array().unwrap();
            let signature = all.iter().find(|r| r["kind"] == "signature").unwrap()["id"].clone();
            let on = if on_signature { signature } else { ids["?c"].clone() };
            window.asks(edit(json!([
                {"set": on, "field": "top", "now": top},
                {"set": on, "field": "bottom", "now": bottom},
                {"set": ids["?x"], "field": "bogus", "now": 1}])));
            println!("TWO top {top} bottom {bottom} signature {on_signature}: lives {}", lives(&desk));
        }
    }
}

#[test]
fn b_second_song() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    let said = answer(&mut window, edit(json!([{"make": {"id": "?s", "kind": "song", "name": "x"}}])));
    println!("SONG {said:?}");
}

#[test]
fn c_boxes_in_each_other() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    let node = |id: &str, within: &str| json!({"make": {"id": id, "kind": "node", "in": within, "is": "crate", "name": id, "on": true}});
    for bad in ["?a", "?c"] {
        let steps = json!([node("?a", "?b"), node("?b", "?a"), node("?c", "?a"), {"set": bad, "field": "bogus", "now": 1}]);
        println!("BOXES {:?}", answer(&mut window, edit(steps)));
    }
    let long = "x".repeat(3_000_000);
    let steps = json!([{"make": {"id": "?t", "kind": "track", "name": long, "colour": 1, "order": 1}}]);
    println!("LONG NAME {:?} bytes come back", answer(&mut window, edit(steps)).map(|a| a.to_string().len()));
}

/// Mostly something that fits this field.
fn right(kind: &str, field: &str, by_kind: &dyn Fn(&str) -> Option<Value>, dice: &mut Dice) -> Option<Value> {
    let n = dice.whole(0, 40);
    Some(match field {
        "at" | "from" => json!(n),
        "for" | "loop" | "len" => json!(n + 1),
        "name" | "by" | "source" => json!("Rain"),
        "code" => json!("play()"),
        "colour" => json!(1 + n % 12),
        "order" | "x" | "y" => json!(n),
        "top" => json!(4),
        "bottom" => json!(4),
        "bpm" => json!(60 + n),
        "then" => json!("hold"),
        "pitch" | "vel" => json!(40 + n),
        "file" => json!("a.wav"),
        "rate" | "frames" => json!(48_000),
        "channels" => json!(2),
        "seed" => json!(n),
        "value" => json!(50),
        "is" => json!(if n % 2 == 0 { "wobbler" } else { "crate" }),
        "setting" => json!("speed"),
        "node" => by_kind("node")?,
        "to" | "on" if kind != "node" => by_kind("node")?,
        "on" => json!(true),
        "row" => by_kind("row")?,
        "in" => by_kind(match kind { "clip" => "track", "note" => "clip", "point" => "curve", "node" if n % 3 == 0 => "node", "node" => "track", "curve" => "clip", _ => "node" })?,
        "into" => json!("sound"),
        _ => return None,
    })
}

/// Random edits of right and wrong parts. Prints each request that ends the song's thread.
#[test]
fn d_random() {
    let rounds: u64 = std::env::var("ROUNDS").map_or(40, |n| n.parse().unwrap());
    let odd = [
        json!(0), json!(-1), json!(1), json!(4), json!(900), json!(2.5), json!(1e300), json!(-1e300),
        json!(i64::MAX), json!(i64::MIN), json!(""), json!("x"), json!(true), json!("song"), json!("main"),
        json!({"ticks": i64::MIN}), json!({"ticks": i64::MAX}), json!({"number": "inf"}), json!({"number": "NaN"}),
        json!({"id": "?c"}), json!("hold"), json!("line"), json!("speed"), json!("wobbler"), json!("crate"), json!("rows"),
    ];
    let (mut dead, mut done, mut refused) = (0, 0, 0);
    let from: u64 = std::env::var("FROM").map_or(0, |n| n.parse().unwrap());
    for seed in from + 1..=from + rounds {
        let mut dice = Dice::new(seed);
        let desk = Desk::new();
        let mut window = desk.window();
        let whole = window.greet(SECRET, None).1;
        let ids = setup(&mut window);
        let mut there: Vec<Value> = whole["song"].as_array().unwrap().iter().map(|r| r["id"].clone()).collect();
        there.extend(ids.as_object().unwrap().values().cloned());
        for _ in 0..60 {
            let mut steps = vec![];
            let mut names: Vec<Value> = vec![];
            for n in 0..dice.whole(1, 5) {
                let mut thing = |dice: &mut Dice| {
                    let all: Vec<&Value> = there.iter().chain(&names).collect();
                    all[dice.whole(0, all.len() as i64 - 1) as usize].clone()
                };
                let value = |dice: &mut Dice| match dice.one_in(3) {
                    true => thing(dice),
                    false => odd[dice.whole(0, odd.len() as i64 - 1) as usize].clone(),
                };
                let by_kind = |kind: &str| -> Option<Value> {
                    let k = song::KINDS.iter().find(|k| k.name == kind)?;
                    let fits = |id: &&Value| {
                        let id = id.as_str().unwrap();
                        id.trim_end_matches(|c: char| c.is_ascii_digit()) == k.letter || id.starts_with(&format!("?{kind}"))
                    };
                    let all: Vec<&Value> = there.iter().chain(&names).filter(fits).collect();
                    all.last().map(|v| (*v).clone())
                };
                let info = &song::KINDS[dice.whole(1, song::KINDS.len() as i64 - 1) as usize];
                let step = match dice.whole(1, 6) {
                    1 | 2 => {
                        let name = format!("?{}{n}", info.name);
                        let mut make = json!({"id": name, "kind": info.name});
                        for field in info.fields {
                            let skip = ["top", "bottom", "own", "tap", "amount", "loop_from", "loop_to", "root", "beats", "row", "set"];
                            if skip.contains(&field.name) && !(["top", "bottom"].contains(&field.name) && info.name == "signature") {
                                continue;
                            }
                            match right(info.name, field.name, &by_kind, &mut dice).filter(|_| !dice.one_in(60)) {
                                Some(v) => make[field.name] = v,
                                None => make[field.name] = value(&mut dice),
                            }
                        }
                        names.push(name.into());
                        json!({ "make": make })
                    }
                    3 => json!({"remove": thing(&mut dice)}),
                    _ => {
                        let id = thing(&mut dice);
                        let letter = id.as_str().unwrap().trim_end_matches(|c: char| c.is_ascii_digit()).to_string();
                        let of = song::KINDS.iter().find(|k| k.letter == letter).unwrap_or(info);
                        let field = match dice.one_in(6) {
                            true => "set.speed",
                            false => of.fields[dice.whole(0, of.fields.len() as i64 - 1) as usize].name,
                        };
                        let now = right(of.name, field, &by_kind, &mut dice).filter(|_| !dice.one_in(4));
                        json!({"set": id, "field": field, "now": now.unwrap_or_else(|| value(&mut dice))})
                    }
                };
                steps.push(step);
            }
            let number = dice.whole(0, 70);
            let ask = window.asks(match dice.whole(1, 10) {
                1 | 2 => json!({"is": "undo", "number": number}),
                3 => json!({"is": "cancel", "number": number}),
                _ => edit(json!(steps)),
            });
            if !lives(&desk) {
                dead += 1;
                println!("DEAD seed {seed}: {}", json!(steps));
                break;
            }
            loop {
                let next = window.hear().expect("answered");
                if next["ask"] == ask {
                    refused += usize::from(next["is"] == "refused");
                    break;
                }
                if next["answer"]["ask"] == ask {
                    done += 1;
                    if let Some(new) = next["answer"]["ids"].as_object() {
                        there.extend(new.values().cloned());
                    }
                    break;
                }
            }
        }
    }
    println!("RANDOM {done} done, {refused} refused, {dead} ended the song");
}
