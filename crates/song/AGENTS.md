# The song

- **Every rule is there twice,** in `src/rules/` and in `tests/common/fits.rs`. A new one goes in both, and gets a way to break it in `src/random/wrong.rs`.
- **A new song's first records** have no change that made them, so "whose change" can be nobody.
- **Testing undo:** also break the code so it refuses too much, and look at who a refusal names.
- **If a planted fault gets past the random sessions,** make `src/random` do that thing more often.
- **The checks compile `examples/` but hardly run any:** after a new rule, grep them for songs that break it.
- **`tests/words.rs` only proves the mixes it lists:** try odd mixes in one edit, such as deleting a track and disconnecting another, or joined edits that cancel out.
- **A test's model can share the code's fault:** compare it with what callers need (`crates/tools/src/seen.rs` relies on `last_changed`).
- **Compare `Records::odd()` with `odd_after(facts)`** also after turning a cable or moving a node, not only after removing one.
- **`Desk::does` in `tests/common/desk.rs` panics when an edit rightly changes nothing:** in a random test look at `draft.done().0.is_empty()` first, and still compare with the model.
- **A rule about sound getting louder:** list the ways to wire round it (before, after, beside, one end kept) and test each by sound.
- **Once a `saver` is closed its folder takes no more writing or removing,** so a test tidies before `saver.close`.
- **A rule that goes by an outcome's list** (such as `cut`): check what `SongDraft::done` leaves out of it (#1361).
- **A new field** is a line in `src/kinds.rs` and words in `src/sentence.rs`, and agents can set it at once. A song that uses it can't be opened by an older copy of dawai, so it needs the chief architect's yes and the deep check on saving before the owner's next copy.
- **In a sentence a kind is `Kind::called()`** ("device", "scene"): printed as it is, it's the file's word (`node`, `row`). Looking for sentences, grep also for words put in as arguments, and after changing them look in `crates/dawai/tests/together` too.
- **A rule that's asked at an edit's end** (`check_edit`) also needs `fits_as_one` in `src/random/mod.rs`.
- **Before a test removes a sample,** it removes the entries that name it (`naming_of`).
- **Versions are only reached through the saving thread's own `Disk`,** by names inside the song's folder, and never by a path: the folder can get another place while the song is open. Whatever reads a version's song goes through `read_whole` in `src/saving/versions.rs`, which compares its fingerprint.
- **After a change to versions,** also run `checks/deep/song-saving`, or its tests with `SAVING_VERSIONS=1`.
