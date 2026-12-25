# How the work runs in aaw

One public repository, [dawai-app/dawai](https://github.com/dawai-app/dawai). One new aaw workspace. This describes how the work should flow. **The new workspace's assistant sets it up,** using aaw's setup guide.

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
- **The work is tracked on [the board](https://github.com/orgs/dawai-app/projects/1).** Each epic is one card, owned by its lead, with its tickets under it.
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

## The core comes first

Until the song format, the tools and the node kit are all in main, only the core lead with its builders and reviewers, the two chiefs, the Tester and the Player work. The owner decided this.

The other five epics each have a lead, an architect and a designer. They:
1. Send the chief architect one list of what they need from the core, save their drafts, and stop.
2. Start planning again when all three are in main. They check their drafts against those first.
3. Start building once the parts they need are in main.

| Who | What they do while the core is built |
|---|---|
| **Chief architect** | Settles the song format, the tools and the node kit first, then guides the core |
| **Chief designer** | The look, the shared controls and all three views |
| **Core lead** | Builds the core with its builders and reviewers |
| **Tester** | The checks, the deep check and the first tests |
| **Player** | Writes the fixed music briefs, then tries the tools as soon as they answer |

**Builders are limited by the Mac.** It copes with about three heavy builds at once, or five or six on nodes. aaw has no setting for that, so the coordinator shares them out. The core gets them first.

**Models.** Claude only. A builder runs on Opus 5.6 unless its lead picks Sonnet 5.6.
- **Opus 5.6, always:** every builder on the core, and on setting up the project, its checks and its tools, however small the ticket. The owner decided this, to lay good foundations.
- **Sonnet 5.6:** in the other epics, small and medium changes, and anything simple.
- **Opus 5.6:** everything else, including both chiefs. It's the top model used.

**Where they run.** Everyone works in aaw's sandboxes except the Tester, who needs real sound and the real window. A worker on the Mac itself can reach all the owner's files, so it's only that one.

## How a change gets in

1. A lead starts a builder on one ticket.
2. The builder runs the quick check, uses the change once for real, opens a pull request and starts a reviewer.
3. The reviewer reads it against the ticket and the plan. App changes also need a designer's yes, core changes the chief architect's, and changes to Mac sound or the window the Tester's.
4. The reviewer puts it in GitHub's merge queue. That joins it with the newest main, runs the full check, and merges it if everything passed. Nobody asks the owner.
5. The lead clears away finished workers, since each reviewer uses about 2 GB of disk after one full check, Rust included. A builder uses more as it goes on building.

The steps are in [AGENTS.md](../AGENTS.md). A rule on main refuses anything that didn't pass in the queue. Only reviewers put a change there, apart from the changelog worker, whose own lines need no review and no full check.

## Checks stay fast

The quick check runs where the builder works. The full check runs on GitHub, in the merge queue, by itself. The deep check runs there or on the Mac, when someone starts it. They're the same checks everywhere: GitHub only calls `./check`. Its machines cost nothing, because the repository is public, and they're slower, so they have limits of their own in `checks/limits.json`. When they're down, the full check runs on the Mac. How it all goes is in [AGENTS.md](../AGENTS.md).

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
- A fault found by the deep check becomes a ticket and a small, fast test.

**A rule that can be checked should be a check,** not a sentence in a worker's instructions.

## What reaches the owner

- **When there's something new worth hearing or trying,** a message saying what it is and how to open it.
- **When it's asked for,** a short note: what's newly possible, what's stuck, and how long the checks take.
- **Real questions only:** anything that changes what dawai is, anything that costs money, whether it's finished, and anything that would let workers reach more than they can now. A lead or chief decides everything else. The assistant decides when a rule should change, and anything they can't settle. A question never stops other work.

## Before building starts

1. This plan is in the repository. Workers can't message another workspace, so everything they need has to be there.
2. Every kind of worker is set up, with a short skill and only the access it needs. The GitHub key works on this repository and its board only.
3. Nothing runs by the clock. The owner chose that for now, so the deep check and the note to the owner run when someone starts them. When there's room at night, the coordinator asks the Tester to run the deep check on main.
4. The checks and the setup script for new workers are in place.
5. **A rehearsal has passed.** One tiny change goes all the way through. A failing test and a slow test are each tried once, and must be stopped.
6. The usage reset has happened, the Mac is plugged in and kept awake, and no other workspace is building.

**Another app on this Mac must be left alone:** its data in `~/.dawai`, its ports 8787 and 4173, and the folder `dawai-safe-copies`.

## How long it might take

Two earlier projects run this way merged at most 55 and 62 changes in 10 hours. The whole product is a guessed 300–450, so about four to six days at that pace. The first morning should bring a working core and a good start on the rest, not a finished app.

Work carries on overnight and never waits for approval.
