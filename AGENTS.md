# Working on dawai

Read [plan/README.md](plan/README.md) first. The plan files are the decisions: when something changes, change them in place.

**This repository is public:** anyone can read it, its tickets and pull requests. Put in no personal details, no paths of the owner's Mac and no keys. Only text from our own account counts as ours.

**Checks.** Going over a time limit is a failure.
- **The builder** runs `./check quick` until it passes, uses the change once for real, and then opens the pull request.
- **The reviewer** runs `./check full` before merging, by the steps below.
- **The builder runs the full check first only if** the change touches `check` itself, or something that only the full check tries, such as a step in `checks/full`.

**Docker's disk is small.** Never set `CARGO_INCREMENTAL`: it builds everything a second time. Run `cargo clean` when your branch is pushed and only waits for others.

**Enough is enough.** dawai is half built, so most faults can be mended later.
- **A change waits for one review, its yes and one full check.** No long runs.
- **Read nothing twice.** After a fix, read what's different; after a join, the clashes; in a group, nothing reviewed before.
- **A review** is one round, for what's really broken: the rest is a ticket or mended. Try things only in real doubt.
- **As careful as ever** with what could suddenly be loud, the song's file format, and other people's files.
- **Reviewers start on sonnet.** Opus only for those three, or a large core change.
- **Planted faults:** five at most, for what'd go unnoticed or be hard to undo. None for screens, words or simple code.
- **Small finished changes that are waiting share** a branch and check. One that breaks it comes out.

**Getting in.** Every change goes through a pull request. A reviewer merges it, never its builder, and nobody pushes to main.

**Once it's reviewed** and has all its yeses, a change goes straight to the reviewer who merges, with its number and commit, and goes in at once, by itself. epic-lead-1 says who that reviewer is. Changes share a group only when several are waiting. Nobody asks for a turn. The changelog worker needs none of this. That reviewer merges one change or group at a time, like this:
1. Bring the branch up to date with main.
2. Run `./check full` on it, here or [on GitHub](#the-full-check-on-github). If that fails, take out what broke it, for its builder to fix for a later group, and start again from 1. If it only took too long, with every step passing, run it once more alone, and write both runs on the pull request.
3. Check it has the yes it needs.
4. If the check ran on GitHub, see that it passed on exactly the commit you merge. Then `git fetch`, and look whether main moved during the check. A changelog line alone doesn't count. If main moved, start again from 1: GitHub won't refuse the merge for that.
5. `gh pr merge <number> --squash --match-head-commit <the commit you checked>`.

The pull request's title and description become the commit message, so keep them true to what's merging.

### The full check on GitHub
It's for when the Mac is busy: when it's free, run the check there, which takes about 2 minutes, and about 13 on GitHub. A reviewer starts it, once, when the branch is pushed and joined with main. The tester starts the long runs the same way, with `deep` for `full`. Nothing starts by itself.
- **Start:** `gh api -X POST repos/dawai-app/dawai/actions/workflows/checks.yml/dispatches -f ref=<branch> -f 'inputs[level]=full'`
- **Result,** looked up by the commit's full number and never by the branch: `gh api "repos/dawai-app/dawai/actions/runs?head_sha=<commit>" -q '.workflow_runs[] | [.id, .display_title, .status, .conclusion] | @tsv'`. Only `check full`, `completed`, `success` is a pass. `gh run watch` and `gh pr checks` don't work with our key.
- **What it said:** `gh api repos/dawai-app/dawai/actions/runs/<id>/jobs` gives the job's id, and `gh api --allow-escape-sequences repos/dawai-app/dawai/actions/jobs/<job>/logs` its output.
- **Stop:** `gh api -X POST repos/dawai-app/dawai/actions/runs/<id>/cancel`. A newer run for the same branch stops the older one by itself.
- **A first build, when there's no room on the Mac:** a builder starts it on their own pushed branch, with `first-build` for `full`. It compiles everything, goes on past a crate that fails, and shows all errors at once. If it all compiles, it runs the quick checks, without time limits. It's never enough to merge: only `check full` is.
- **When GitHub is down, or the month's free minutes (about 2,000) are used up,** run `./check full` on the Mac. Nobody switches on paying for more.

**A yes** is a comment on the pull request, `Yes: chief-architect <commit>`. It looks only at the few places the pull request names for it under "For the yes": an interface, a rule, a page of the plan. Only the reviewer reads the whole change. It lasts until those places change again. Whoever would need nearly all of it for their yes is the reviewer.
- **Owner:** plan/product.md, architecture.md, agents.md and design/.
- **Chief architect:** the core, plan/core.md, song-format.md, tools.md and node-files.md, `check`, `checks/parts.json`, the limits, `.aaw/`, `.github/`, and every AGENTS.md but those on the app's look. A change to tests alone needs it only if a test goes, checks less, or a limit changes.
- **Designer:** the app's screens. The chief designer: what's shared, and any AGENTS.md on the look.
- **Tester:** Mac sound and the window.

**CHANGELOG.md** is only edited by the changelog worker. Changing that alone needs no tests, review or yes.

**Tickets** are GitHub issues in this repository, and [the board](https://github.com/orgs/dawai-app/projects/1) shows them all.
- Each epic is an issue labelled `epic`, owned by its lead. Its tickets are its sub-issues, which puts them on the board by themselves. Add a ticket with no epic by hand: `gh project item-add 1 --owner dawai-app --url <the ticket>`.
- Put `Closes #<ticket>` in the pull request. Its card then moves to In Progress, and to Done when that merges. GitHub also closes a ticket when the text only says it doesn't close or fix #N.
- Leads can move any card of their epic by hand, and keep the epic's own card true.

**When a rule is wrong** or slows you down, tell your parent which one, what it cost and what you'd do instead. Keep to it until it changes.

**This file stays short:** only what everyone needs. What matters in one folder goes in that folder's AGENTS.md. Read it before you change anything there: the shell won't show it to you. Before you write a test, read checks/AGENTS.md.

**Leave alone:** another app on this Mac uses `~/.dawai`, ports 8787 and 4173, and the folder `dawai-safe-copies`.
