//! What a window is told of players: which gives a track its notes, and which moves a setting. The test says what each loop gives.
use common::{Desk, Program, SECRET, Window, agent, song_tests};
use serde_json::{Value as Json, json};
use song::{Id, Kind, Song, Step, Value};
use stage::{Act, Ask, Gave, PlayerMoves, PlayersNote, PlayersValue, When};
use time::Ticks;

mod common;

const BEAT: i64 = 960;
/// Of samples, at 120 beats a minute.
const IN_A_BEAT: i64 = 24_000;

struct Tried {
    desk: Desk,
    window: Window,
    /// For each track: itself, its player, and its node.
    all: Vec<[Id; 3]>,
}

/// So many tracks, each with a clip that goes round every beat, a player on it, and a node with a `speed`. It plays.
fn tried(many: i64) -> Tried {
    let mut song = Song::new(song_tests::all_nodes());
    let mut all = vec![];
    for n in 0..many {
        let (track, mut steps) = song.new_track(&format!("Track {n}"), 1, n as f64 + 1.0);
        let [node, clip, player] = [Kind::Node, Kind::Clip, Kind::Player].map(|k| song.new_id(k));
        let time = |beats: i64| Value::Time(Ticks(beats * BEAT));
        let its: [(&str, Value); 5] = [
            ("in", track.into()),
            ("is", "wobbler".into()),
            ("name", format!("Wobbler {n}").into()),
            ("on", true.into()),
            ("set.speed", 800.0.into()),
        ];
        steps.push(Step::make(node, its));
        let its: [(&str, Value); 6] = [
            ("in", track.into()),
            ("name", "Riff".into()),
            ("loop", time(1)),
            ("from", time(0)),
            ("at", time(0)),
            ("for", time(400)),
        ];
        steps.push(Step::make(clip, its));
        let its: [(&str, Value); 5] = [
            ("on", clip.into()),
            ("name", format!("Player {n}").into()),
            ("code", "function loop() {}".into()),
            ("seed", 7i64.into()),
            ("by", "Moss".into()),
        ];
        steps.push(Step::make(player, its));
        song.edit(steps, agent()).unwrap();
        all.push([track, player, node]);
    }
    let desk = Desk::with(song);
    let mut window = desk.window();
    let (_, whole) = window.greet(SECRET, None);
    assert_eq!(whole["given"], json!([]));
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    Tried { desk, window, all }
}

/// One note, and this value for a setting if there's one.
fn gives(speed: Option<Id>) -> Gave {
    let note = PlayersNote {
        at: 0.0,
        pitch: 60.0,
        length: 0.5,
        velocity: 100.0,
    };
    let to = PlayerMoves::To(PlayersValue::Number(200.0));
    Gave {
        notes: Some(vec![note]),
        set: speed
            .map(|node| (node.to_string(), to))
            .into_iter()
            .collect(),
        ..Gave::default()
    }
}

impl Tried {
    fn cue(&self, act: Act) {
        self.desk.does(move |program| {
            let ask = Ask::agent(agent()).at(When::Now);
            program.stage.cue("it", vec![act], ask).unwrap();
        });
    }

    /// Plays on for so many hundredths of a beat, and gives this for each loop that's asked for, or nothing.
    fn plays_on(&self, hundredths: i64, gives: Option<Gave>) {
        for _ in 0..hundredths {
            let gives = gives.clone();
            self.desk.does(move |program| {
                let next = program.stage.played() + IN_A_BEAT / 100;
                program.stage.play_to_next(next);
                if let Some(gives) = gives {
                    answers(program, &gives);
                }
            });
        }
    }

    /// Everything that the window has been told since the last time.
    fn told(&mut self) -> Vec<Json> {
        // It's done already, so nothing comes of it.
        let ask = self.window.asks(json!({"is": "play"}));
        self.window.until(ask)
    }
}

fn answers(program: &mut Program, gives: &Gave) {
    for (id, _) in program.stage.loops_to_run() {
        // A node by its id, and always its speed.
        program.stage.loop_came(id, Ok(gives.clone()), &|_, names| {
            let node = |name: &&str| name.parse().map_err(|_| format!("There's no {name}"));
            let each = names.iter().map(node);
            each.map(|node| Ok((node?, "speed".to_string()))).collect()
        });
    }
}

fn all<'a>(told: &'a [Json], is: &str) -> Vec<&'a Json> {
    let these = told.iter().filter(|one| one["is"] == is);
    these.map(|one| &one[is]).collect()
}

/// Ten players on loops of one beat, so ten loops begin on every beat.
#[test]
fn a_window_is_told_who_gives_the_notes_only_when_thats_different() {
    let mut tried = tried(10);
    let start = |[_, player, _]: &[Id; 3]| Act::StartPlayer { player: *player };
    for one in &tried.all {
        tried.cue(start(one));
    }
    tried.plays_on(150, Some(gives(None)));
    let line = |[track, player, _]: &[Id; 3]| json!({"track": track.to_string(), "player": player.to_string()});
    let lines: Vec<Json> = tried.all.iter().map(line).collect();
    let told = tried.told();
    assert_eq!(all(&told, "given").last(), Some(&&json!(lines)));
    // Every one of them has three more loops.
    tried.plays_on(300, Some(gives(None)));
    assert_eq!(all(&tried.told(), "given"), Vec::<&Json>::new());
    // One that gives no notes keeps its track silent, and still has it.
    tried.plays_on(
        200,
        Some(Gave {
            notes: Some(vec![]),
            ..Gave::default()
        }),
    );
    assert_eq!(all(&tried.told(), "given"), Vec::<&Json>::new());
    let [_, player, _] = tried.all[0];
    tried.cue(Act::EndPlayer { player });
    assert_eq!(all(&tried.told(), "given"), [&json!(lines[1..])]);
    for [_, player, _] in &tried.all[1..] {
        tried.cue(Act::EndPlayer { player: *player });
    }
    assert_eq!(all(&tried.told(), "given").last(), Some(&&json!([])));
}

