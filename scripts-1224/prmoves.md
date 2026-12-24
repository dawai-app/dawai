**What changes:** `hear` with one note also says how it falls, how its brightness moves, and its pitch. Below that are builder-30's two parts, which this stands on: sound files in 32-bit float, and the measuring of one note.

**To read only this change,** without the parts it's joined with: https://github.com/dawai-app/dawai/compare/8a1c5273...85ec68ee (it also has the one-line mend in keeping.rs that #546 needs beside `finish()`).

## A note in `hear` (for #181)

Under the numbers of a note there are now lines such as these, from a real call (a saw through a filter that an envelope opens in 600 ms):

> Its brightness is 144 Hz as it starts, 250 Hz at its brightest, 565 ms in, and 160 Hz once it settles.
> Its pitch is A2.

- With the same envelope at 10 ms it says "241 Hz as it starts, which is its brightest". So the two are told apart, which player-1 couldn't do before.
- It also says how far a note falls while it's held, and when it's halfway: "it settles 3.5 dB below its loudest, and is halfway there 64 ms in".
- `NoteMeter::held(samples)` says when the note ends, so that "settles" isn't measured as it fades. `Note::falls` is new. Both are in crates/measure/src/note.rs.
- The pitch is spelled the way the song's key does.
- Under some bars, `hear` says that `note` shows how brightness moves.

**What I ran, in Docker, at 85ec68ee,** the group this goes in with (#551's group, #546 and #549 are in it)
- Every test of every crate passed, except 39 that are left for the longer checks. In the first full run 24 failed. One was a new test of mine that expected too much of a very quick fall: I corrected what it expects, by calculation. The other 23 were all in `players`, whose helper program couldn't be found. I had moved my build folder, which is the likely cause: built afresh, all of them pass.
- The Mac part compiles for a Mac (types only, nothing ran there).
- `./check quick` passed: 16.3 of 30 s, 995 tests.
- One real use: an agent's calls to a running dawai. The filter above, a bass (3 cents below G1) and a kick.
- One planted fault: the note's end isn't used. One test noticed it.

**What to know**
- **The kick of our first song has "no clear pitch".** That's right for a pitch that keeps sliding, but an agent that wants to tune a kick gets no help from it.
- When a note rings on, the reply says so first and then "After that it stays about as loud while it's held", which reads as if that came after the ringing. The words are worth a small ticket.

**Not checked:** the full check, a Mac, a recording of a real instrument, and no fresh agent has tried it.

## Files in 32-bit float (for #183, the first of its parts)

`sound-files` can write 32-bit float WAVs beside 24-bit ones: `NewWav::create_as(Format::Float32, path, rate)`. A sound over 0 dB keeps its shape in them, so it can be turned down later. 24-bit holds it at 0 dB, as before, and `finish()` now says how many moments were over.

- `NewWav::create` still writes 24-bit, so what's rendered today doesn't change.
- An infinite value counts as over 0 dB in 24-bit. `measure` takes it as 0.
- 16-bit is still to come, so #183 stays open.

**What I ran:** the crate's tests. For real: one note of the test song, turned up until its peak was 13.98 times full scale, written both ways and read back by a small Python program that shares no code with dawai. Float gave the same length and a peak of 13.982. 24-bit gave a peak of 1.000 and said that 29,865 moments were over 0 dB.

## Pitch and brightness of one note (#118)

`measure::NoteMeter` takes the sound of one note and gives its pitch, as the nearest note and the cents from it, and its brightness: as it starts, at its brightest, when that is, and once it settles.

- **No guesses:** noise, hats, chords and pitches that keep sliding give no pitch.
- **When it's brightest** is the first moment within 2 % of the top. So for a filter that opens and stays open, it says when it's open.
- New tests hold the edges of the balance bands, the limit at 20 Hz, and hits wherever they fall.

**Player-1's case,** a saw at A2 through a filter that an envelope opens by 4 octaves, rendered by the real program:

| Attack | Then | Starts | Brightest | At | Settles |
|---|---|---|---|---|---|
| 10 ms | closes | 255 Hz | 255 Hz | 0.02 s | 125 Hz |
| 150 ms | closes | 142 Hz | 264 Hz | 0.15 s | 125 Hz |
| 600 ms | closes | 129 Hz | 266 Hz | 0.58 s | 125 Hz |
| 600 ms | stays open | 129 Hz | 270 Hz | 0.59 s | 270 Hz |

The pitch was A2 within 1 cent in each.

**What the first run showed, now mended:**
- Two plain tones a whole tone apart got the pitch between them. Now they get none, unless they're less than about 10 Hz apart, such as C2 and D2, which sound like one tone that swells. That limit is written beside `pitch`, and that one pair is left out of the test.
- Faint hiss behind a note's last milliseconds counted as its brightest moment. Now only what's within 30 dB of the loudest counts.

**Limits:** brightness is measured over 43 ms, so attacks under about 40 ms can't be told apart. A vibrato of a whole semitone each way gives no pitch; 30 cents does.

I also ran 34 awkward made-up notes (kicks, bells, FM, detuned saws, hiss, glides, short notes) and read the answers.

**Not checked:** a recording of a real instrument, and the full check.

For #183
Closes #118
For #181

**Yes needed:** the chief architect's, for `held`, `falls` and builder-30's parts, and epic-lead-6's for the lines in `skills/`.

Built with [aaw](https://github.com/colinhallett/aaw)
