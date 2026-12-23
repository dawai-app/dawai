The waiting list now only shows what will sound different when it lands. Closes #478, closes #480.

**Before,** "About to land" and the next 8 bars could list a change nobody would ever hear, such as one an agent had already undone. They also kept a change you had brought back and were hearing already.

**What a person sees now**
- **Undone before it's heard:** neither the change nor its undo is listed. The same goes for an undo that's brought back in time (designer-4).
- **Heard already, or changed by someone since:** it's not listed, although it still lands at its bar.
- **An undo you will hear stays,** and so does a change you'll hear for a while before its undo.
- **What's happened** is the same as before. The change is there at once, undone, with Redo.

**For agents,** `look` leaves out the same changes but keeps the line of an undo, because agents work with those numbers.

**How:** one rule in a file of its own, `crates/stage/src/unheard.rs`, worked out once for the whole list. The window and `look` both use it. The stage also remembers what was cancelled, for as long as something older waits. Nothing changes in when things land or in what you hear. In `app/` only a comment changes. `plan/core.md` has the rule.

**A line too many in rare cases, on purpose.** When dawai can't be sure an undo lands in time, the change stays listed. For example, an agent moves a clip, undoes that, and does both again before either lands. The chief architect chose this, because hiding something you'll hear is worse.

The same goes for an undo that a new signature or tempo comes before. Moments are worked out again then, and the change could come before its undo.

**What I ran, in Docker, at d7828269**
- **Tests of `stage`, `link` and `tools`:** all 246 pass. 29 are new.
- **Clippy** on those three and `dawai`, and the format: they pass.
- **Long random sessions:** 1,500 pass, and so do the two starting numbers that stopped earlier versions (1266 and 223). They now also play a copy on and check that what's hidden changes nothing when it lands: 4,297 changes were hidden, and none was heard. They include the new random edits from #482.
- **The nine starting numbers of #489** stopped on main and run through here, with the two mends below.
- **More than 1,500 haven't run on this commit.** 20,000 come after this, for #489.
- **Speed,** worked out each time the list is sent, usually and at most: 100 edits with an undo each 0.2 and 1.4 ms; 500 of those 1.8 and 4.0 ms; 1,000 with one undo 2.7 and 4.1 ms. Measured at 7890d816; only tests and pages have changed since. The chief architect says that's fast enough.

**Not run yet: the planted faults,** 41 of them. They wait for a place on the Mac, and I'll write the result here.

**Not tried:** the full check (reviewer-93 runs it), anything on the Mac, and the window itself. Its list is checked by what `link` sends it.

**Also in here, so that they need no full check of their own**
- **Two mends of the random sessions, for #489.** Both are only in `crates/stage/tests`, and dawai itself was right. One counted a recording as still waited for after it had loaded. The other took 6 for 6.0 (builder-33's, with a small test). #489 stays open for the 20,000 sessions and one rare gap.
- **#492, unchanged at c85e5533:** one sentence in plan/architecture.md and three small places in AGENTS.md. "Loops are refused" becomes "Loops are refused, unless they go through a Delay." The owner's yes, word for word, is below. The chief architect's yes and reviewer-92's are on #492. No code changes for it yet.

> **Question:** "May a sound in dawai feed back into itself through a short delay, as in a modular synth? Today dawai refuses every loop of cables. That's one of the ideas you set at the start, so changing it is up to you. With this change, a loop is allowed when it goes through a delay module, and still refused otherwise. It opens up plucked strings, metallic tones, dub echoes with your own effects in the loop, and wild feedback. It's a large job in the core, so it comes after the smaller modules. The chief architect, the sound team and I would all say yes."
>
> **Answer, the owner, 23 December 2026:** "Yes, allow it through a delay"

**Yes it needs:** the chief architect's on this commit, and designer-4's.

Built with [aaw](https://github.com/colinhallett/aaw)
