# The window's connection

- **In window tests the desk's stand-in nodes have no cables,** so a ramp asked with `stage.cue` never starts. Put it there with `stage.takes`.
- **After a request's answer, `moved` and `taken` come behind the change that carries it.**
- **Its own tests have made-up nodes:** test the real node list in `crates/dawai/tests/window.rs`.
- **After each join with main,** count the names in `TAKES` in `src/windows.rs`: git can join its length wrongly without a clash.
- **The answer to an edit or undo comes inside the change message** (`answer.ask`), and Keep's says what moved and what stayed (`answer.keep`).
- **Opening another song or making a new one sends the windows away,** so `new_song` gets no answer.
- **A window can jump** with `{"is":"jump","at":<beats>}`, to try when a change lands.
