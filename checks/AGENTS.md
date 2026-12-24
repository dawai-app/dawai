# Checks

- A check is any executable file in `quick`, `full` or `deep`. Adding a file adds a check. It passes when it exits 0.
- A quick check can say which files it's about, in a comment near its top: `# affects: crates/**, Cargo.lock`. It then only runs when one of them changed.
- `./check quick` puts the changed files in `CHANGED_FILES`, one a line, when it knows them. A check may then do only what they can reach, and says so on a line that starts with `Note: `, which is shown when it passes. Without it, a check does everything.
- A full check can name checks that may run while it does, as `look` does: `# beside: full/tests-in-full, full/the-nodes-rule`. That only happens where there are 8 processors or more. Together they count their time by the clock, or what they'd have counted one after another if that's less. Never name one that runs Rust tests which must run alone (`ALONE` in `checks/programs.py`), or one that measures time.
- Each level's time limit is in `limits.json`. Make checks faster before asking for more time. Raising a limit needs a new written reason there, and the chief architect's yes.
- On GitHub the limits under `on GitHub` in `limits.json` count instead, because its computers are slower. What starts there is in `.github/workflows`, and tests nothing itself: it only calls `./check`. `checks/quick/github-workflows` holds it to reading only, GitHub's own actions at a whole commit, no secrets, and a time limit on every job.
- GitHub keeps what's built from outside packages, which saves about 4 minutes a run. Only what a run on `main` kept is there for every branch. So after a change to `Cargo.toml`, `Cargo.lock` or `app/package-lock.json` has merged, start one full check there with `ref=main`. Our own code is always built again.
- If a check builds a lot, put a file at the same path in `build` that builds it with the same command: `checks/build/quick/rust-test` is for `checks/quick/rust-test`. Those run first, and only for the checks that will run. If one fails, nothing else is checked. So one whose check also finds other faults, such as `rust-lint`, never fails, and leaves them to its check.
- The first build in a new copy, or after a change to `Cargo.toml`, `Cargo.lock` or the Rust version, has the `build` limit. Later ones count towards the level's own limit.
- A test in quick takes under half a second, never waits for time to pass, and never fails because the computer is slow. What needs more, such as long random runs, goes in full with `in_full` in its name, and quick keeps a short one. Both are the same code with another number, and the long one is `#[ignore]`. `checks/full/tests-in-full` runs them all, and `checks/quick/long-tests` sees that both marks are there. Thousands of random sessions go in deep, which the Tester runs on main when there's room at night.
- Rust test programs run a few at once: see `checks/programs.py`. So a test takes a port the system picks, and puts its process number in the name of any file or folder it makes.
- Break the thing a new check is for once, to see it fail. For tests, AGENTS.md says how many planted faults are enough.
- If main brought a new or changed check, run that one on your branch.
- Two copies of dawai that share one `CARGO_TARGET_DIR` can build with the wrong crate.
- To find a test that fails on a busy computer, run it three times as `taskset -c 0 ./checks/full/<name>`.
- To try a change to `check` itself, run the old and the new side by side in scratch repositories, and measure both clock and processor time.

## Planting faults

- First see every test pass. Then print which test failed for each fault, not only that one did.
- One fault at a time, each replacing a text that's in the code exactly once. Check that again after a merge. A filter on test names can leave out the test that would notice.
- Don't run the script under `timeout`: the last fault stays in the file. Give it a limit of its own, look at `git diff` afterwards, and build again before you try dawai by hand.
- If a fault isn't noticed, ask first whether the code is needed.
- With threads or two connections, run a fault 12 times. With random tests, from 10 starting seeds.
- A test that compares two answers can miss what moves both. Give it something fixed to compare with.
- A test that something is refused can pass because a later rule refuses it in the same words.

## Random sessions

- A new rule or random edit changes what every seed gives. See that kept seeds still do what they're for, and give what a session found a small test of its own.
- If you make a test run fewer sessions, plant its faults again.
- When a model and the code disagree, print the facts first, then read.
