# Working on dawai

Read [plan/README.md](plan/README.md) first. The plan files are the decisions. When something changes, change the file it affects, in place.

**Checks.** `./check quick` while you build, and `./check full` before you open a pull request. A check is any executable file in `checks/quick`, `checks/full` or `checks/deep`; adding a file adds a check. Each level has a time limit in `checks/limits.json`, and going over it is a failure.

**Getting in.** Every change goes through a pull request. Its reviewer merges it, never its builder, and nobody pushes to main. Before merging:
1. Bring the branch up to date with main.
2. Run `./check full` on it. If anything fails or is over its limit, it doesn't merge.
3. Check it has the yes it needs.
4. `gh pr merge <number> --squash --match-head-commit <the commit you checked>`. If main moved during the check, start again from 1.

The pull request's title and description become the commit message, so keep them true to what's merging.

**A yes** is a comment on the pull request, `Yes: chief-architect <commit>`. It lasts until the files it was for change again.
- **The owner:** plan/product.md, plan/architecture.md, plan/agents.md and plan/design/.
- **The chief architect:** the core, plan/node-files.md, `check`, the limits and `.aaw/`.
- **A designer:** the app's screens. The chief designer for anything shared.
- **The Tester:** Mac sound and the window.

**CHANGELOG.md** is only edited by the changelog worker. A change to that file alone needs no tests, no review and no yes, and doesn't count as main moving.

**Tickets** are GitHub issues in this repository.

**Leave alone:** another app on this Mac uses `~/.dawai`, ports 8787 and 4173, and the folder `dawai-safe-copies`.
