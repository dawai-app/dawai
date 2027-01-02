# Checks

- A check is any executable file in `quick`, `full` or `deep`. Adding a file adds a check. It passes when it exits 0.
- A quick check can say which files it's about, in a comment near its top: `# affects: crates/**, Cargo.lock`. It then only runs when one of them changed.
- `./check quick` puts the changed files in `CHANGED_FILES`, one a line, when it knows them. A check may then do only what they can reach, and says so on a line that starts with `Note: `, which is shown when it passes. Without it, a check does everything.
- Each level's time limit is in `limits.json`. Make checks faster before asking for more time. Raising a limit needs a new written reason there, and the chief architect's yes.
- On GitHub the limits under `on GitHub` in `limits.json` count instead, because its computers are slower. What starts there is in `.github/workflows`, and tests nothing itself: it only calls `./check`. `checks/quick/github-workflows` holds it to the ways it may start, reading only, GitHub's own actions at a whole commit, no secrets, and a time limit on every job. A full check there is four jobs side by side: `./check full --part screens-1` and `--part screens-2`, which are `checks/full/look` with half of the test files each, `--part rust-tests`, which is `checks/quick/rust-test`, and `--part rest`, which is every other step, a new one too. Both of these build the Rust tests, because the long tests need the same programs. `app/gallery/run.ts` deals the files out, and fails if one is in neither half. Main asks for the check called `queue`. That job always runs, because GitHub counts what's skipped as passed, and passes only when all four parts say they did. The job `tell` is the only one that may write, and only comments: it never gets a copy of the change.
- GitHub keeps what's built from outside packages, which saves about 4 minutes a run. Only runs on `main` keep it, and every branch reads that. What's ours is taken out before it's kept, or it grows with every run: it was 19 of 20 GB. After a change to `Cargo.toml`, `Cargo.lock` or `app/package-lock.json` has merged, one starts by itself. Our own code is always built again.
- If a check builds a lot, put a file at the same path in `build` that builds it with the same command: `checks/build/quick/rust-test` is for `checks/quick/rust-test`. Those run first, and only for the checks that will run. If one fails, nothing else is checked. So one whose check also finds other faults, such as `rust-lint`, never fails, and leaves them to its check.
- The first build in a new copy, or after a change to `Cargo.toml`, `Cargo.lock` or the Rust version, has the `build` limit. Later ones count towards the level's own limit.
- A test in quick takes under half a second, never waits for time to pass, and never fails because the computer is slow. What needs more, such as long random runs, goes in full with `in_full` in its name, and quick keeps a short one. Both are the same code with another number, and the long one is `#[ignore]`. `checks/full/tests-in-full` runs them all, and `checks/quick/long-tests` sees that both marks are there. Thousands of random sessions go in deep, which the Tester runs on main when there's room at night.
- Rust test programs run a few at once: see `checks/programs.py`. So a test takes a port the system picks, and puts its process number in the name of any file or folder it makes.
- Break the thing a new check is for once, to see it fail. For tests, AGENTS.md says how many planted faults are enough.
- If main brought a new or changed check, run that one on your branch.
- Two copies of dawai that share one `CARGO_TARGET_DIR` can build with the wrong crate.
- To find a test that fails on a busy computer, run it three times as `taskset -c 0 ./checks/full/<name>`.
- To try a change to `check` itself, run the old and the new side by side in scratch repositories, and measure both clock and processor time.
- A test that hangs: build with `--no-run`, then run the program with a time limit of its own.
- Many records in a test go in with one edit: one by one, 75 samples took 9 s.
- Before running more side by side in a check, measure the lowest `MemAvailable` in `/proc/meminfo` by the second, not only the time.
- Compare the full check's times only when nobody else is building.
- `taskset -c 0` busy loops hardly raise processor time, so divide a time limit by 2 to 5 to see a starved test fail.
- To prove a timing fault, put a 150 ms sleep in the gap and run many good cases.
- A test that makes something fail counts that it did.
- A random test that asks "was everything tried" can pass by a lucky seed: run it from 20 others.
- To test "the same rule as X", compare with X itself on thousands of random cases.
- A change under `jobs:` in `.github/workflows/checks.yml` changes a sum in `checks/quick/github-workflows`, and the chief architect's yes is for the new commands, not the sum. To try a step's script without GitHub, cut out its `run` text and run it with `bash -e`, with a stand-in `./check` that fails.

