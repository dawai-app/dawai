# The stage

- **Who gives a track its notes, and which player has a setting,** is decided in one function each: `gives_notes` and `player_for`, in `src/players`. Ask those. The rules are under "Performing" in [plan/core.md](../../plan/core.md).
- **Keep is tested in `crates/dawai/tests/keep.rs`,** which plays what's kept and compares it with what was heard. Run that after any change in `src/keep`.
- **When a random session stops,** first ask whether the stage is wrong, not the test.
- **The song's rules look at a change itself,** not only at where it ends up. So compare a shortcut with the long way in the random sessions.
- **In `tests/moments.rs`,** play a little before asking for `When::Bar`: at the very start the next bar is now.
- **In `tests/sessions.rs`, put a new throw of the dice behind `self.performs`,** or the kept seeds (`FOUND`) stop reaching what they're for. After any change there, run `cargo test -p stage --test sessions -- --ignored many_sessions`.
- **To prove a search unchanged,** print a digest of `waiting()` (`tests/common/both.rs`) over 400 sessions, before and after.
- **A shortcut that goes by a thing's newest change** must also think of a newest one that still waits.
- **Also try** what a moved rule now refuses (`NeedsAPlace`, `NothingNew`), 100 and more unrelated held edits beside the one that matters, and what the random test filters out.
- **Who has a setting:** swap a node for one with the same setting in another unit (`amount` is % on Multiply, dB on Drive), before a loop, in it and under a hand. Do it all twice (hand, undo, hand) and have a second person restart what runs.
- **A made-up player in a test** gives what unchanged code would give, not a number that happens to fit the change.
- **Keep:** compare each `Begins` in `src/keep/heard.rs` with what `plays` in `crates/translator` gives the engine: held notes start only where a pattern begins. When Keep writes a track it used to skip (`is_song`), see what else in those clips gets lost. When `has_ended` gets a new reason, check what asks `until_landed` alone.
- **The sessions never give a plan to the engine,** which refuses a whole one if a track's stretches aren't in order of `from` or a note's `at` is below 0. A change to the notes given needs a test with `Ready::new`.
