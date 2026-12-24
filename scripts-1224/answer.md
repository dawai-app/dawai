builder-35: the coordinator's two questions, answered from old results only. Nothing was built. Times are UTC, 23 December.

**In short:** changes mostly wait. Three of the five spent half to three quarters of their time waiting for a place, a turn or somebody else's check. A full check itself takes under 2 minutes.

## 1. Where a change's time goes
Read from commits, comments and epic-lead-1's messages, whose times are to the minute. How I split them is my estimate: allow 5 minutes either way, more where marked. "In a place" is compiling, testing and trials by builder and reviewer, together with what they wrote meanwhile. I can't separate compiling from testing there; my measuring will.

| Change | From, to merged | Whole | Writing, no place needed | In a place | Its own full check | Waiting |
|---|---|---|---|---|---|---|
| #377, waiting list | 06:16 to 08:41 | 145 min | 12 | about 32 | 1.7 | about 99 |
| #404, sound | 07:47 to 08:57 | 70 min | 7 | about 27 | 1.8 | about 34 |
| #408, agents connect (with #420) | 07:46 to 10:01 | 135 min | about 16 | about 13 | 1.6 | about 104 |
| #405, window connects | 07:28 to 09:08 | 100 min | 9 before its first place | not clear | 2 checks, one failed | at least 35 |
| #422, Noise | 06:32 (first commit) to 09:22 | 170 min | not clear | about 8 | 1.7 | most of the rest |

- **#422 is the weakest row:** its builder also finished Kick in that time, so the rest wasn't all idle.
- **#408 waited partly on purpose:** it was put behind #405, and then behind the owner's look.
- **Full checks stop everybody.** From 08:34 to 10:01 there were 12, two of them failed. At about 1.7 minutes each that's some 20 of 87 minutes in which nobody else may build. Getting everyone still comes on top; I guess 1 to 3 minutes each time.
- **What follows:** a faster compile helps mainly because each place is free sooner. For one change alone it saves little.

## 2. Testing only what a change can reach, on paper
Counted over the 33 changes merged from 05:03 to 10:01, without changelog lines.

**a. How many could have skipped something?** It depends on the rule for Cargo files and checks:
- **Careful rule,** where a change to a Cargo file or to `checks/` still tests everything: 15 test everything. The other 18 could all have skipped something. 12 of them could skip the browser check `look`, and the other 6 some or all of the Rust crates.
- **Loose rule,** by crates only: 24 of 33 could skip `look`.
- **Seconds for `look`:** 7 of those 12 have a written time, 23 to 59 s, 39 in the middle. So about 39 s of a check that takes about 100.
- **Seconds for Rust:** unknown. I know which crates could be skipped, not what each costs. The new runner shows it, so I can fill that in after my place. A change in `song` still reaches 6 of 15 crates, `kit` 7, `time` 9, `mac`, `link` and `tools` 2 each.
- **It overlaps with running three programs at once:** once that's in, skipping Rust tests saves fewer seconds. `look` stays the big one.

**b. Would a failed full check have been missed?**
- **#358** failed in `look`. It changed the app, so `look` runs: not missed.
- **#405** failed in rust-reads and tests-in-full, because of its own test files. Not missed, as long as those two always run.
- **#426** failed in a Rust test. At that point it changed only the app, so **this one would have been missed there.** The fault wasn't #426's: it was a shaky test already in main (#433). A full check every ten changes might have found it, or not, since it failed only now and then.

**c. What relies on what:** #319 takes the crates' part from the packages themselves. Two lists are still kept by hand: which outside files a crate reads (checks/parts.json, and rust-reads fails if one is missing), and the `affects` line at the top of each quick check. No check guards the second. The app's side would need one like rust-reads before `look` may be skipped.

**d. What crosses over and needs care**
- crates/link/messages/: read by the app's tests and gallery, and by tests in `link` and `dawai` (window.rs, owner.rs).
- crates/kit/units.json and crates/time/examples.json: read by the app and by their own crates.
- plan/look/: pictures the app's gallery uses. plan/node-files.md: read by `nodes`.
- Test helpers borrowed from another crate: `dawai` uses those of `mac`, `link` and `translator`; `link` and `stage` use `song`'s. The packages say so today, because these crates also depend on each other. A borrowed helper without that would slip through, but rust-reads would notice.
- app/link/records.ts follows a table in crates/song/src/kinds.rs **by hand.** I found no test in the app that reads that file.

**Growth:** rust-test for all crates took 23.8 s at 08:41 and 35.3 s at 10:01. Tests went from 753 to 898, but the Mac may also have been busier. It isn't shown yet which it was.

**My recommendation on question 2,** a judgement and not a measurement: do three programs at once first. Then skip only `look`, by the careful rule, with a check that guards what the app reads. That's most of the gain for little risk. Skipping Rust tests in the full check can wait until we know what it saves.
