# The stage

- **Who gives a track its notes, and which player has a setting,** is decided in one function each: `gives_notes` and `player_for`, in `src/players`. Ask those. The rules are under "Performing" in [plan/core.md](../../plan/core.md).
- **Keep is tested in `crates/dawai/tests/keep.rs`,** which plays what's kept and compares it with what was heard. Run that after any change in `src/keep`.
- **When a random session stops,** first ask whether the stage is wrong, not the test.
- **The song's rules look at a change itself,** not only at where it ends up. So compare a shortcut with the long way in the random sessions.
- **In `tests/moments.rs`,** play a little before asking for `When::Bar`: at the very start the next bar is now.
- **In `tests/sessions.rs`, put a new throw of the dice behind `self.performs`,** or the kept seeds (`FOUND`) stop reaching what they're for. After any change there, run `cargo test -p stage --test sessions -- --ignored many_sessions`.
- **To prove a search unchanged,** print a digest of `waiting()` (`tests/common/both.rs`) over 400 sessions, before and after.
- **A shortcut that goes by a thing's newest change** must also think of a newest one that still waits.
