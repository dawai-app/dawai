Instruments lead: a phaser, the sweeping, hollow sound on the design's Bass.

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, and the node to copy from: `crates/nodes/src/all/filter.rs`. This one is up to six of those in a row.

**Done when**
- `phaser`, named "Phaser", takes a sound and gives a sound, in a Notes box or outside one, with these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `centre` | Hz, 50 to 10000, `fast` | 800 | The middle of the dips. Connect an LFO here to sweep them. |
| `dips` | Count, 1 to 6 | 2 | How many pitches it takes away. |
| `feedback` | Percent, -90 to 90 | 0 | How much goes round again. Above 0 % it rings between the dips, and below 0 % the dips get narrow. |
| `mix` | Percent, 0 to 100 | 100 | How much of it is heard, against the sound as it came. |

- About, for `find` and the panel: "Takes narrow dips out of a sound. Moving them makes it sweep and swirl."
- It doesn't move by itself, so it has no time in it and no tempo touches it.

**What `run` does, at every sample**
1. One `Edge` for all six filters, at `centre`, with a peak of 0.5.
2. `u` is what came in, plus **this sample's own `y`** times `feedback / 100`, after the limit below. (Corrected on 24 December, by builder-38's measurement: with the `y` of the sample before, noise at -90 % came out 12 dB louder.) So `y` has to be known before the filters run. What each filter gives is a fixed share of what goes in, plus what it remembers. All six together give `y = direct * u + remembered`, and with `f = feedback / 100` that's `y = (direct * came + remembered) / (1 - f * direct)`. `direct` is never below 0 or above 1, so that never divides by less than 0.1.
3. **Six filters, one after the other,** starting with `u`. Each gives `x + bands.band * -4.0`, which is as loud as `x` at every pitch and only turns it in its cycle. (That's twice the band over the peak.) Each has a share from 0 to 1, and what goes on is `x` and that, by the share. The share goes to 1 for the first `dips` of them and to 0 for the rest, in 5 ms, so changing `dips` doesn't click. A new voice is there at once. What comes out is `y`.
4. **The sound with dips:** `u + y`, times `(1 - feedback / 100) / 2` to the power of 0.75. Where `y` is `u` upside down there's nothing left: that's a dip. The power is worked out once a block, sliding to the next. It lies between keeping the lows as loud as they came (1) and keeping noise as loud (0.5).
5. **Out:** what came in times `1 - mix / 100`, plus 4 times `mix / 100`. At 0 it's exactly what came in.

**The limit,** on each side of `y` as it goes round: `m = (x.abs() / 4.0).max(1.0)`, then `x * ((2.0 - 1.0 / m) / m)`. Up to 12 dB over full level it changes nothing. It's there because a `centre` that moves very fast can feed the ringing.

**Its own tests**
- **The dips are where they should be, and move with `centre`:** with 2 dips, `feedback` at 0 and `centre` at 1,000, tones at 414 and 2,414 Hz are at least 25 dB down, and one at 1,000 isn't down at all. With `centre` an octave up, 828 and 4,828 are. `gain` in filter.rs measures this.
- **It never runs away:** noise at a quarter of full level for five seconds, `feedback` at 90 and then at -90, with 6 dips and `centre` moved over its whole range by a tone at 2,000 Hz. It stays under 16, and a second after the noise it's under a thousandth. filter.rs has this test for `resonance`.
- **As loud as what came in:** at the starting values, noise and a tone at 110 Hz each come out within 2 dB of how they went in.
- **No click:** a 60 Hz tone at half of full level while `dips` goes from 1 to 6. No sample is more than 0.02 from the last.

**Must stay true**
- One new file, `crates/nodes/src/all/phaser.rs`. Nothing else is edited. The node uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- List every id, unit, range and starting value in the pull request. Once the owner has a copy of dawai with this in it, they can never change.

**Checks**
- `NODE=phaser cargo test -p nodes --lib -- phaser:: every_node::`, then `./check quick`. The reviewer runs the full check, in its merging turn.
- No planted faults, and no more tests than these: the shared rules do the rest.
- What it costs: `cargo run --release -p nodes --example hear -- phaser`.
- **Something to listen to:** one WAV, with a list in the pull request of what begins at which second: a held saw chord as it came, then with `centre` moved by 24 semitones by a sine of 4 beats: at the starting values, with 6 dips, with `feedback` at 60, and at -60. `git show origin/sounds/noise:crates/nodes/examples/noise_recording.rs` is a program to copy from: `Try` plays one node, and its sound goes into the next. Put yours and the WAV on a branch of their own, `sounds/phaser`, which is never merged. Say plainly that nobody has listened yet.

**If something here turns out wrong,** trust what you measure, say so in the pull request, and tell architect-3 if it changes a setting. If the kit is missing something, don't work around it: tell the instruments lead.

**Needs:** nothing. **Builder:** sonnet.

Checked against main at 5a16033, by reading. Nothing was run. This text is newer than any comment below, and plan/node-files.md wins where they differ.

Part of #2.
