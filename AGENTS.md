# Working on dawai

Read [plan/README.md](plan/README.md) first. The plan files are the decisions: when something changes, change them in place.

**Checks.** Going over a time limit is a failure.
- **The builder** runs `./check quick` until it passes, uses the change once for real, and then opens the pull request.
- **The reviewer** runs `./check full` before merging, and again only if main moves meanwhile.
- **The builder runs the full check first only if** the change touches `check` itself, or something that only the full check tries, such as a step in `checks/full`.

**Getting in.** Every change goes through a pull request. Its reviewer merges it, never its builder, and nobody pushes to main.

**Before merging,** ask the coordinator for the merging turn, once the review is done, the yes is there, and only these steps are left. Merges go one at a time, so give the turn back when it's merged or can't be. The changelog worker doesn't need it.
1. Bring the branch up to date with main.
2. Run `./check full` on it. If that fails, it doesn't merge: give the turn back at once, and the builder fixes it outside the turn.
3. Check it has the yes it needs.
4. `git fetch`, and look whether main moved during the check. If it did, start again from 1: GitHub won't refuse the merge for that.
5. `gh pr merge <number> --squash --match-head-commit <the commit you checked>`.

The pull request's title and description become the commit message, so keep them true to what's merging.

**A yes** is a comment on the pull request, `Yes: chief-architect <commit>`. It lasts until the files it was for change again.
- **The owner:** plan/product.md, plan/architecture.md, plan/agents.md and plan/design/.
- **The chief architect:** the core, plan/core.md, plan/song-format.md, plan/tools.md, plan/node-files.md, `check`, `checks/parts.json`, the limits, `.aaw/` and every AGENTS.md, except those about the app's look.
- **A designer:** the app's screens. The chief designer for anything shared, and any AGENTS.md about the app's look.
- **The Tester:** Mac sound and the window.

**CHANGELOG.md** is only edited by the changelog worker. Changing that alone needs no tests, review or yes, and doesn't count as main moving.

**Tickets** are GitHub issues in this repository, and [the board](https://github.com/orgs/dawai-app/projects/1) shows them all.
- Each epic is an issue labelled `epic`, owned by its lead. Its tickets are its sub-issues, which puts them on the board by themselves. Add a ticket with no epic by hand: `gh project item-add 1 --owner dawai-app --url <the ticket>`.
- Put `Closes #<ticket>` in the pull request. Its card then moves to In Progress, and to Done when that merges.
- Leads can move any card of their epic by hand, and keep the epic's own card true.

**When a rule is wrong** or slows you down, tell your parent which one, what it cost and what you'd do instead. Keep to it until it changes.

**This file stays short:** only what everyone needs. What matters in one folder goes in that folder's AGENTS.md. Read it before you change anything there: the shell won't show it to you. Before you write a test, read checks/AGENTS.md.

**Leave alone:** another app on this Mac uses `~/.dawai`, ports 8787 and 4173, and the folder `dawai-safe-copies`.
