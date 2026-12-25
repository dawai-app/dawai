# The song

- **Every rule is there twice,** in `src/rules/` and in `tests/common/fits.rs`. A new one goes in both, and gets a way to break it in `src/random/wrong.rs`.
- **A new song's first records** have no change that made them, so "whose change" can be nobody.
- **Testing undo:** also break the code so it refuses too much, and look at who a refusal names.
- **If a planted fault gets past the random sessions,** make `src/random` do that thing more often.
- **No check runs `examples/`, here or in other crates:** after a new rule, grep them for songs that break it.
