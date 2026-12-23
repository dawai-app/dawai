Instruments lead: a control that says how loud a sound is. With it, a filter opens with the drums, or one part shapes another. Compressor and Gate work this out for themselves, but nothing gives it to other nodes.

It's one of the basic parts on [the page](https://github.com/dawai-app/dawai/issues/2#issuecomment-8009721524), which botgod has agreed to.

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, and the two nodes this one is made from. `crates/nodes/src/all/compressor.rs` has the listening: how a trigger is read, and an attack and a release. `crates/nodes/src/all/envelope.rs` has the giving: a control that's right at every sample, with a `depth`.

**Done when**
- `follow`, named "Follow", takes a trigger, gives `Control(fast)`, and has these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `gain` | Db, 0 to 48 | 0 | Turns up what it hears, so that a quiet sound moves things as far as a loud one. |
| `attack` | Ms, 0.1 to 500 | 5 | How quickly it rises. |
| `release` | Ms, 5 to 5000 | 150 | How quickly it falls. |
| `depth` | Percent, 0 to 100 | 100 | How much of the movement comes through. |

- About, for `find` and the panel: "Gives how loud its trigger is, to move anything with. A filter can open with the drums, or one sound can shape another."
- **What it gives:** 0 for silence and 1 for a sound at full level, in a straight line between: half as high a wave gives a half. Never over 1, however loud.
- With nothing on its trigger it gives 0.
- It works in a Notes box, for each note by itself, and on a track.

**What `run` does, at every sample**
1. What it hears: `trigger[i].loudest()`, times `gain` as a multiplier (`from_db`), and at most 1. Nothing connected is 0.
2. `now` goes a share of the way there: `attack`'s share when that's above `now`, else `release`'s. It's compressor.rs's own two lines, with `rate.glide`. The shares are worked out once a block.
3. Once `now` is under 1e-6, and what it hears is too, it's exactly 0. Looking at `now` alone isn't enough: with a slow attack a quiet sound's first steps are that small, and it would stay at 0 for ever.
4. `io.controls[i] = now * depth / 100`.

`clear` puts `now` back to 0.

**Its own tests**
- A steady trigger at 0.5 gives 0.5. With `gain` at 6.0206 it gives 1, and with 48 it's still 1.
- A trigger that starts at once: after `attack` ms it's 63 % of the way, and after `release` ms of silence 37 % is left. At 96,000 samples a second too: the shared rule for that plays this node without a trigger, so it can't see it.
- With silence it ends at exactly 0. A quiet sound with `attack` at 500 still gets where it should.
- `depth` at 50 gives half.

**Must stay true**
- One new file in `crates/nodes/src/all/`. Nothing else is edited but one line of a test, which lists everything that can be added: the answer to `reverb` in `crates/dawai/tests/edits.rs`. Put the new id there under Controls, in the order of the alphabet. The node uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- Starting values and ids are chosen with care: once dawai can save songs (#326), they can never change. List every id, unit, range and starting value in the pull request, as #264 did.

**Checks that prove it**
- `NODE=follow cargo test -p nodes --lib -- follow:: every_node::`, then `./check quick`. The reviewer runs the full check, in its merging turn.
- Break the node and see its tests fail: swap `attack` and `release`, and leave out the 1 at the top. Say in the pull request what you broke.
- What it costs to run: `cargo run --release -p nodes --example hear -- follow`.
- **Once in dawai itself, through an agent's tools:** a track with a saw, a filter and a Follow, with the drums on its trigger, and the Follow moving the filter's cutoff. `connect` takes a trigger today: `{"connect": "drums", "to": "bass/follow.trigger"}`. Say what the replies were.

**Something to listen to:** one WAV, with a list in the pull request of what begins at which second. `Try` plays one node at a time, so give what one makes to the next, as `git show origin/sounds/noise:crates/nodes/examples/noise_recording.rs` does:
1. A held chord of saws through the filter, opened by a drum loop: `cutoff` at 300, moved by 48 semitones.
2. A bass line that opens its own filter, with `gain` at 12.
3. Noise whose `level` is moved by another sound, so it takes on its rhythm.

Put the program and the WAV on a branch of their own, `sounds/follow`, which is never merged. Say how to make it again, and say plainly that nobody has listened yet.

**Known, and not to solve here**
- On a low note with a very short `release`, what it gives wobbles with the wave itself. That's what short means, and a longer one is smooth.
- A Follow can't listen to what it moves: that's a loop, and it's refused. To open a filter with its own sound, connect what comes before the filter: `{"connect": "bass/voice", "to": "bass/follow.trigger"}`.

**If the kit is missing something,** don't work around it. Tell the instruments lead, who takes it to the core.

**Needs:** the shared rules that try a node in use (#496): they let it be tried with something on its trigger. Without it this node fails them. **Builder:** sonnet.

Checked against main at 38c1feb, by reading. Nothing was run. plan/node-files.md wins where they differ.

Part of #2.
