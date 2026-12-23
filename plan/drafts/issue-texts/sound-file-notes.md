Instruments lead: some sound files say which note they were recorded at and how many beats long they are. dawai's reader takes that along, so that a loop fits and a recorded note plays in tune without anybody guessing. It's the first piece of importing (18 in the list on #2), and it needs nothing else.

**Read first:** crates/sound-files/src/reading.rs and reading/boxes.rs. Loop points are read there already, from the same places in the file.

**Done when** `SoundFile` has two more fields, each empty when the file doesn't say:

| Field | What it is | Where it comes from |
|---|---|---|
| `root` | The note it plays at its own speed, as a song has it: 60 is C4, and 60.5 is half a semitone higher | WAV: `smpl` (the note, and the part of a semitone above it), or `acid` if that says it has one. AIFF: the base note in `INST`, with its detune in cents |
| `beats` | How many beats long the whole recording is | WAV: `acid`, unless that says it's a single hit |

- **A note of 0 in `smpl` or `INST` counts as not said.** Many programs leave it at 0 without meaning it.
- If `smpl` and `acid` give different notes, `acid` wins only if it says that its note was set.
- A number that makes no sense (a note above 127, no beats at all, more than 1,000,000 of them) counts as not said. It never makes a file unreadable.
- **`acid` isn't an official part of WAV.** Many loops for sale have it. Find a description of it, or a real file that's free to use, before writing the code, and link it in the pull request. If you can't be sure of its layout, leave `acid` out and say so: a missing number does no harm, a wrong one does.

**Not here:** guessing. A pitch that's worked out from the sound is often an octave off, and a wrong number of beats is worse than none.

**Its own tests**
- Files made in the test, as those for loop points are: each field there, each missing, and each with nonsense in it.
- `root` and loop points from the same `smpl`.
- An unusual order of the parts in the file, and one that's cut short in the middle of `acid`: the sound is still read.

**Must stay true**
- How a file is read doesn't change: the same sound, start and length, to the frame (plan/core.md).
- Nothing outside `crates/sound-files` changes, except where something makes a `SoundFile` by hand.

**Checks that prove it:** `cargo test -p sound-files`. Break each reading once, see its test fail, and say in the pull request what you broke. If you have a real loop with `acid`, say what it gave.

**Fits beside** #225, saying in plain words why a file can't be read. It's the same crate, so one builder can do both, in two pull requests.

**Needs:** nothing.

Checked against main at 6aaa0a6, by reading.

Part of #2.
