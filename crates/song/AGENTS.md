# The song

- **Every rule is there twice,** in `src/rules/` and in `tests/common/fits.rs`. A new one goes in both, and gets a way to break it in `src/random/wrong.rs`.
- **A new song's first records** have no change that made them, so "whose change" can be nobody.
- **Testing undo:** also break the code so it refuses too much, and look at who a refusal names.
- **If a planted fault gets past the random sessions,** make `src/random` do that thing more often.
- **The checks compile `examples/` but hardly run any:** after a new rule, grep them for songs that break it.
- **`tests/words.rs` only proves the mixes it lists:** try odd mixes in one edit, such as deleting a track and disconnecting another, or joined edits that cancel out.
- **A test's model can share the code's fault:** compare it with what callers need (`crates/tools/src/seen.rs` relies on `last_changed`).
- **Compare `Records::odd()` with `odd_after(facts)`** also after turning a cable or moving a node, not only after removing one.
