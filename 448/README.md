# What #448 needs in the place

Never to be merged. By builder-30. Nothing here has run on `builder-30/look-deep` (d4b6374) yet, and that branch has never been compiled.

Your copy of dawai has to be `/work/dawai`, clean, on the branch of #448. Copy this folder outside of it, such as to `/work/448`, and run one part at a time:

    bash /work/448/go448.sh build      the unit tests of `tools` built, then ./check quick
    bash /work/448/go448.sh full       tests-in-full before and after, in turn, three times each. It switches between main and the branch
    bash /work/448/go448.sh deep       both deep checks with their seed, then one song of each again by its seed
    bash /work/448/go448.sh panic      a planted stop in `look`: both deep checks should fail and say "this song: ..."
    bash /work/448/go448.sh faults     all 113 planted faults, against the short tests
    bash /work/448/go448.sh timing     how long the longest edits take in a large song, for chief-architect-1

- Times, exits and the load are in `/work/out448/steps.txt`, and each step's output is beside it.
- `touch /work/pause` stops it after the step that's running. Never run it under `timeout`: a fault would stay in the code. Look at `git status` after each part.
- It uses 3 jobs. `git merge-base origin/main <branch>` is the "before".

| Faults | How many | Whose |
|---|---|---|
| undo.py (it uses run.py) | 16 | builder-30, for `edit`, `undo`, names |
| plant95.py | 21 | reviewer-95. Number 18 is written again for main at 9f42f8c, and they agreed |
| look37.py | 12 | builder-37, for `look` |
| plant93.py | 64 | reviewer-93, for `look`, names, places, seen |

What gets past: try the long tests on it. If only the long form notices it, name it in the pull request, and give the full check a few more songs or the fault a plain test. What still gets past of reviewer-93's goes on #101, with what an agent would read wrongly, and to reviewer-93. "COMPILE?" and "DID NOT COMPILE" don't count as noticed: that fault needs other words.

timing.rs is put at the end of crates/tools/src/edit/tests.rs for one run and taken out again. It has never been compiled either. Over 10 ms for the 50 steps goes to chief-architect-1 with where the time goes, which it prints.
