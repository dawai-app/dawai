//! The program. Starts everything and joins it up.

/// This is all it takes for every node to be in the program. The rest finds them through the kit's list.
use nodes as _;

/// With this one word, the program only runs players' code for a dawai that's already going. See `players`.
const RUNS_PLAYERS: &str = "run-players";

fn main() {
    // Before anything else, so that a helper never opens a song, a port or a sound device.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|word| word == RUNS_PLAYERS)
    {
        players::help();
    }
    let nodes = kit::describe::nodes().len();
    println!("dawai: nothing to play yet. It has {nodes} nodes.");
}
