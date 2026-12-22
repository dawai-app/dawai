# Checks

- A check is any executable file in `quick`, `full` or `deep`. Adding a file adds a check. It passes when it exits 0.
- A quick check can say which files it's about, in a comment near its top: `# affects: crates/**, Cargo.lock`. It then only runs when one of them changed.
- Each level's time limit is in `limits.json`. Make checks faster before asking for more time. Raising a limit needs a new written reason there, and the chief architect's yes.
- Break the thing it checks once, to see the check fail.
