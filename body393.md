Part of #97, which stays open for its last part.

> **Not ready to merge.** The mends in part 1 since de1bb39, and all of part 2, haven't been compiled or run yet. The numbers below that come from de1bb39 say so.

**Why:** so far, a change was only heard after pause and Play. Now it's heard while the song plays, with no gap or click.

**Two parts, to be read apart**
1. **The engine takes another plan while it plays:** up to and including 4ef25c4.
2. **dawai hands each change to it as it lands:** from 4aec437 on.

**Part 1**
- Whatever is in both plans goes on as it was: held notes, echoes, LFOs. Numbers slide, cables fade in 5 ms.
- A note that's been deleted or moved fades in 5 ms, also if only its tail still rings. One that's only longer or shorter ends where it's now written to.
- A Notes box with another patch rings on until its notes are over, and new notes get the new one.
- A plan that comes late still plays the note on the bar if it's at most 50 ms late, on top of what the nodes delay. No note is struck twice.
- A new tempo can come anywhere, also right where a loop goes round.
- plan/core.md says each of these in full.

**Part 2**
- Every change that lands while the song plays becomes a plan. When they come fast, as when a knob is dragged, only the newest is kept, so they never queue up.
- "Not heard yet" only shows if the player refused a change.
- **A stopgap:** a new tempo starts another player from the same place. That cuts what rings, and some 20 ms are heard twice. The last part of #97 takes it out, and nothing that moves the tempo from the window or `cue` goes in before that.
- **Not exact yet:** a change is heard a little after its moment, by what the sound device has asked for ahead and what the nodes delay. My estimate is 20 to 40 ms with First song, not measured on a device yet.

**What was run on part 1 at de1bb39**
- All of the engine's tests, 4,000 random sessions, and 19 planted faults, all noticed.
- reviewer-92's trials, which found the three faults that are mended since.
- In turns with main, on a Mac that was nearly still, two runs each: 30 tracks cost about 4 % more than on main, 100 tracks under 1 % more. The block that takes over with 200 tracks costs 0.11 to 0.18 ms more than an ordinary one (limit 0.17), 0.51 ms in all at most, and a block lasts 0.667 ms. Making a plan ready takes 2.1 to 2.4 ms.

**Still to come here:** the tests of both parts, reviewer-92's trials on the mends, the speed of part 1 by itself, `./check quick`, and a muted run on the Mac.

Built with [aaw](https://github.com/colinhallett/aaw)
