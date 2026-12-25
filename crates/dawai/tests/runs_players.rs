//! dawai's own program is what runs players' code, when it's started with one extra word.

use std::process::{Command, Stdio};
use std::time::Duration;

use players::{Ask, Helper, Note, Runner, Stopped, To};

const DAWAI: &str = env!("CARGO_BIN_EXE_dawai");
const LONG: Duration = Duration::from_secs(60);

#[test]
fn dawai_runs_a_player_and_one_that_never_ends_doesnt_stop_the_next() {
    let runner = Runner::new(
        Helper {
            program: DAWAI.into(),
            words: vec!["run-players".into()],
        },
        LONG,
    );
    let hat = Note {
        at: 1.0,
        pitch: 42.0,
        length: 0.25,
        velocity: 90.0,
    };
    let went = |code: &str| {
        let to = To::Clip(vec![hat]);
        runner.play(
            1,
            Ask {
                to,
                code: code.into(),
                seed: 1,
                n: 1,
                bar: 1,
                beats: 4.0,
                key: "C".into(),
                tracks: Default::default(),
            },
        );
        runner.wait(LONG).expect("an answer").went
    };
    let good = "function loop({notes}) { return notes.map(x => ({...x, at: x.at + 1})) }";
    assert_eq!(
        went(good).expect("it runs").notes,
        Some(vec![Note { at: 2.0, ..hat }])
    );
    let stuck = went("function loop() { [].reverse.call({length: 2**53-1}) }");
    assert!(matches!(stuck, Err(Stopped::OutOfTime { .. })), "{stuck:?}");
    assert!(went(good).is_ok());
}

/// It says only that it's ready, then goes as soon as nobody can ask it anything.
#[test]
fn as_a_helper_it_does_nothing_else() {
    let helper = Command::new(DAWAI)
        .arg("run-players")
        .stdin(Stdio::null())
        .output()
        .expect("it starts");
    assert!(helper.status.success());
    assert_eq!(String::from_utf8_lossy(&helper.stdout), "ready\n");
}
