Instruments lead: a control that gives a random value and keeps it until it's time for the next one. An agent that built a broken radio wrote every dropout by hand, because dawai has nothing irregular that can move a setting. It's also sample and hold: turn the random part off, and it takes and keeps whatever moves it. With a long slide it drifts and never repeats.

It's one of the basic parts on [the page](https://github.com/dawai-app/dawai/issues/2#issuecomment-8009721524), where it was called Hold. botgod has agreed to the page.

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, and the three nodes this one is made from:
- `crates/nodes/src/all/envelope.rs`: a control that's right at every sample, with a `depth`.
- `crates/nodes/src/all/stutter.rs`: how to find the exact sample a beat falls on, without adding up beats (`near`, `slices` and `settled`).
- `crates/nodes/src/all/free_lfo.rs`: a speed of its own in Hz, which starts again at a jump.

**Done when**
- `random`, named "Random", takes a trigger, gives `Control(fast)`, and has these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `when` | Choice: Beat, Pace, Note, Hit | Beat | When it takes a new value: on the beat, at a pace of its own, once for each note in a Notes box, or on each hit of its trigger. |
| `every` | Beats, 0.0625 to 64 | 1 | With Beat: how many beats each value lasts. |
| `pace` | Hz, 0.01 to 50 | 2 | With Pace: how many new values a second, whatever the song's tempo. |
| `uneven` | Percent, 0 to 100 | 0 | With Pace: how irregular it is. At 0 % it's steady, and at 100 % the gaps are of every length. |
| `threshold` | Db, -60 to 0 | -30 | With Hit: how loud its trigger must be to count. |
| `random` | Percent, 0 to 100 | 100 | How far each value can be from the last. At 0 % it only takes and keeps value. |
| `value` | Percent, -100 to 100, `fast` | 0 | The middle of the random values. Move it, and that's what it takes and keeps. |
| `slide` | Ms, 0.1 to 10000 | 0.1 | How long it takes to get to each new value. A long one drifts. |
| `depth` | Percent, 0 to 100 | 100 | How much of the movement comes through. |

- About, for `find` and the panel: "Random values, kept until the next beat, note or hit, or at an uneven pace of their own: for steps, drift and irregular faults. Also sample and hold: turn random to 0 % and move value."
- **With nothing connected it's random.** That's the one thing most people want it for, so it needs no other node.
- **The same song gives the same values,** each time from the same start, played or rendered. With Beat, a beat has its own value, wherever the song is started from and at any sample rate. So bars rendered or heard by themselves are as they are in the whole song.
- Two of these on one track differ from each other, and so do two notes in a Notes box.

**What `run` does, at every sample, for each voice**
1. **Is it time?** Always at its very first sample. `clear` marks the voices, and `new` marks all. Also when `io.jumped` says so. Then, by `when`:
   - **Beat:** `((beat + each * (i + 0.5)) / every).floor()`, with `beat` and `each` from `io.age`, in `f64`. When that isn't what it was at the sample before, it's time. The half makes it fall on the nearest sample. Keep that number. While `every` is on its way to another value, keep the number up to date but take nothing, or it takes many on the way: that's what stutter.rs has `settled` for.
   - **Pace:** `left`, how much of a gap is still to go, in `f64`. Each sample takes off `pace / rate`. At 0 it's time, and the next gap is added to what's left, so nothing is lost. A gap is `1 - u + u * g`, where `u` is `uneven / 100`, and `g` is minus the natural logarithm of a random number above 0 and up to 1, and at most 5. That's how clicks from something broken fall: many short gaps and a few long ones, and on average as many as `pace` says. The first gap begins at the first sample and at a jump.
   - **Note:** only the first sample. Outside a Notes box that's once, and the help says it's for a box.
   - **Hit:** the trigger's `loudest()` is above `threshold`, and it has been under it for 20 ms before this. So one long sound is one hit, and a low note's own wave doesn't count again and again. A trigger that's loud from the first sample is a hit there.
2. **Take it:** `value.at(i) / 100 + r * random / 100`, kept from -1 to 1. Where `r` comes from depends on `when`:
   - **Beat:** `io.random_at(v, number)`, with the number from step 1. It belongs to that beat, whatever the start.
   - **Note:** `io.random_at(v, 0)`.
   - **Pace and Hit:** `io.random_for(v)`, because these count their own time.
3. **Go there:** at a first sample or a jump, be there at once. Otherwise in a straight line that takes `slide`: the distance divided by `rate.samples(slide)`, that many times, and then exactly there. A new value on the way starts a new line from where it is.
4. `io.controls[i] = now * depth / 100`.

Changing `when` while it plays takes nothing by itself. Keep all four counts going, whichever is chosen.

