Instruments lead: some loops for sale say in the file how many beats long they are, in a part called `acid`. dawai's reader takes that along, so that such a loop fits without anybody guessing.

**The other half of this ticket is in #486 now:** the note, from `smpl` and `INST`. #486 doesn't need what's left here, and until it's there an agent gives the beats itself, or they come from the file's name.

**Read first:** crates/sound-files/src/reading.rs and reading/boxes.rs. Loop points are read there already, from the same places in the file.

**Done when** `SoundFile` has these two, each empty when the file doesn't say. `root` comes with #486:

| Field | What it is | Where it comes from |
|---|---|---|
| `root` | The note it plays at its own speed, as a song has it: 60 is C4, and 60.5 is half a semitone higher | New here: `acid` in a WAV, if that says it has one |
| `beats` | How many beats long the whole recording is | WAV: `acid`, unless that says it's a single hit |

- If `smpl` and `acid` give different notes, `acid` wins only if it says that its note was set.
- A number that makes no sense (a note above 127, no beats at all, more than 1,000,000 of them) counts as not said. It never makes a file unreadable.
- **`acid` isn't an official part of WAV.** Many loops for sale have it. Find a description of it, or a real file that's free to use, before writing the code, and link it in the pull request. If you can't be sure of its layout, leave `acid` out and say so: a missing number does no harm, a wrong one does.

**Not here:** guessing. A pitch that's worked out from the sound is often an octave off, and a wrong number of beats is worse than none.

**Its own tests**
- Files made in the test, as those for loop points are: each field there, each missing, and each with nonsense in it.
- An unusual order of the parts in the file, and one that's cut short in the middle of `acid`: the sound is still read.

**Must stay true**
- How a file is read doesn't change: the same sound, start and length, to the frame (plan/core.md).
- Outside `crates/sound-files` only #486's piece that brings a file in changes: it takes `beats` from the file before the name.

**Checks that prove it:** `./check quick`. No planted faults. If you have a real loop with `acid`, say what it gave.

**Fits beside** #225, saying in plain words why a file can't be read. It's the same crate, so one builder can do both, in two pull requests.

**Needs:** #486's first pull request, which brings `root`. Then `beats` goes from the file into the sample as well, before the one from its name.

Checked against main at 377f8b8d, by reading.

Part of #2.
