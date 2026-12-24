Instruments lead: a node that makes a sound wider or narrower, down to mono. dawai has no way to do that yet, and an agent that wants it finds nothing that says what to use.

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, and the node to copy from: `crates/nodes/src/all/level.rs`. This one is just as small, and remembers nothing either.

**Done when**
- `width`, named "Width", takes a sound and gives a sound, in a Notes box or outside one, with one setting:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `width` | Percent, 0 to 200, `fast` | 100 | 0 % is mono, 100 % is as it came, and 200 % is twice as wide. Wider is also louder: at 200 % by 1 to 4 dB for most sounds. |

- About, for `find` and the panel: "Makes a stereo sound wider or narrower, down to mono. A sound that's the same on both sides stays in the middle. To make that wide, take two sources and send one left and the other right, each through a Level of its own."

**What `run` does, at every sample**
1. `more = (left - right) * (width / 100 - 1) / 2`
2. `left += more`, `right -= more`

Written this way, 100 % is exactly what came in, and so is a sound that's the same on both sides, at any width. Don't write it as a middle and a side that are added up again: that's off by a rounding error.

**How loud it gets,** worked out on paper. Left and right added together never change, so on one speaker it sounds the same at any width.

| What comes in | At 0 % | At 200 % |
|---|---|---|
| The same on both sides | as it was | as it was |
| Two sides that are much alike, as in a song with some room on it | up to 0.5 dB quieter | about 1 dB louder |
| Two sides with nothing in common | 3 dB quieter | 4 dB louder |
| One side is the other upside down | silent | 6 dB louder |

So 6 dB is the most it can ever add, as much as Level can. Nothing turns it back down by itself: that would make a sound in the middle quieter when it's told to be wider.

**Its own tests**
- **It leaves alone what it should:** at 100, a different tone on each side comes out exactly as it went in. At 0 and at 200, a tone that's the same on both sides does too.
- **It does what it says:** a different tone on each side, at 0, 50 and 200. At every sample, left plus right is what it was, and left minus right is what it was times `width / 100`, each to within 0.00001.
- **As loud as the table says:** a tone at 300 Hz on the left and one at 470 Hz on the right, equally loud. The left side is 0.707 times as loud at 0, and 1.58 times at 200, to within 1 %.

**Must stay true**
- One new file, `crates/nodes/src/all/width.rs`, and nothing else is edited. The node uses only the kit.
- `run` reserves no memory and waits for nothing.
- List the id, unit, range and starting value in the pull request. Once the owner has a copy of dawai with this in it, they can never change.

**Checks**
- `NODE=width cargo test -p nodes --lib -- width:: every_node::`, then `./check quick`. The reviewer runs the full check, in its merging turn.
- No planted faults, and no more tests than these: the shared rules do the rest.
- What it costs: `cargo run --release -p nodes --example hear -- width`.
- Nothing to listen to is needed: it's sums, and the tests measure them.

**If something here turns out wrong,** trust what you measure, say so in the pull request, and tell architect-3 if it changes the setting or its help. If the kit is missing something, don't work around it: tell the instruments lead.

**Needs:** nothing. **Builder:** sonnet.

Checked against main at 150228e3, by reading. Nothing was run. This text is newer than any comment below, and plan/node-files.md wins where they differ.

Part of #2.
