# What GitHub's merge queue does

Tried on 25 December 2026 with changes made for it, for [#998](https://github.com/dawai-app/dawai/issues/998). GitHub's own pages don't say all of this.

- The first change that went in through the queue was #1013. This page was the third.
- **Nothing can be pushed to a branch in the queue,** not while it's tested and not while it waits. GitHub refuses it with "protected branch hook declined", and the test goes on with the commit that was read.
- **It takes 10 to 13 minutes a change.** #1013 went in at 01:00:33 UTC and was in main at 01:12:14. Main is then exactly the commit that was tested, and its message is the pull request's title and description. A changelog line takes half a minute once it's at the front.
- **One that fails** (#1031, on purpose) comes out, and main stays as it was. Our comment says what failed.
- **One that clashes** with a change ahead of it (#1041) is let in without a word. It waits its turn and comes out the moment the other one is merged. It's never tested, and no comment comes. aaw wakes whoever waits, because the pull request now has conflicts with main.
- **One that's taken out by hand** wakes nobody. GitHub's timeline calls the reason `manual`, after a failed check `failed_checks`, and after a clash `merge_conflict`.
- **Switching the rule off empties the queue at once,** also of the change being tested (#1041, off from 02:56:40 to 02:57:40 UTC). It stays open, but nothing on it says that it's out, and nobody is woken. Its test goes on for nothing. Switching the rule on again doesn't bring it back: it has to be put in again.

**With three at a time** ([#1033](https://github.com/dawai-app/dawai/issues/1033), tried with the queue at three from 03:48 to 04:08 UTC, and again from 05:52 to 06:43):

- Each change is tested joined with those ahead of it. So a broken one in front (#1055) made the two good ones behind it (#1056, #1060) fail too, and before its own test was over.
- **GitHub leaves the good ones in.** They show as `UNMERGEABLE` until the broken one is out, and are then tested anew without it, by themselves. That costs each of them a second test.
- A broken one behind good ones (#1057) fails early, but stays in until those ahead of it are in main. Here that was nine minutes.
- Two changes can get into main one second apart, each as exactly the commit that was tested.
- A change's branch in the queue goes when it's merged, out, or tested anew. The one that was being tested when the rule was switched off stayed for good.
- GitHub doesn't wait for the job that writes the comment. A broken change (#1063) was out 30 seconds after its test failed, and the comment came 37 seconds later.
- Changing the number from 1 to 3 needs no other setting. The queue was empty then, so what it does to waiting changes wasn't seen.
- **Three good ones** (#1068, #1079, #1073) were all in main 12 to 13 minutes after going in. One after the other that's about 36.
- **A broken one in the middle** (#1070) held up only those behind it. The one ahead (#1069) got in as if nothing was wrong. But until #1070 was out, 12 minutes, every place that came free was filled with a change joined to it, so four good ones were tested twice. Nobody was wrongly told.
- **A changelog line behind a broken one** (#1074 behind #1071) passes its short test, although the broken change is in it. GitHub held it back for 11 minutes, until #1071 was out, and tested it anew before it got into main.