## Planting faults

- First see every test pass. Then print which test failed for each fault, not only that one did.
- One fault at a time, each replacing a text that's in the code exactly once. Check that again after a merge. A filter on test names can leave out the test that would notice.
- Don't run the script under `timeout`: the last fault stays in the file. Give it a limit of its own, look at `git diff` afterwards, and build again before you try dawai by hand.
- A fault counts only if the test fails for its reason.
- See a new test for a mend fail without the mend.
- If a fault isn't noticed, ask first whether the code is needed.
- With threads or two connections, run a fault 12 times. With random tests, from 10 starting seeds.
- A test that compares two answers can miss what moves both. Give it something fixed to compare with.
- A test that something is refused can pass because a later rule refuses it in the same words.

## Random sessions

- A new rule or random edit changes what every seed gives. See that kept seeds still do what they're for, and give what a session found a small test of its own.
- If you make a test run fewer sessions, plant its faults again.
- When a model and the code disagree, print the facts first, then read.
- To tell whether a failing seed is yours or main's, compare the sound, not pass or fail: in two worktrees, print a digest of every sample for each seed, and diff.

## Trying things on GitHub

- **A throwaway branch** whose `checks/first-build` runs your own script does a real try, many runs of a new test and a run without the mend in one go, or counts something in the random sessions. `first-build` shows what a step of its own said only when it failed, so end such a step with `exit 1`; a script in the place of `first-build` shows everything. Open no pull request from such a branch. Delete it after.
- **Old against new:** put the old rule behind an environment variable, or have the script put the old files back. Parts side by side: in that branch's workflow, write `part: [with, without]` in the job `check`, and let the script go by `$PART`. Computers there differ by up to 1.8 times, so time both in one job, in turns. End its `case` with `*) echo FAILED; exit 1`, or a part with a wrong name passes. Several branches in one run: copy the script to `/tmp`, then let each part `git fetch` and check out its own.
- **A long random run of one crate:** run only your test, with `set -o pipefail`. `deep` hides a failed step until the whole run ends, over 80 minutes.
- **Name a test program together with its crate** (`sessions` is in both song and stage), and see that "N passed" isn't 0.
- **Screen tests:** `npx playwright install --with-deps chromium`, then `checks/full/look`.
- **To get files out** (pictures, WAVs), print them as base64 lines (`xz` first for sound), and keep them on an orphan branch of your own, about 5 pictures a push: 3 MB at once fails. Print them first, since a job stops at 30 minutes, and read such a log with Python: `grep` can hang on it.
- **A log that answers 404** is in the zip of `actions/runs/<id>/logs`.
- **A commit with a pull request open has a second run,** which tests nothing and ends in seconds: find yours by `display_title`. After a failed push, a run by hand takes the old commit: look with `git ls-remote` first.
- **`checks/quick/rust-reads` compiles the whole workspace,** though its name doesn't say so.
- **A new or changed `in_full` test** runs once by itself in your throwaway run before the queue.
- **A changed workflow on a throwaway branch** fails `checks/quick/github-workflows`: that's meant to be. Try a new one in place of `checks.yml`.
- **What only runs on a Mac** goes in a run of its own, with `runs-on: macos-26`. When no Mac is free, GitHub cancels it after 15 minutes without a log, so put a Linux job beside it if that tells you something.
- **A Node script with Playwright ignores the TERM of `timeout`:** use `timeout -s KILL`, and `"ignore"` for dawai's errors.
- **A planted fault that doesn't compile proves nothing:** read the log. In a Rust test use `recv_timeout`, since `recv` hangs on one.
