# Measuring

## One hit that an agent added

`gcc -O2 -o hit hit.c -lm`, then `./hit <after.wav> <before.wav> <from> <to>`, in seconds. It takes the song before away from the song after, and says how loud the hit is, how long it rings, how much of it is below 60 Hz, and where it's strongest. Tried on made-up sounds with known answers: 45 Hz for 3 s, 47 Hz for 370 ms, one with half of it at 500 Hz, no hit at all, and one that's cut off. It gave the right answer for each.

The hit has to be alone from <from> to <to>. If the agent's hits overlap, first make a copy of its song with one of them.

## One thing changed at a time

`./variants <dawai.tar.gz> <song> <log> <changes.json> <new folder>` makes the agent's calls again, then each of our changes by itself, with a render of each, and at the end undoes everything the agent did.

## How bright, over time

`python3 -I bright.py <after.wav> <before.wav> <from> <to> [ms in a row]` gives loudness and brightness for each moment. Tried on a tone that rises from 200 Hz to 3.2 kHz, alone and on top of another sound: right to within 2 Hz.

## First song

Only for First song (#380), at 126 beats a minute, and not part of dawai. `gcc -O2 -o parts parts.c -lm`, then `./parts <file.wav>`, and the same for `details.c`.

**The file's name decides which form it's measured as:** a name that starts with `n` is the long song, and any other is the 16 bars.

- `parts`: loudness, peak, bands and width of each part, and the loudness of every bar
- `details`: gaps under -60 dB, the highest peaks, the clap without the kick, the chord stabs and the bass notes

**Added for the second round:** `lufs.py` (how loud a song is), `bell.py` (a bell's traits) and `ticks.py` (separate ticks). Each says at its top how it's used. They print numbers and no verdict.
