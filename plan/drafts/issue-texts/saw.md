Instruments lead: the saw can play several copies of itself, slightly apart, for thick chords and wide leads. Two of eight fresh agents looked for this and didn't find it.

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, and the node this changes: `crates/nodes/src/all/saw.rs`. `Saw` itself, in `crates/kit/src/sound/saw.rs`, stays as it is: each copy is one of those.

**Done when**
- `saw` has three more settings, below `tune` and `level`:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `copies` | Count, 1 to 7 | 1 | How many saws play at once, slightly apart, for a thicker sound. It's also called unison, or a supersaw. Together they're about as loud as one. |
| `detune` | Semitones, 0 to 1 | 0.2 | How far apart the copies are in pitch: the outermost are this far below and above the note. It needs 2 copies or more. |
| `spread` | Percent, 0 to 100 | 70 | How far the copies go to the left and right. At 0 % they're all in the middle. It needs 2 copies or more. With just 2, the further apart they go, the less they wobble against each other. |

- Its own line: "A bright, buzzing tone at the pitch of the note. With several copies it's thick and wide."
- `test_with: { copies: 3 }`, because the other two do nothing with one copy.
- None of the three is `fast`, so take their values with `.end()`, once a block.

**How the copies lie,** for copy `k` of `n`, counted from 0:
1. **Its place,** from -1 to 1: `place = 2 * k / (n - 1) - 1`, and 0 if `n` is 1.
2. **Its pitch:** `place * (0.4 + 0.6 * place.abs()) * detune`, in semitones above the note. The bend puts the inner ones closer together. Evenly spaced copies all beat at the same speed, and that sounds like a machine.
3. **Its side:** with `j` the smaller of `k` and `n - 1 - k`, `side = place * spread / 100`, turned around when `j` is odd. So the high ones aren't all on the right.
4. **How loud:** left `((1 - side) / n)` and right `((1 + side) / n)`, the square root of each: `.map(f32::sqrt)`. That's as loud on each side as one saw, whatever `n` and `spread` are.

`n` can be different for each voice, so work these out for each voice.

**Why `spread` starts at 70 and not at 100** (changed on 24 December, after the third round of tries): two copies only beat against each other where both are heard. At 100 % each side has one of the two, and the beating is gone. From 3 copies on it stays, however wide they are.

**One more text, in `crates/nodes/src/all/width.rs`,** as a commit of its own. Width's own line now ends: "To make that wide, take two sources and send one left and the other right, each through a Level of its own. The further apart, the less the two wobble against each other." The rest of it stays.

**What `run` does**
- **When a voice is new:** copy 0 begins at `io.note.luck`, as now. Copy `k` begins at `io.random_at(v, k)`, times 0.5 plus 0.5. So they don't begin together as one loud click, and the same song always sounds the same. All seven begin, also those that aren't heard yet. A new voice has its loudness from step 4 at once.
- **Once a block:** the four steps above. The pitch becomes a number to multiply `hz` by, `(semitones / 12.0).pow2()`, which stays the same for the whole block. So `to_hz` is still worked out only once for each sample.
- **The loudness of a copy,** left and right, goes to its new value in a straight line, by at most `BLOCK` divided by `rate.samples(5.0)` in one block. A copy that's no longer one of the `n` goes to 0. So nothing clicks when `copies` or `spread` is turned. In the block it arrives in, set it to exactly that value.
- **A copy that's silent in every voice, and stays so in this block, isn't run.** So one copy costs what it does now.

**Its own tests.** The three that are there set `copies` to 1 and otherwise stay as they are. Three more:
- **One copy is the saw as it was:** at 1, with `detune` at 1 and `spread` at 100, every sample is the same as from the kit's `Saw` by itself, begun at 0.5 and multiplied by the level. Every song with a saw in it relies on this.
- **Apart in pitch and from left to right:** with 2 copies, `detune` at 0.5 and `spread` at 100, note 69 gives 427.5 Hz on the left and 452.9 Hz on the right, each within 1 Hz.
- **As loud as one:** 7 copies at the starting values, note 57 for 4 seconds, are within 1.5 dB of one copy on each side.

**What I worked out beforehand,** with a small sum of plain saws, not with dawai: over two seconds, 2, 3 and 7 copies came to within 0.5 dB of one saw at 220 Hz, and to within 1.7 dB at 55. Within that they get louder and quieter by up to 5 dB, which is the beating that makes it sound alive. The highest peak was 2.2 times that of one saw, and it can never be more than 2.7 times. So nothing here can suddenly be loud, and it needs no limit of its own.

**Must stay true**
- Only `crates/nodes/src/all/saw.rs` changes, Width's own line, and tests that have the saw's own line or its list of settings in them, such as `a_node_by_its_id_or_its_name` in `crates/tools/src/find.rs`. The node uses only the kit.
- **Songs made before sound the same,** the first song too. The owner has a copy of dawai with this saw in it, so `tune` and `level` keep their ids, ranges and starting values.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- List the three new ids, units, ranges and starting values in the pull request. Once the owner has a copy of dawai with them in it, they can never change.

**Checks**
- `NODE=saw cargo test -p nodes --lib -- saw:: every_node::`, then `./check quick`. The reviewer runs the full check, in its merging turn.
- No planted faults, and no more tests than these: the shared rules do the rest.
- What it costs, before and after: `cargo run --release -p nodes --example hear -- saw copies=1`, and `copies=7`. One copy should cost about what it did. Say both in the pull request.
- **Something to listen to:** one WAV, with a list in the pull request of what begins at which second: a held chord with 1, 2, 3 and 7 copies, then 7 with `detune` at 0.05 and at 1, and 7 with `spread` at 0 and at 100. `git show origin/sounds/noise:crates/nodes/examples/noise_recording.rs` is a program to copy from. Put yours and the WAV on a branch of their own, `sounds/saw`, which is never merged. Say plainly that nobody has listened yet.

**If something here turns out wrong,** trust what you measure, say so in the pull request, and tell architect-3 if it changes a setting. If the kit is missing something, don't work around it: tell the instruments lead.

**Needs:** #589, which changes the help of `tune` in the same file. **Builder:** sonnet.

Checked against main at e48b1c0c, by reading. Nothing of dawai was run. This text is newer than any comment below, and plan/node-files.md wins where they differ.

Part of #2.
