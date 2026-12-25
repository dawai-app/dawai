//! A person's hand on the tempo, through real connections.
use common::{Desk, SECRET, Window, agent};
use nodes as _;
use serde_json::{Value, json};
use song::{Id, Kind, Who};
use stage::{Act, Ask, Long, When};

mod common;

fn greeted(desk: &Desk) -> (Window, Value) {
    let mut window = desk.window();
    let (hello, _) = window.greet(SECRET, None);
    (window, hello)
}

/// Asks, and gives what has the tempo afterwards if that was said, and the answer.
fn asks(window: &mut Window, what: Value) -> (Option<Value>, Value) {
    let ask = window.asks(what);
    let mut all = window.until(ask);
    let answer = all.pop().unwrap();
    let said = all.iter().rfind(|one| one["is"] == "tempo_taken");
    (said.map(|one| one["tempo_taken"].clone()), answer)
}

fn turns(window: &mut Window, to: f64) -> Option<Value> {
    asks(window, json!({"is": "turn_tempo", "now": to})).0
}

fn has_it(desk: &Desk) -> Value {
    let (_, whole) = desk.window().greet(SECRET, None);
    whole["tempo_taken"].clone()
}

/// Reads on until a place says this tempo, or none. An older one can still be on its way.
fn hears_the_tempo(places: &mut Window, tempo: Option<f64>) {
    while places.hears("place")["place"]["tempo"].as_f64() != tempo {}
}

fn hand(on: bool) -> Value {
    json!({"by": "p1", "does": "hand", "on": on})
}

#[test]
fn a_hand_moves_the_tempo_without_an_edit_and_gives_it_back() {
    let desk = Desk::new();
    let (mut window, hello) = greeted(&desk);
    let mut places = desk.window();
    places.say(&json!({"is": "hello", "version": 1, "secret": SECRET, "window": hello["window"]}));
    // Its hello can still be on the way, and then nothing is told there. Once something is heard for it, it's in.
    let track = Id::new(Kind::Track, 10);
    while !desk.sounds(&[(track, [0.5, 0.5])]) {}
    while places.hears("place")["levels"] == json!({}) {}
    desk.sounds(&[]);
    while places.hears("place")["levels"] != json!({}) {}

    assert_eq!(turns(&mut window, 96.0), Some(hand(true)));
    // It stands still, and the place says the tempo all the same.
    desk.sounds(&[]);
    hears_the_tempo(&mut places, Some(96.0));
    // Another step only changes what's heard, so nothing more is said of who has it.
    assert_eq!(turns(&mut window, 90.0), None);
    desk.sounds(&[]);
    hears_the_tempo(&mut places, Some(90.0));
    let whole = desk.window().greet(SECRET, None).1;
    assert_eq!(whole["playback"]["place"]["tempo"], 90.0);
    assert_eq!(whole["tempo_taken"], hand(true));

    let (said, _) = asks(&mut window, json!({"is": "let_go_tempo"}));
    assert_eq!(said, Some(hand(false)));
    assert_eq!(desk.does(|dawai| dawai.stage.tempo()), 90.0);
    // Nothing of it is in the song, so there's nothing to undo.
    assert_eq!(desk.does(|dawai| dawai.stage.song().since(0).count()), 0);

    let (said, answer) = asks(&mut window, json!({"is": "give_tempo_back"}));
    assert_eq!((said, &answer["is"]), (Some(Value::Null), &json!("answer")));
    desk.sounds(&[]);
    hears_the_tempo(&mut places, None);
    assert_eq!(desk.does(|dawai| dawai.stage.tempo()), 120.0);
}

/// Otherwise nobody else could ever give it back.
#[test]
fn a_window_that_goes_away_takes_its_hand_off_the_tempo() {
    let desk = Desk::new();
    let (mut window, _) = greeted(&desk);
    turns(&mut window, 96.0);
    let (mut other, _) = greeted(&desk);
    drop(window);
    assert_eq!(other.hears("tempo_taken")["tempo_taken"], hand(false));

    // One that comes back while its old connection hasn't ended has let go too.
    let (mut window, hello) = greeted(&desk);
    turns(&mut window, 96.0);
    assert_eq!(has_it(&desk), hand(true));
    let back = json!({"run": hello["run"], "window": hello["window"], "answered": 1});
    let mut again = desk.window();
    let (_, whole) = again.greet(SECRET, Some(back));
    assert_eq!(whole["tempo_taken"], hand(false));
}

#[test]
fn only_the_window_that_took_the_tempo_last_lets_go_of_it() {
    let desk = Desk::new();
    let (mut first, _) = greeted(&desk);
    let (mut second, _) = greeted(&desk);
    turns(&mut first, 96.0);
    turns(&mut second, 80.0);
    // The first one's hand isn't on it any more, whatever it says or does.
    asks(&mut first, json!({"is": "let_go_tempo"}));
    assert_eq!(has_it(&desk), hand(true));
    drop(first);
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(has_it(&desk), hand(true));
    // In before the hand comes off, so it's told.
    let (mut third, _) = greeted(&desk);
    drop(second);
    assert_eq!(third.hears("tempo_taken")["tempo_taken"], hand(false));
}

#[test]
fn a_person_takes_an_agents_ramp_back_and_is_told_whose_hand_is_in_the_way() {
    let desk = Desk::new();
    let (mut window, _) = greeted(&desk);
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    desk.does(|dawai| {
        let over = Long::Bars(4);
        let act = Act::RampTempo { to: 96.0, over };
        let ask = Ask::agent(agent()).at(When::Now);
        dawai.stage.cue("Slower", vec![act], ask).unwrap();
    });
    let ramp = window.hears("tempo_taken")["tempo_taken"].clone();
    // Four bars of 4/4 from the start.
    assert_eq!(
        ramp,
        json!({"by": "a2", "does": "ramp", "to": 96.0, "ends": 16.0})
    );
    let (said, answer) = asks(&mut window, json!({"is": "give_tempo_back"}));
    assert_eq!((said, &answer["is"]), (Some(Value::Null), &json!("answer")));

    desk.does(|dawai| dawai.stage.turns_the_tempo(90.0, &Who::new("p2")));
    let (_, answer) = asks(&mut window, json!({"is": "give_tempo_back"}));
    assert_eq!(answer["is"], "refused", "{answer}");
    let why = answer.to_string();
    assert!(
        why.contains("Someone else has a hand on the tempo"),
        "{why}"
    );
}
