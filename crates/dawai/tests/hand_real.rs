//! A throwaway try of #1206 in a real dawai, through a real window.
mod common;
use common::{Dawai, Place};
use nodes as _;
use serde_json::{Value, json};
#[path = "common/agent.rs"]
mod agent;
#[path = "../../link/tests/common/window.rs"]
mod window;
use agent::{Agent, person};

const BAR: u32 = 38_400;

fn heard(dawai: &mut Dawai, what: &str) {
    let bar = json!({"do": "go on", "samples": BAR}).to_string();
    dawai.does(&bar);
    println!("=== {what}: {}", dawai.does(&bar)["loudest"]);
}

#[test]
fn a_real_window() {
    for closes in [false, true] {
        println!("=== \n=== the window closes under the hand: {closes}");
        let place = Place::new();
        let mut dawai = Dawai::stepped(&place, "data", 1);
        let juniper = Agent::joins(&place, &dawai);
        juniper.does("edit", json!({"steps": [
            {"set": {"song.tempo": 300}},
            {"add": "track", "name": "Lead"},
            {"add": "node", "is": "notes", "name": "Voice", "to": "lead", "inside": [{"is": "saw"}]},
            {"add": "clip", "to": "lead", "name": "Hook", "at": "1|1", "loop": "1 bar", "for": "60 bars", "notes": "1|1 C4 4"}
        ]}));
        juniper.does("cue", json!({"do": [{"solo": "lead"}]}));
        let (mut window, song) = person(&dawai, &place);
        let all = song.as_array().unwrap();
        let track = all.iter().find(|one| one["name"] == "Lead").unwrap()["id"].clone();
        let level = all
            .iter()
            .find(|one| one["in"] == track && one["is"] == "level")
            .unwrap()["id"]
            .clone();
        dawai.does(r#"{"do":"play"}"#);
        heard(&mut dawai, "before");
        let hand = |is: &str, now: i64| json!({"is": is, "set": level, "field": "set.level", "group": "drag 1", "now": now});
        let ask = window.asks(hand("turn", -40));
        window.until(ask);
        heard(&mut dawai, "the hand at -40 dB");
        juniper.does(
            "edit",
            json!({"steps": [{"remove": "lead"}], "when": "bar 40"}),
        );
        heard(&mut dawai, "the removal waits");
        if closes {
            drop(window);
            std::thread::sleep(std::time::Duration::from_millis(500));
            heard(&mut dawai, "the window is closed");
        } else {
            let ask = window.asks(hand("let_go", -40));
            let said: Vec<Value> = window
                .until(ask)
                .into_iter()
                .filter(|m| m["is"] == "answer" || m["is"] == "refused")
                .collect();
            println!("=== it lets go: {said:?}");
            heard(&mut dawai, "it has let go");
        }
        heard(&mut dawai, "later");
    }
}
