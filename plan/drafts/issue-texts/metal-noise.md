Instruments lead: the metal in hi-hats, cymbals and cowbells: six square tones that don't fit together, with the low part taken away. `noise` gives a soft, sandy hat. This one rings like an old drum machine's.

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, and the two files this one is made from: `crates/nodes/src/all/kick.rs` (a drum that ends by itself) and `Square` in `crates/kit/src/sound/waves.rs`. `filter.rs` shows a filter whose edge moves.

**Done when**
- `metal_noise`, named "Metal noise", takes notes and gives a sound, with these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `tune` | Semitones, -24 to 24 | 0 | Moves the metal's own pitches up or down. Which note is played makes no difference |
| `tone` | Hz, 200 to 16000 | 7000 | Takes away what's below this. High is a thin hat, low is a cowbell or a gong |
| `decay` | Ms, 5 to 5000 | 60 | How long it rings. 60 ms is a closed hat, 400 ms an open one, 2 s a cymbal |
| `level` | Level, -60 to 6, `fast` | -6 | How loud it is |

- About, for `find` and the panel: "Ringing metal for hi-hats, cymbals and cowbells. In its Notes box, set until to The end, or a short note cuts it off."
- **It ends by itself, exactly when `decay` says,** without a click, however short the note is.
- **The note's pitch and strength make no difference,** as with `kick`. In a kit every row is another key, and a closed and an open hat have to be the same metal.
- **Hits differ a little, as real ones do, and the same song always sounds the same.** Each hit begins the six tones somewhere else in their cycles, by the note's `luck`.
- **Turning `tone` changes the colour, and hardly how loud it is:** within 3 dB from 1,000 to 12,000 Hz.
- The starting values are a first guess that nobody has listened to. Change one if the sound asks for it, and say why in the pull request.

**Rough approach**
- **Start from kick.rs** for all that isn't the sound itself: how it counts through its tail, starts partway into a note, cuts off the last hit outside a Notes box, and says `io.finished` and `io.will_finish`. Its fade fits here too: quick at first, then gentler, and nothing at the end.
- **The sound:** six `Square`s at 205.3, 304.4, 369.6, 522.7, 540 and 800 Hz, all moved by `tune`, with a width of 0.5 and no push. They're known from an old drum machine. What matters is that no two fit together: the two close ones beat against each other. Add them up.
- **Where they begin:** `luck` is one number for each note, so give each square its own share of it, such as `luck` times 1, 3, 7, 11, 17 and 23, and let `begin` keep the part after the point.
- **`tone`:** the `high` of two `Filter`s, one after the other, sharing one `Edge` at 0.707. One alone leaves too much of the six low tones in a thin hat.
- **Keeping it as loud:** the higher `tone` is, the less is left. By sums on paper, six full squares have this strength (as `Try`'s `.loud` gives it) after the two filters:

| `tone` | 200 | 1,000 | 3,000 | 7,000 | 12,000 | 16,000 |
|---|---|---|---|---|---|---|
| strength | 2.22 | 0.92 | 0.51 | 0.29 | 0.17 | 0.11 |

  The square root of `0.4 * pitches / tone * (0.78 - tone / 26000)` is within about 1 dB of that, where `pitches` is all six added up, 2,742 Hz, moved by `tune`. Divide 0.25 by it, and turn the sound up by that before the fade and `level`. Once a block is enough, sliding to the next. If what you measure differs, trust that. Say how high the peaks go at the starting values, and aim lower than 0.25 if they pass full level.

**Its own tests**
- After `decay` there's nothing left, to the sample, at 60 ms and at 2 s, and at 96,000 samples a second too. It says it's finished in that block. Halfway it's about 12 dB down.
- With `tone` at 200, all six pitches are in it, and `tune` at 12 puts each an octave up. Playing another key moves nothing.
- With `tone` at 7,000, each of the six pitches is at least 40 dB under the whole. On paper it's 65.
- As loud within 3 dB with `tone` at 1,000, 3,000, 7,000 and 12,000.
- Two notes with other `luck` differ, and are equally loud within 1 dB. `Try` gives every note the same `luck`, 0.5, so run the node as the kick's `a_hit_on_top_of_another_does_not_click` does, and set `io.note.luck` there.
- Coming into a note partway, it's as far through its fade as it would be by then, as the kick's test has it. Its tones can begin anywhere.
- Outside a Notes box, a hit that cuts off the last one makes no larger step there than the hit makes by itself. The kick's test looks for a smooth sound, so it can't be copied as it is.

A test that takes half a second or more goes in a longer twin, as checks/AGENTS.md says.

**Must stay true**
- One new file in `crates/nodes/src/all/`. Nothing else is edited but one line of a test, which lists everything that can be added: the answer to `reverb` in `crates/dawai/tests/edits.rs`. Put the new id there under sources, in the order of the alphabet. The node uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- Starting values and ids are chosen with care: once dawai can save songs (#326), they can never change. List every id, unit, range and starting value in the pull request, as #264 did.
- `./check full` stays within its limit.

**Checks that prove it**
- `NODE=metal_noise cargo test -p nodes --lib -- metal_noise:: every_node::`, which is the shared rules and the tests above.
- Break the node once in each way they guard against, see them fail, and say in the pull request what you broke.
- What it costs to run, which `cargo run --release -p nodes --example hear -- metal_noise` prints. Six squares are the most of it: by #476's numbers about 30 ns a sample for each of eight voices. If it's far more, look why.
- Format it with `rustfmt --edition 2024 crates/nodes/src/all/metal_noise.rs`.

**Something to listen to:** one WAV, with a list in the pull request of what begins at which second:
1. A closed hat (60 ms), an open one (400 ms) and a cymbal (2 s), alone.
2. Two bars of closed hats in eighths at 120 beats a minute, with an open one before each second beat.
3. The same open hat with `tone` at 1,000, 3,000, 7,000 and 12,000, and then with `tune` at -12, 0 and 12.
4. For comparison, a hat made from `noise`.

`git show origin/sounds/noise:crates/nodes/examples/noise_recording.rs` is a program to copy from, and has that hat. Put yours and the WAV on a branch of their own, `sounds/metal-noise`, which is never merged. Say in the pull request how to make it again, and say plainly that nobody has listened yet.

**If the kit is missing something,** don't work around it. Tell the instruments lead, who takes it to the core.

**Not here:** choking an open hat with a closed one. The Notes box does that, and the hats that come with dawai (25) set it.

**Needs:** nothing more. The waves (#123) are in main.

Checked against main at 5e0c3b5, by reading. The numbers are from sums on paper: nothing was run. plan/node-files.md wins where they differ.

Part of #2.
