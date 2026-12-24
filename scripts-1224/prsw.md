The tests for how a sound moves take 1.7 s instead of 2.9 s, run alone, once each. `./check quick` had taken about 32 s of the 30 it may, beside other builds, and these were among the slowest.

**What changes:** only how the tests make their saw, in `crates/measure/tests/swings.rs`. Each harmonic's sine now comes from the two before it, instead of being worked out from nothing. It's the same sound, up to rounding. Harmonics that were left out before, 80 dB down, are now in it too. No test is shorter or gone, and no limit changed.

**Also in it:** one sentence in AGENTS.md, in the chief architect's own words from the comment below: a change to tests alone needs their yes only if a test goes, checks less, or a limit changes.

**Ran:** all 14 of these tests pass, joined with main at 43bae281, and clippy has nothing to say.

**Not run:** `./check quick`, so what it saves there isn't known. It probably isn't enough by itself: dawai's launch tests were named as slow too.

**For the yes,** chief-architect: `saw`, and that sentence. Their yes at 39b1ab25 covers both.

Built with [aaw](https://github.com/colinhallett/aaw)
