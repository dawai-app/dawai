Instruments lead: an LFO that runs at its own speed, for vibrato, tremolo and slow drifting. The one in main counts in beats, so its speed changes with the song's tempo.

**Done when**
- `free_lfo`, called Free LFO, gives a control, with `shape` (Sine, Triangle, Saw, Square, starting at Sine), `speed` (Hz, 0.01 to 50, starting at 5), `start` (percent, 0) and `depth` (percent, 100). `shape`, `start` and `depth` mean what they mean on `lfo`.
- In a Notes box it starts again with each note. Outside one it starts again when the song starts or jumps, so playing from the same place always gives the same.
- Its help says to use `lfo` for movement in time with the song, and `lfo`'s own help stays as it is.

**Its own tests**
- `speed` is right at 60 and at 180 bpm, and at 96,000 samples a second.
- After ten minutes at 5 Hz it's still in its place, within a hundredth of a cycle.
- Changing `speed` doesn't make it jump.

**Must stay true**
- One file in `crates/nodes/src/all/`, and nothing else edited. It uses only the kit.
- `run` reserves no memory and waits for nothing.
- Starting values are chosen with care: once it's in main, neither they nor its ids can change. List every id, unit, range and starting value in the pull request, as #264 did.
- `./check full` stays within its limit.

**Rough approach:** start from lfo.rs. It keeps its own place in the cycle for each voice, in 64-bit numbers, and adds `speed` to it once a block. plan/node-files.md says never to add up beats: this adds up seconds, and there's no beat for it to drift from. Start again on `io.jumped`, and in `clear`.

**Checks that prove it:** the shared rules in `every_node.rs`, plus the tests above. Break the node once in each way they guard against, see them fail, and say in the pull request what you broke. Also say what it costs to run.

**Needs:** nothing.

Checked against main at cfbbcbd. plan/node-files.md wins where they differ.

Part of #2.
