# The engine

- **Test with large amounts too:** a tiny one hides a jump.
- **Slides and fades end on a block's edge,** so allow up to 31 samples.
- **Faults come in combinations:** a plan in a loop's last samples, a box that starts later, a switch as a loop goes round, a node that fails as a note begins, two events on one tick in both orders.
- **Plant faults also in the files that only join things up,** such as `wiring.rs`, `ready.rs`, `settings.rs` and `player.rs`.
- **Run a new test against the old code** before you trust it.
- **Before measuring pitch through a filter that's closing, hold it still:** it reads about 1 % flat.
- **A new plan takes over only 5 ms before its moment,** so a test can pass without the mend it's for.
