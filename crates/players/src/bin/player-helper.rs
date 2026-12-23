//! What the tests hand to a runner. dawai hands over its own program instead.
//!
//! `player-helper` is a helper. `player-helper ask <code>` is a small dawai that asks for one loop, and never looks at
//! the answer.

use std::time::Duration;

use players::{Ask, Helper, Runner, To, help};

fn main() {
    let words: Vec<_> = std::env::args().collect();
    if words.len() < 3 {
        help();
    }
    let program = std::env::current_exe().expect("this program has a path");
    let runner = Runner::new(
        Helper {
            program,
            words: vec![],
        },
        Duration::from_secs(60),
    );
    let code = words[2].clone();
    runner.play(
        1,
        Ask {
            to: To::Setting,
            code,
            seed: 1,
            n: 1,
            beats: 4.0,
            key: "C".into(),
            tracks: vec![],
        },
    );
    std::thread::sleep(Duration::from_secs(60));
}
