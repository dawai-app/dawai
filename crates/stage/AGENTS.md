# The stage

- **Who gives a track its notes, and which player has a setting,** is decided in one function each: `gives_notes` and `player_for`, in `src/players`. Ask those. The rules are under "Performing" in [plan/core.md](../../plan/core.md).
- **Keep is tested in `crates/dawai/tests/keep.rs`,** which plays what's kept and compares it with what was heard. Run that after any change in `src/keep`.
- **When a random session stops,** first ask whether the stage is wrong, not the test.
- **The song's rules look at a change itself,** not only at where it ends up. So compare a shortcut with the long way in the random sessions.
- **In `tests/moments.rs`,** play a little before asking for `When::Bar`: at the very start the next bar is now.
