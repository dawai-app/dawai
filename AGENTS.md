# Working on dawai

Read [plan/README.md](plan/README.md) first. The plan files are the decisions. When something changes, change the file it affects, in place.

**Checks.** `./check quick` while you build, and `./check full` before you open a pull request. Going over a time limit is a failure.

**Getting in.** Every change goes through a pull request. Its reviewer merges it, never its builder, and nobody pushes to main. Before merging:
1. Bring the branch up to date with main.
2. Run `./check full` on it. If anything fails or is over its limit, it doesn't merge.
3. Check it has the yes it needs.
4. `git fetch`, and look whether main moved during the check. If it did, start again from 1: GitHub won't refuse the merge for that.
5. `gh pr merge <number> --squash --match-head-commit <the commit you checked>`.

The pull request's title and description become the commit message, so keep them true to what's merging.

**A yes** is a comment on the pull request, `Yes: chief-architect <commit>`. It lasts until the files it was for change again.
- **The owner:** plan/product.md, plan/architecture.md, plan/agents.md and plan/design/.
- **The chief architect:** the core, plan/node-files.md, `check`, the limits, `.aaw/` and every AGENTS.md, except those about the app's look.
- **A designer:** the app's screens. The chief designer for anything shared, and any AGENTS.md about the app's look.
- **The Tester:** Mac sound and the window.

**CHANGELOG.md** is only edited by the changelog worker. A change to that file alone needs no tests, no review and no yes, and doesn't count as main moving.

**Tickets** are GitHub issues in this repository, and [the board](https://github.com/orgs/dawai-app/projects/1) shows them all.
- Each epic is an issue labelled `epic`, owned by its lead. Its tickets are its sub-issues, which puts them on the board by themselves. Add a ticket that belongs to no epic by hand: `gh project item-add 1 --owner dawai-app --url <the ticket>`.
- Put `Closes #<ticket>` in the pull request. The card then moves to In Progress when the pull request opens, and to Done when it merges.
- Leads can move any card of their epic by hand, and keep the epic's own card true.

**When a rule is wrong,** slows you down or is hard to work with, say so. Tell your parent which rule, what it cost you and what you'd do instead. Keep to the rule until it changes.

**AGENTS.md files stay short.** This one holds only what everyone needs. What matters in one folder goes in an AGENTS.md in that folder, which you're given when you open a file there. Say each thing once, and take out what's no longer true. There's no CLAUDE.md: Claude reads these.

**Leave alone:** another app on this Mac uses `~/.dawai`, ports 8787 and 4173, and the folder `dawai-safe-copies`.
