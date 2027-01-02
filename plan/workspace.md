# How the work runs in aaw

One public repository, [dawai-app/dawai](https://github.com/dawai-app/dawai), and one aaw workspace. This is how the work flows.

## Who does what

```
Owner ── Assistant
           └── Coordinator            the plan, the order of work, how many builders run
                 ├── Chief architect  the core and the ideas in architecture.md
                 ├── Chief designer   how all of dawai looks and feels
                 ├── Epic leads       one per epic, from plan to finished
                 │     ├── Architect  how this epic is built
                 │     ├── Designer   this epic's screens
                 │     └── Builder + Reviewer, a pair for each ticket
                 ├── Tester           tests from the plan, deep check, the real Mac
                 └── Player           makes music with dawai, reports what got in the way
```

- **The owner talks to the assistant,** which passes things on. They can also open any worker and talk to it.
- **The assistant has the final say when the others can't settle something,** so the work never waits for the owner. Everyone directly under the coordinator can write to it when it's really needed. The rest go through their parent.
- **A lead keeps its epic until the last piece merges,** and starts its own builders and reviewers.
- **The work is tracked on [the board](https://github.com/orgs/dawai-app/projects/1).** An epic is a goal with an end, with its tickets under it.
- **An epic can't change the core or the shared look** without the chief's yes.
- **The Tester writes tests from the plan,** not from the code.

**The epics:** the core, instruments and effects, arranging and editing, mixing and mastering, live playing, and working with agents.

## When a rule is wrong

The team should fix its own rules as it learns, without waiting for the owner. That means the ways of working, the skills, the checks and their limits, and what each worker may do.

1. Whoever is held up tells their parent: which rule, what it cost, and what they'd do instead. They keep to the rule until it changes.
2. It goes up to the assistant, usually through the coordinator, who puts the same complaints together. A chief, a lead, the Tester or the Player can also take it there directly.
3. The assistant decides. It changes what lives in aaw itself, and gives the coordinator what lives in the repository, as a ticket. That goes in like any other change, with the yes it needs.
4. The assistant tells the owner what changed and why.

The owner still decides what dawai is, anything that costs money, whether it's finished, and anything that would let workers reach more than they can now.

## Builders, models and places

**Builders are limited by the Mac.** It copes with up to three builds at once. aaw has no setting for that, so the core's lead shares the places out, core first. A lead asks before it starts a builder.

**Models.** Claude only, and nothing larger than Opus.
- **Opus** builds the core, and the project's setup, checks and tools. The owner decided this, to lay good foundations.
- **Sonnet** does everything it can do, reviews too. AGENTS.md says which reviews need Opus.

**Where they run.** Everyone works in aaw's sandboxes except the Tester, who needs real sound and the real window. A worker on the Mac itself can reach all the owner's files, so it's only that one.

**A Mac build from GitHub,** for the Tester to try without compiling on the Mac: [mac-build.yml](../.github/workflows/mac-build.yml). Never for the owner's own copies.
- **Start,** always from main's file, one at a time, the merge queue first: `gh api -X POST repos/dawai-app/dawai/actions/workflows/mac-build.yml/dispatches -f ref=main -f 'inputs[commit]=<all 40 characters>'`
- **Fetch** within a day, into a new empty folder: `gh run list --workflow mac-build.yml` shows each run with its commit, then `gh run download <id>`. Not with a browser, which may mark the file so that macOS stops it.
- **Check** before opening it: `shasum -a 256 -c sha256.txt`, and the sum is the one in the run's log. Unpacked, `shasum -a 256 -c checksums.txt`.
- **Inside:** `program`, `window/`, `edit_speed`, `versions.txt`. Its Rust and Node are written in the workflow: change them when the Tester's change.
- **If macOS wants a trick to open it, stop** and write that down.

## How a change gets in

1. A lead starts a builder on one ticket.
2. The builder runs the quick check, uses the change once for real, opens a pull request and starts a reviewer.
3. The reviewer reads it against the ticket and the plan. App changes also need a designer's yes, core changes the chief architect's, and changes to Mac sound or the window the Tester's.
4. The reviewer puts it in GitHub's merge queue. That joins it with the newest main, runs the full check, and merges it if everything passed. Nobody asks the owner.
5. The lead clears away finished workers, since each reviewer uses about 2 GB of disk after one full check, Rust included. A builder uses more as it goes on building.

The steps are in [AGENTS.md](../AGENTS.md). A rule on main refuses anything that didn't pass in the queue. Only reviewers put a change there, apart from the changelog worker, whose own lines need no review and no full check.

## Checks stay fast

The quick check runs where the builder works. The full check runs on GitHub, in the merge queue, by itself. The deep check runs there or on the Mac, when someone starts it. They're the same checks everywhere: GitHub only calls `./check`. There the full check is done by four computers side by side: two for half of the screen tests each, one for the Rust tests, one for everything else. Its machines cost nothing, because the repository is public, and they're slower, so they have limits of their own in `checks/limits.json`. When they're down, the full check runs on the Mac. How it all goes is in [AGENTS.md](../AGENTS.md).

| | When | Limit |
|---|---|---|
| **Quick** | While building. Only what the change can affect | 30 s, or 5 s for one node |
| **Full** | Before every merge | 2 min. For now 2 min 30 s, until [#780](https://github.com/dawai-app/dawai/issues/780) has made it shorter |
| **Deep** | When someone starts it. Long playback, thousands of random sessions, the real window and sound | 1 hour |

- **The limit is itself a check.** A change that breaks it doesn't merge. Raising it needs the chief architect's written reason.
- **Building everything for the first time has a limit of its own,** in `checks/limits.json`. It happens once in each new copy, whatever the change is. Later builds count as part of the check.
- **Tests aren't deleted to save time.** They get faster or move to the deep check.
- **A test that sometimes fails is a bug,** with a ticket. It isn't quietly run again.
- **A full check that only took too long,** with every step passing, may go in the queue once more. Both runs are written on the pull request.
- A serious fault found by the deep check becomes a ticket and a small, fast test. A rare one is written down and closed, with the label `rare`.

**A rule that can be checked should be a check,** not a sentence in a worker's instructions.

## What reaches the owner

- **When there's something new worth hearing or trying,** a message saying what it is and how to open it.
- **When it's asked for,** a short note: what's newly possible, what's stuck, and how long the checks take.
- **Real questions only:** anything that changes what dawai is, anything that costs money, whether it's finished, and anything that would let workers reach more than they can now. A lead or chief decides everything else. The assistant decides when a rule should change, and anything they can't settle. A question never stops other work.

## Always

- **Every kind of worker has only the access it needs.** The GitHub key works on this repository and its board only.
- **Nothing runs by the clock.** The owner chose that for now, so the deep check and the note to the owner run when someone starts them.
- **Work carries on overnight** and never waits for approval.

**Another app on this Mac must be left alone:** its data in `~/.dawai`, its ports 8787 and 4173, and the folder `dawai-safe-copies`.
