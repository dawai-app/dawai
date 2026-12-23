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
fn c_far_jump() {
    for at in [1e7, 1e12, 1e18, 1e300] {
        let desk = Desk::new();
        let mut window = desk.window();
        window.greet(SECRET, None);
        window.asks(json!({"is": "play"}));
        window.asks(json!({"is": "jump", "at": at}));
        let went = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            desk.does(|d| drop(d.stage.play_to(48_000)));
        }));
        println!("JUMP {at}: went on {}, lives {}", went.is_ok(), lives(&desk));
    }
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
    for seed in 1..=rounds {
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
                let mut value = |dice: &mut Dice| match dice.one_in(3) {
                    true => thing(dice),
                    false => odd[dice.whole(0, odd.len() as i64 - 1) as usize].clone(),
                };
                let info = &song::KINDS[dice.whole(1, song::KINDS.len() as i64 - 1) as usize];
                let step = match dice.whole(1, 6) {
                    1 | 2 => {
                        let name = format!("?n{n}");
                        let mut make = json!({"id": name, "kind": info.name});
                        for field in info.fields {
                            if field.name != "set" && !dice.one_in(6) {
                                make[field.name] = value(&mut dice);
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
                        json!({"set": id, "field": field, "now": value(&mut dice)})
                    }
                };
                steps.push(step);
            }
            let ask = window.asks(edit(json!(steps)));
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
