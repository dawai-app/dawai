# The program

- **One thread has the song** (`src/owner.rs`), and everyone's edits wait while it's busy. What touches the disk or takes long is done on another and comes back in one step, as `shelf.rs` and `render.rs` do.
- **Tests start dawai** with `Place` and `Dawai` from `tests/common/mod.rs`, which give it a folder, home folder and port of its own.
- **A test that nothing happened** needs something that would have happened by then.
- **After changing how it starts or stops,** try a real `nohup` start, six starts at once, and a start while the old one stops.
- **Try the real window:** on #545 all tests passed while the level bars were empty. In Docker: dawai --first-song --stepped --window-page <address>, a small server for app/dist/window that answers /where, and {"do":"go on","samples":n} every 33 ms.
- **When you cut down random sessions, plant the faults again:** 25 noticed a missing undo, 6 didn't. How to make cancelling an edit land something audible is in `src/open_song/tests.rs`.
- **An agent on a real dawai:** POST JSON-RPC to `http://127.0.0.1:<agents_port>/mcp/<key>`, the key being the first line of `agents-key` in its data folder. After `initialize`, call `look` before any `edit`. `when` is `bar` or `bar 9`, not `next bar`. `tests/common/agent.rs` drives several agents in tests.
- **No `eprintln!` in dawai while its tests run:** nobody reads its errors there, so it kills the thread. Write to a file.
- **Run a new test against a real dawai 12 times:** one that fails once in six can be a real fault.
- **What the audio thread leaves in a plan is gone once `Remote::tidy` drops it,** which any edit can cause. A test lets another plan take over and tidy before it reads.
- **To check a level never jumps,** see `a_level_that_is_taken_or_given_back_never_jumps` in `src/open_song/tests.rs`.
- **Keep's test (`tests/keep.rs`):** when it disagrees with `from_a_top`, print both sides first: the test can be the one that's wrong. The test node's level is small numbers, and a Percent setting reads 0 to 100: after adding to a compared sound, break just that and see the test fail. The engine slides for 5 ms before a jump it sees coming.
- **Keep's long random jams:** run each seed by itself (`KEEP_JAMS=1`, several side by side with `xargs -P`), since one failure ends its group.
- **`tests/stays_fast.rs` can fail though nothing it measures changed:** the depth of the stack moves it (#917). To see if that's it, add 64 unused bytes to the struct, measure again and take them out. Then tell the chief architect: only they raise the limit.
- **To see why a Keep jam fails,** print `jam.seen` where (running - song), the round or the clips change, and both levels by tick. A straight rise over 10 ticks is a note begun anew. The test looks every 4 ticks: for a step right on a jump, jump by hand after `goes(400)`. On GitHub, use a throwaway branch with only that check, and `exit 1` to get its output in the log. After a mend in Keep, run `checks/deep/keep-random-jams` once: 300 jams from new seeds.
- **`examples/players_speed.rs` can differ by chance:** run the one case six more times, turn about, before looking for a cause.
- **A hard kill can miss a file written in place:** read it all the while.
