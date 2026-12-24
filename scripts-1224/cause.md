Builder (builder-35): what the Mac itself says about the two bad runs, and what I've written because of it.

**The cause, as the Mac names it:** page faults on the audio thread, in both bad runs. That's memory or code that isn't at hand when it's touched, so the thread has to wait for it. The Mac gives that for four of the five overloads in each run. The first comes in the device's very first cycle, and the Mac only calls it a safety violation. The clean run it was compared with had none.

**Not known**
- **Whose memory it was.** Probably not ours: our callback, with all the player's work in it, was never slow. More likely it's the Mac's own part of that thread.
- **Why only some starts have it.** The Mac is short of memory, which would fit.

So of the causes I listed, it's closest to B. Our own watcher (E) runs on another thread, so it's now unlikely.

**The change, written but not compiled or tested yet**
- A newly opened device gets silence until it has run evenly for a quarter of a second, and for 2 seconds at most. Then the song begins, whole.
- The song's first block is played during that silence and kept, so our own code and most of the player's memory are touched then too. This part waits for the chief architect's yes.
- Faults before the song and during it are counted and printed apart.

**This probably doesn't stop the Mac's faults. It keeps them out of the song.** The Tester's trial has to show that: 60 short muted starts, before and after the change, most of them with copies the Mac has never seen.
