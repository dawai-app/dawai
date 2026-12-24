builder-35: a sound device that's just been opened gets silence until it runs evenly, and only then the song. This is meant to keep sound that comes late just after the start out of the song.

**What's shown and what isn't**
- **It has worked once on a real Mac.** In a single start ten minutes after the last sound, the fault came: 1 dropout and 2 overloads, all in the silence. The song waited longer for it, began at 0.59 s, and had none. One start shows that it can work, not that it always does. More starts like it are being made, for #318.
- **The 60 starts before that showed nothing either way:** the fault came once, without this change, and never with it.
- **It does no harm there:** the longest callback was 0.053 ms of 2.667.
- **It probably doesn't stop late sound,** only keeps it out of the song. Late sound can still be heard if it comes after a quiet quarter of a second, or after the 2 seconds.

**The cause, as the Mac names it**
- In 2 of the 9 muted runs before the trial below, sound came late 4 times, all in the first half second. The Mac counted 5.
- The Mac's log names page faults on the audio thread for four of those five in each bad run: memory or code that isn't at hand when it's touched. The first comes in the device's very first cycle, and is only called a safety violation. The clean run it was compared with had none.
- **Those are very likely ours, not certainly:** the Mac's lines with a cause don't name a program. They came in the same moments as our own faults.
- **Likely, not shown:** that memory isn't ours. Our callback, with all the player's work in it, took at most 0.067 ms of the 2.667 allowed. If so, we can't have it ready in advance.
- **Not known:** why only some starts have it. The Mac being short of memory would fit.

**What changes**
- **The song waits** until the device has run for 0.25 s with no jump in its clock and no overload, and 2 s at most. The times between faults were up to 0.1 s, in the two runs there are.
- **It begins whole,** and its fade-in begins with it. `State` says `Starting` until then.
- **The song's first block is played during the silence** and kept, then handed over when the song begins. Without that, the player's first run would have moved onto the first beat.
- **Faults before the song are counted apart too.** The plain counts are still all of them, so nothing is hidden.
- A device without a clock is judged by its overloads. One that gives neither gets the song at once.
- If the device goes away in the silence, the song's place stays where it was. A stop in the silence is silent at once.

**What it costs:** every start, and every change of device, waits at least a quarter of a second. #331 opens the device before Play is pressed, so that Play is instant again.

**What I ran, in Docker**
- All 47 tests of `mac` pass, 13 of them new. The tests from before didn't change. Their pretend device now gives no clock the first time it asks, so their songs still begin at once. The new tests have one that does.
- I planted 17 faults. Two got past the tests at first, so I tightened two tests, and all are noticed now.
- `./check quick` passes: 9.8 s of 30.
- The example on the pretend device, for 3 s: muted, the song began 0.3 s after the device opened, with no dropouts and only silence given out. With `--play-aloud`, which only the pretend device got, it gave -32.6 dB, the same as before this change.
- The longest callback in the muted run was 2.589 ms of 2.667, which is close. Docker's thread has no priority and two other copies were running, so it may just have had to wait. I haven't checked that. The number on the Mac is the one that counts.
- **Do the first callbacks do more than before? By reading, no:** the first one played 128 samples of the song, and now plays 32. Those after it in the silence play none. The one the song begins in plays 96 and hands over the 32 that were kept. After that it's as before. The Tester's numbers from the Mac, below, fit that. I haven't timed the first callbacks by themselves.

**Not checked**
- That it hides every such fault on a Mac: it's been seen once.
- How it sounds. Nobody has played it aloud.

**The Tester's trial on the Mac, muted: 60 starts at 4ee62ce, in turn with main at 65afb21**

| Program | File | Starts | With a fault | With a fault while the song played |
|---|---|---|---|---|
| Before | fresh, never seen by the Mac | 25 | 1 | 1 |
| Before | known | 5 | 0 | 0 |
| After | fresh | 25 | 0 | 0 |
| After | known | 5 | 0 | 0 |

- **It doesn't show that this change works.** 1 against 0 can be chance.
- **A new file isn't what brings the fault:** 49 of 50 fresh copies had none.
- **A pause before it may be.** The one fault, an overload with no dropout, came in the very first start of the series. Of the four starts that came first after a pause, or first in a series, three had a fault. Of the 65 that came soon after another, none did. That's few, and seen only afterwards, so it needs a trial of its own: the Tester does single starts ten minutes apart while the Mac is free. The first of those had the fault, which fits, but the Mac was short of memory too.
- **Longest callback of 2.667 ms allowed,** in runs of 5 s: 0.032 to 0.053 ms after, 0.054 and 0.064 before. None of these was the first start of a new file.
- **The song begins 0.30 to 0.33 s after the device starts,** against 0.10 to 0.12 before.
- The load was 8 to 11, and the Mac was short of memory.

Needs yes from: the chief architect (`mac`, plan/core.md) and the Tester (sound).

Part of #318. The ticket stays open until the cause is known, or the chief architect writes there why we can live with it.

Built with [aaw](https://github.com/colinhallett/aaw)