`test_with: { every: 0.315 }`. The shared rules check that a `fast` setting is used at every sample. `value` is used only now and then, so the beat has to fall in both halves of a block of 32. At 120 beats a minute, 0.315 beats are 7,560 samples, and it does.

**Its own tests**
- **Beat:** with `random` at 0 and `value` moved by a slow ramp, it stays the same from beat to beat, and is what `value` was at the beat's own sample. At 90 beats a minute and at 96,000 samples a second too.
- **Pace:** at 10 Hz and `uneven` 0, a new value every 100 ms, to the sample. At `uneven` 100, between 8 and 12 a second over a minute, with the shortest gap under 20 ms and the longest over 250. At 96,000 the same.
- **Hit:** one long tone at 60 Hz on its trigger is one hit. Two short ones 100 ms apart are two, each at the sample where it passes `threshold`.
- **Note:** a note keeps one value for as long as it lasts, and two notes have different ones.
- **Random:** over 1,000 values, the average is within 0.06 of 0, some are over 0.9 and some under -0.9, and no two that follow each other are the same.
- Playing it twice gives the same. With `when` at Beat, starting the song from another beat gives the values that belong to those beats. Start it in the middle of a block of 32 too.
- `slide` at 100 ms: halfway after 50, and exactly there after 100.
- Turning `every` from 4 to 0.5 while it plays takes no more than one new value before the next beat that's due.
- After a minute it still falls on the beat's own sample.

The long ones, a minute or 1,000 values, go in longer twins as checks/AGENTS.md says.

**Must stay true**
- One new file in `crates/nodes/src/all/`. Nothing else is edited but one line of a test, which lists everything that can be added: the answer to `reverb` in `crates/dawai/tests/edits.rs`. Put the new id there under Controls, in the order of the alphabet. The node uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own. `left` counts seconds, as free_lfo.rs does, and never beats.
- **A moving tempo doesn't make it slip:** with Beat it goes by the beat it's told, never by counting samples. It never looks back in time, so it doesn't need #430.
- Nothing random but `io.random_at` and `io.random_for`, or the same song would sound different each time.
- Starting values and ids are chosen with care: once dawai can save songs (#326), they can never change, and nor can the names of the choices or their order. List them all in the pull request, as #264 did.

**Checks that prove it**
- `NODE=random cargo test -p nodes --lib -- random:: every_node::`, then `./check quick`. The reviewer runs the full check, in its merging turn.
- Break the node and see its tests fail: leave out the 20 ms, put the same gap everywhere at `uneven` 100, and count the beat from the block's start only. Say in the pull request what you broke.
- What it costs to run: `cargo run --release -p nodes --example hear -- random`.
- **Once in dawai itself, through an agent's tools: irregular dropouts.** A track with a sound, a Level after it, and a Random that moves its `level` by +120 dB, with `when` at Pace, `pace` 4, `uneven` 100, `value` 70 and `slide` 2. Then it drops out about once in seven values. Say what the replies were, and what you'd change in the help after using it.

**Something to listen to:** one WAV, with a list in the pull request of what begins at which second. `Try` plays one node at a time, so give what one makes to the next, as `git show origin/sounds/noise:crates/nodes/examples/noise_recording.rs` does:
1. A held saw chord through the filter with its resonance at 60 %, and `cutoff` moved by 24 semitones: `every` at 0.25.
2. The same with `slide` at 80 ms, then with `every` at 4 and `slide` at 2,000.
3. The irregular dropouts from above.
4. A saw whose `tune` steps through an LFO's shape in eighths: `random` at 0, and the LFO on `value`.
5. The first one again, on the hits of a drum loop.

Put the program and the WAV on a branch of their own, `sounds/random`, which is never merged. Say how to make it again, and say plainly that nobody has listened yet.

**Known, and not to solve here**
- On a track, Note takes only one value. For a new one with each note there, connect the Notes box to its trigger and use Hit.
- With `slide` at 0.1 it jumps, which can click on something that sets a loudness. A few ms don't.
- With Pace and Hit, starting the song in the middle gives other values than playing up to there, as with everything that counts its own time.
- With Beat and a long `slide`, a song started in the middle is at its value at once, where the whole song may still be on its way there. From the next beat on they come together again.

**If the kit is missing something,** don't work around it. Tell the instruments lead, who takes it to the core.

**Needs:** #496, for two things. It brings `io.random_at` to the kit. And its shared rules try a node in use: with each of its choices, and with something on its trigger. A setting that needs a choice has to name it in its help, as these do. Without it this node fails them. **Builder:** sonnet. **Reviewer:** opus.

Checked against main at 38c1feb, by reading. Nothing was run. plan/node-files.md wins where they differ.

Part of #2.
