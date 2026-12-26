# The engine

- **Test with large amounts too:** a tiny one hides a jump.
- **Slides and fades end on a block's edge,** so allow up to 31 samples.
- **Faults come in combinations:** a plan in a loop's last samples, a box that starts later, a switch as a loop goes round, a node that fails as a note begins, two events on one tick in both orders.
- **Plant faults also in the files that only join things up,** such as `wiring.rs`, `ready.rs`, `settings.rs` and `player.rs`.
- **Run a new test against the old code** before you trust it.
- **Before measuring pitch through a filter that's closing, hold it still:** it reads about 1 % flat.
- **A new plan takes over only 5 ms before its moment,** so a test can pass without the mend it's for.
- **Also try** a rate other than 48,000, left and right swapped, `io.beats`, a curve under a fast mover and something late in a box. Run a new random model for hundreds of sessions.
- **Test what a plan takes out:** cables removed while shut, put back 10 samples later, or moved twice before the first fade is forgotten.
- **When a rule takes cables out of a circle,** try source > mix > Delay > out with Delay > mix, and also source > Delay > Filter > out with Filter > Delay. Try two nodes failing in one block, and what a Notes box's `go_on_as` puts back after a failure.
- **A block made from several courses:** ask which one each field of `Place` comes from.
- **`loudest_above_2_khz` skips the first quarter second,** so put silence in front if the start matters. For a 50 Hz tone at 120 bpm use tick 970, not 960.
- **For slow single blocks on a busy Mac,** time plain arithmetic beside the engine.
- **For anything new handed to the player,** ask what ten at once do: while a device opens, they pile up and land in its first block.
- **For a new way to make or begin a player,** ask where settings get their first value (`src/settings.rs`), also inside a Notes box, on Master and in a node that runs late.
