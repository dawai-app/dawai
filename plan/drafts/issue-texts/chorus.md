Instruments lead: a chorus, which makes one sound seem like several. With a short time and its feedback up, it's a flanger. A Delay and an LFO can make this too. Here it's one node, wide from left to right.

**The owner's wish, 23 December 2026:** times in beats move smoothly, with no click and no cut, also when the tempo moves. So this doesn't merge if it would prevent that.

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, and the two things this is made from: `crates/nodes/src/all/lfo.rs`, for a movement that keeps its place with `Turning`, and `Line` in `crates/kit/src/sound/line.rs`.

**Done when**
- `chorus`, named "Chorus", takes a sound and gives a sound, in a Notes box or outside one, with these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `time` | Ms, 1 to 30 | 12 | How late the second copy of the sound is, on average. |
| `cycle` | Beats, 0.0625 to 64 | 4 | How long it takes to sway once. |
| `depth` | Percent, 0 to 100 | 50 | How far it sways. At 0 % it stands still. |
| `feedback` | Percent, -90 to 90 | 0 | How much goes round again. It makes the sound ring. With a short time, that's a flanger. |
| `mix` | Percent, 0 to 100 | 50 | How much of the copy is heard, against the sound as it came. |

- About, for `find` and the panel: "Adds a slightly detuned copy that sways, so that one sound is thicker and wider, like several."

**What `run` does**

Once a block, how far back each side reads at the end of it, in samples: `turn` is `turning.turn(io, cycle)`, and the left is `time * (1 + 0.9 * depth / 100 * turn.sin_turn())`. The right is the same with `turn + 0.25`, so the two sides are never in the same place.

At every sample, for each side:
1. **Where it reads:** a straight line from the end of the last block to the end of this one. The distance follows that by at most half a sample for each sample. So nothing clicks, whatever is turned and wherever the song jumps to. A new voice, and a new node, is there at once.
2. **Read before anything goes in:** `line.between(distance - 1.0)`, because the newest in the line is still the sample before. It takes one distance for both sides, so ask twice, and keep the left of one and the right of the other. That's `late`.
3. **Put in:** what came in, plus `late` after the limit, times `feedback / 100`. The limit, on each side: `m = (x.abs() / 4.0).max(1.0)`, then `x * ((2.0 - 1.0 / m) / m)`. Up to 12 dB over full level it changes nothing.
4. **Out:** with `m = mix / 100`, `came * (1 - m)` plus `late * m * √(1 - f * f)`, where `f` is `feedback / 100`. All of it divided by `√((1 - m) * (1 - m) + m * m)`. (A `Wide` has its square root by `.map(f32::sqrt)`.). That keeps it as loud as what came in. With `mix` at 0 it's exactly what came in.

The line needs 30 ms times 1.9, and a few samples more. `clear` clears the line and the `Turning`, and marks the voices as new.

**Its own tests**
- **It sways on the beat:** `mix` at 100, `depth` at 50, `cycle` at 4. A click at beat 1, where it's furthest, comes back on the left after 17.4 ms, and one at beat 3 after 6.6, within 0.2 ms.
- **Wide, and as loud as what came in:** at the starting values the same noise on both sides comes out different on each, and each is within 1.5 dB of how it went in.
- **No click:** a 60 Hz tone at half of full level, while `time`, `depth`, `cycle` and `mix` each go from their lowest to their highest and back. No sample is more than 0.02 from the last.
- **It never runs away:** noise at a quarter of full level for five seconds with `feedback` at 90 and then at -90 stays under 16, and two seconds after the noise it's under a thousandth.

**Must stay true**
- One new file, `crates/nodes/src/all/chorus.rs`. Nothing else is edited but one line of a test: in `crates/dawai/tests/edits.rs`, `a_swap_that_cant_be_says_what_to_do_instead` lists the effects, "compressor, …, filter, gate". Put `chorus` there, in the order of the alphabet. The node uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- List every id, unit, range and starting value in the pull request. Once the owner has a copy of dawai with this in it, they can never change.

**Checks**
- `NODE=chorus cargo test -p nodes --lib -- chorus:: every_node::`, then `./check quick`. The reviewer runs the full check, in its merging turn.
- No planted faults, and no more tests than these: the shared rules do the rest.
- What it costs: `cargo run --release -p nodes --example hear -- chorus`.
- **Something to listen to:** one WAV, with a list in the pull request of what begins at which second: a held saw chord as it came, at the starting values, with `depth` at 100, with `cycle` at 0.5, and as a flanger: `time` 2, `depth` 80, `feedback` 80, `cycle` 8. `git show origin/sounds/noise:crates/nodes/examples/noise_recording.rs` is a program to copy from: `Try` plays one node, and its sound goes into the next. Put yours and the WAV on a branch of their own, `sounds/chorus`, which is never merged. Say plainly that nobody has listened yet.

**If something here turns out wrong,** trust what you measure, say so in the pull request, and tell architect-3 if it changes a setting. If the kit is missing something, don't work around it: tell the instruments lead.

**Needs:** nothing. It has no distance in beats, so it doesn't wait for #430. **Builder:** sonnet.

Checked against main at 5a16033, by reading. Nothing was run. This text is newer than any comment below, and plan/node-files.md wins where they differ.

Part of #2.
