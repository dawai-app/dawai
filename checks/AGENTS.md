# Checks

- A check is any executable file in `quick`, `full` or `deep`. Adding a file adds a check. It passes when it exits 0.
- A quick check can say which files it's about, in a comment near its top: `# affects: crates/**, Cargo.lock`. It then only runs when one of them changed.
- `./check quick` puts the changed files in `CHANGED_FILES`, one a line, when it knows them. A check may then do only what they can reach, and says so on a line that starts with `Note: `, which is shown when it passes. Without it, a check does everything.
- Each level's time limit is in `limits.json`. Make checks faster before asking for more time. Raising a limit needs a new written reason there, and the chief architect's yes.
- On GitHub the limits under `on GitHub` in `limits.json` count instead, because its computers are slower. What starts there is in `.github/workflows`, and tests nothing itself: it only calls `./check`. `checks/quick/github-workflows` holds it to reading only, GitHub's own actions at a whole commit, no secrets, and a time limit on every job.
- GitHub keeps what's built from outside packages, which saves about 4 minutes a run. Only what a run on `main` kept is there for every branch. So after a change to `Cargo.toml`, `Cargo.lock` or `app/package-lock.json` has merged, start one full check there with `ref=main`. Our own code is always built again.
- If a check builds a lot, put a file at the same path in `build` that builds it with the same command: `checks/build/quick/rust-test` is for `checks/quick/rust-test`. Those run first, and only for the checks that will run.
- The first build in a new copy, or after a change to `Cargo.toml`, `Cargo.lock` or the Rust version, has the `build` limit. Later ones count towards the level's own limit.
- A test in quick takes under half a second, never waits for time to pass, and never fails because the computer is slow. What needs more, such as long random runs, goes in full with `in_full` in its name, and quick keeps a short one. Both are the same code with another number, and the long one is `#[ignore]`. `checks/full/tests-in-full` runs them all, and `checks/quick/long-tests` sees that both marks are there. Thousands of random sessions go in deep, which the Tester runs on main when there's room at night.
- Rust test programs run a few at once: see `checks/programs.py`. So a test takes a port the system picks, and puts its process number in the name of any file or folder it makes.
- Break the thing a new check is for once, to see it fail. For tests, AGENTS.md says how many planted faults are enough.