#[test]
fn a_window_that_comes_during_a_late_loop_is_told_that_its_late() {
    let mut tried = tried(1);
    let [track, player, _] = tried.all[0];
    tried.cue(Act::StartPlayer { player });
    tried.plays_on(150, Some(gives(None)));
    let line = json!({"track": track.to_string(), "player": player.to_string()});
    assert_eq!(all(&tried.told(), "given"), [&json!([line])]);
    // The next loop has been answered already, and the one after that isn't.
    tried.plays_on(200, None);
    let mut late = line.clone();
    late["late"] = true.into();
    assert_eq!(all(&tried.told(), "given"), [&json!([late])]);
    let (_, whole) = tried.desk.window().greet(SECRET, None);
    assert_eq!(whole["given"], json!([late]));
    let gives = gives(None);
    tried.desk.does(move |program| answers(program, &gives));
    assert_eq!(all(&tried.told(), "given"), [&json!([line])]);
}

#[test]
fn a_setting_names_its_player_until_that_leaves_it_also_while_the_song_is_paused() {
    let mut tried = tried(1);
    let [_, player, node] = tried.all[0];
    tried.cue(Act::StartPlayer { player });
    tried.plays_on(150, Some(gives(Some(node))));
    let mut line = common::example("dawai-taken-player")["taken"][0].clone();
    line["set"] = node.to_string().into();
    line["field"] = "set.speed".into();
    line["player"] = player.to_string().into();
    assert_eq!(all(&tried.told(), "taken"), [&json!([line])]);
    let ask = tried.window.asks(json!({"is": "pause"}));
    let paused = tried.window.until(ask);
    assert_eq!(all(&paused, "taken"), Vec::<&Json>::new());
    let (_, whole) = tried.desk.window().greet(SECRET, None);
    assert_eq!(whole["taken"], json!([line]));
    tried.cue(Act::EndPlayer { player });
    // Asking to play would change more.
    let ask = tried.window.asks(json!({"is": "pause"}));
    let told = tried.window.until(ask);
    line.as_object_mut().unwrap().remove("player");
    // This node has no cable, so nobody can say where the player had it, and it's left at what the song has. So has a file.
    line.as_object_mut().unwrap().remove("file");
    assert_eq!(all(&told, "taken"), [&json!([line])]);
}

#[test]
fn a_window_starts_and_stops_a_player_and_is_told_how_it_is() {
    let mut tried = tried(1);
    let [_, player, _] = tried.all[0];
    let says = |state: &str, by: Option<&str>| {
        let mut line = json!({"player": player.to_string(), "state": state});
        if let Some(by) = by {
            line["by"] = by.into();
        }
        json!([line])
    };
    let (_, whole) = tried.desk.window().greet(SECRET, None);
    assert_eq!(whole["players"], says("stopped", None));
    let person = whole["people"][0]["id"].as_str().unwrap().to_string();
    // Off the bar line, so that the start has one to wait for.
    tried.plays_on(50, None);
    let ask = tried
        .window
        .asks(json!({"is": "start", "player": player.to_string()}));
    let answered = tried.window.until(ask);
    assert_eq!(answered.last().unwrap()["is"], "answer");
    assert_eq!(all(&answered, "players"), [&says("waiting", Some(&person))]);
    tried.plays_on(600, Some(gives(None)));
    // And a file with any of its clip's bars leaves it out.
    let mut running = says("running", Some(&person));
    running[0]["left_out"] = json!({"from": 0.0, "to": 400.0});
    assert_eq!(all(&tried.told(), "players").last(), Some(&&running));
    // It stops at once, not on the next bar.
    let ask = tried
        .window
        .asks(json!({"is": "stop", "player": player.to_string()}));
    let answered = tried.window.until(ask);
    assert_eq!(all(&answered, "players"), [&says("stopped", None)]);
}

#[test]
fn keep_as_notes_is_one_edit_that_stops_the_player_and_undo_leaves_it_stopped() {
    let mut tried = tried(1);
    let [_, player, _] = tried.all[0];
    let keep = json!({"is": "keep_notes", "player": player.to_string()});
    let asks = |tried: &mut Tried, ask: &Json| {
        let ask = tried.window.asks(ask.clone());
        tried.window.until(ask).pop().unwrap()
    };
    assert_eq!(asks(&mut tried, &keep)["wrong"], "It isn’t running.");
    tried.cue(Act::StartPlayer { player });
    tried.plays_on(50, Some(gives(None)));
    let early = asks(&mut tried, &keep);
    assert_eq!(early["wrong"], "It hasn’t finished a loop yet.");
    tried.plays_on(200, Some(gives(None)));
    let kept = asks(&mut tried, &keep);
    assert_eq!(kept["is"], "change", "{kept}");
    assert_eq!(
        kept["change"]["called"],
        "converted Player 0 to notes in “Riff”"
    );
    let is = tried.told();
    let is = all(&is, "players").pop().cloned();
    let number = kept["change"]["edit"].clone();
    assert_eq!(
        is.map(|all| all[0]["state"].clone()),
        Some(json!("stopped"))
    );
    let undone = asks(&mut tried, &json!({"is": "undo", "number": number}));
    assert_eq!(undone["is"], "change", "{undone}");
    let told = tried.told();
    assert!(
        all(&told, "players")
            .iter()
            .all(|all| all[0]["state"] == "stopped")
    );
}
