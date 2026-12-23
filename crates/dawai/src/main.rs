//! The program. Starts everything and joins it up.

/// This is all it takes for every node to be in the program. The rest finds them through the kit's list.
use nodes as _;

fn main() {
    let nodes = kit::describe::nodes().len();
    println!("dawai: nothing to play yet. It has {nodes} nodes.");
}
