# The tools agents use

- **All the tools' words together have a limit,** and a test in `src/words.rs` holds it. What only some jobs need goes on a page in `src/help`.
- **Slow work in the middle of an `edit`,** such as finding hits, goes through `src/slow.rs`: the step runs again from its start until it needs nothing more.
- **When `look/tests/everything.txt` differs,** read each line that changed before you put the new text in.
- **An agent's words reach the next step of an `edit`** before the song's rules have seen them. Never `expect` what only the rules promise.
- **What a stand-in for the open song does in a test** also needs a plain test in `crates/dawai`, on the real `OpenSong`.
- **A step that runs again gives a new thing another id,** so know an earlier answer by its step and place. With 200 tracks `Names::new` is dear: make it once per pass.
