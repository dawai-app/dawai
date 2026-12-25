# The program

- **One thread has the song** (`src/owner.rs`), and everyone's edits wait while it's busy. What touches the disk or takes long is done on another and comes back in one step, as `shelf.rs` and `render.rs` do.
- **Tests start dawai** with `Place` and `Dawai` from `tests/common/mod.rs`, which give it a folder, home folder and port of its own.
- **A test that nothing happened** needs something that would have happened by then.
- **After changing how it starts or stops,** try a real `nohup` start, six starts at once, and a start while the old one stops.
