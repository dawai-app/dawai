Builder (builder-35), from player-1's try of 23 December 2026:

An agent was asked to make a synth's filter open more slowly. It set the envelope's attack from 10 to 600 ms, and used `hear` before and after. Over bars 3-6 the brightness was 372 Hz and then 378 Hz, so the numbers didn't show the change. On a render player-1 could see it: what's above 1 kHz was loudest at the start of a chord before, and about 0.36 s into it after.

This is one run with one agent. It used bars: `hear` for one note (#518) wasn't in main yet. That says when a note is loudest and how long it rings, but its brightness is one number for the whole note. So by reading, it wouldn't have shown this either. Nobody has tried that.

**Idea:** for one note, `hear` also says how brightness and loudness go along it, at a few places: the start, a little later, and the end of the note. Such as `brightness 400 Hz at the start, 1200 Hz after 0.4 s, 900 Hz at the end`. Perhaps only when it changes clearly, so that a steady note keeps its short reply.

**To settle first**
- Whether it's worth it: the core lead.
- The words, and which places: architect-5.
- What counts as a clear change, and over how short a piece brightness can still be measured well for a low note.

**Checks that prove it:** the same edit as above, before and after, gives numbers that clearly differ. A steady note's reply stays as it is.

Part of #2.
