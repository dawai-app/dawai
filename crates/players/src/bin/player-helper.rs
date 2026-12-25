//! What the tests hand to a runner. dawai hands over its own program instead.
//!
//! `player-helper` is a helper. `player-helper patiently` is one that gives a player far more time. `player-helper ask <file>` is a small dawai with a helper of its own, which first writes
//! its process id in that file.

use std::time::Duration;

use players::{Ask, Helper, Runner, To, help, help_patiently};

const LONG: Duration = Duration::from_secs(60);

fn main() {
    let words: Vec<_> = std::env::args_os().collect();
    if words.get(1).is_some_and(|word| word == "patiently") {
        help_patiently();
    }
    if words.len() < 3 {
        help();
    }
    let this = std::env::current_exe().expect("this program has a path");
    let script = "echo $$ > \"$1\"; exec \"$2\"";
    let words = vec![
        "-c".into(),
        script.into(),
        "sh".into(),
        words[2].clone(),
        this.into(),
    ];
    let runner = Runner::new(
        Helper {
            program: "/bin/sh".into(),
            words,
        },
        LONG,
    );
    let code = "function loop() { return 1 }".into();
    runner.play(
        1,
        Ask {
            to: To::Setting,
            code,
            seed: 1,
            n: 1,
            bar: 1,
            beats: 4.0,
            key: "C".into(),
            tracks: Default::default(),
        },
    );
    std::thread::sleep(LONG);
}
