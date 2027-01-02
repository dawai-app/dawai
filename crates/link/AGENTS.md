# The window's connection

- **In window tests the desk's stand-in nodes have no cables,** so a ramp asked with `stage.cue` never starts. Put it there with `stage.takes`.
- **What a window hears has an order:** first what's new, such as the waiting list, then the changes, one of them with the answer inside, and after those `moved`, `taken`, `recording` and the like. Other news, such as `bars`, can come in between: a test reads on until what it wants.
- **Its own tests have made-up nodes:** test the real node list in `crates/dawai/tests/window.rs`.
- **After each join with main,** count the names in `TAKES` in `src/windows.rs`: git can join its length wrongly without a clash.
- **The answer to an edit or undo comes inside the change message** (`answer.ask`), and Keep's says what moved and what stayed (`answer.keep`).
- **Opening another song or making a new one sends the windows away,** so `new_song` gets no answer.
- **A window can jump** with `{"is":"jump","at":<beats>}`, to try when a change lands.
- **A new action of the window** needs a line in `ACTIONS` (`src/actions.rs`), an example `messages/window-edit-*.json`, the count in `every_example_of_an_action_is_done`, and a turn in `crates/song/src/random` that comes up more than 20 times.
