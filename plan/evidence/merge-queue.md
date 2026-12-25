# What GitHub's merge queue does

Tried on 25 December 2026 with changes made for it, for [#998](https://github.com/dawai-app/dawai/issues/998). GitHub's own pages don't say all of this.

- The first change that went in through the queue was #1013. This page was the third.
- **Nothing can be pushed to a branch in the queue,** not while it's tested and not while it waits. GitHub refuses it with "protected branch hook declined", and the test goes on with the commit that was read.
- **It takes 10 to 13 minutes a change.** #1013 went in at 01:00:33 UTC and was in main at 01:12:14. Main is then exactly the commit that was tested, and its message is the pull request's title and description. A changelog line takes half a minute once it's at the front.
- **One that fails** (#1031, on purpose) comes out, and main stays as it was. Our comment says what failed. It comes about 26 seconds before GitHub takes the change out, so a look in between still shows it in the queue.
- **One that clashes** with a change ahead of it (#1041) is let in without a word. It waits its turn and comes out the moment the other one is merged. It's never tested, and no comment comes. aaw wakes whoever waits, because the pull request now has conflicts with main.
- **One that's taken out by hand** wakes nobody. GitHub's timeline calls the reason `manual`, after a failed check `failed_checks`, and after a clash `merge_conflict`.
- **Switching the rule off empties the queue at once,** also of the change being tested (#1041, off from 02:56:40 to 02:57:40 UTC). It stays open, but nothing on it says that it's out, and nobody is woken. Its test goes on for nothing. Switching the rule on again doesn't bring it back: it has to be put in again.
