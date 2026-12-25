//! What the tests share: a runner with the real helper, and players whose code is what goes inside `loop`.
#![allow(dead_code)]

use std::time::Duration;

use players::{Ask, Gave, Helper, Moves, Runner, Setting, Stopped, To};

pub const HELPER: &str = env!("CARGO_BIN_EXE_player-helper");
/// Far longer than anything here takes, so a busy computer changes nothing. It isn't waited for.
pub const LONG: Duration = Duration::from_secs(60);

pub fn helper() -> Helper {
    Helper {
        program: HELPER.into(),
        words: vec![],
    }
}

/// One that gives a player far more time, for what isn't about time: a slow computer changes nothing then.
pub fn patient_helper() -> Helper {
    Helper {
        words: vec!["patiently".into()],
        ..helper()
    }
}

/// A player on a setting, which can give back one number or text. `inside` starts on line 2.
pub fn ask(inside: &str) -> Ask {
    let code = format!(
        "function loop({{n, random, notes, bar, beats, key, tracks, pitch}}) {{\n{inside}\n}}"
    );
    Ask {
        to: To::Setting,
        code,
        seed: 1,
        n: 7,
        bar: 25,
        beats: 4.0,
        key: "C major".into(),
        tracks: Default::default(),
    }
}

pub fn run(runner: &Runner, ask: Ask) -> Result<Gave, Stopped> {
    runner.play(0, ask);
    runner.wait(LONG).expect("an answer").went
}

pub fn went(runner: &Runner, inside: &str) -> Result<Gave, Stopped> {
    run(runner, ask(inside))
}

pub fn number(number: f64) -> Result<Gave, Stopped> {
    Ok(Gave {
        value: Some(Moves::To(Setting::Number(number))),
        ..Gave::default()
    })
}

pub fn text(went: Result<Gave, Stopped>) -> String {
    match went {
        Ok(Gave {
            value: Some(Moves::To(Setting::Text(text))),
            ..
        }) => text,
        other => panic!("not text: {other:?}"),
    }
}

/// What a player that failed was told.
pub fn why(went: Result<Gave, Stopped>) -> (String, Option<u32>) {
    match went {
        Err(Stopped::Failed { message, line }) => (message, line),
        other => panic!("it didn't fail: {other:?}"),
    }
}

/// What a player that used up its time was told.
pub fn out_of_time(went: Result<Gave, Stopped>) -> (String, Option<u32>) {
    match went {
        Err(Stopped::OutOfTime { message, line }) => (message, line),
        other => panic!("it didn't run out of time: {other:?}"),
    }
}
