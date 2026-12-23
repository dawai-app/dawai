Instruments lead: a control that comes from the note itself, so that a harder note can be brighter, or a higher one shorter.

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, and the node to copy from: `crates/nodes/src/all/lfo.rs`. It's a control with a choice and a `depth`. This one is shorter, because it remembers nothing.

**Done when**
- `touch`, named "Touch", takes notes, gives `Control` (not `fast`), and has these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `follows` | Choice: Velocity, Pitch | Velocity | What it follows. Velocity is how hard the note was played, from 0 to 1. Pitch is how high it is: 0 at C4 and 1 five octaves above, so an amount of +60 st follows the keys exactly. |
| `depth` | Percent, 0 to 100 | 100 | How much of the movement comes through. |

- About, for `find` and the panel: "Moves something by how each note is played: how hard, or how high."
- In a Notes box each note has its own value. On a track it goes by the newest note.

**All of `run`**
```rust
let gives = match set.follows.end() {
    Follows::Velocity => io.note.velocity,
    Follows::Pitch => ((io.note.pitch.end() - 60.0) / 60.0).max(-1.0).min(1.0),
};
io.control = gives * set.depth.end() / 100.0;
```
It needs no `State` of its own and no `clear`: see multiply.rs. Glides are already in `pitch`.

**Its own test,** one: with `follows` at Pitch, the notes 60, 72, 36 and 127 give 0, 0.2, -0.4 and 1. With Velocity it gives 0.8, which is how hard `Try` plays its note. `depth` at 50 gives half.

**Must stay true**
- One new file, `crates/nodes/src/all/touch.rs`. Nothing else is edited but one line of a test, which lists everything that can be added: the answer to `reverb` in `crates/dawai/tests/edits.rs`. Put `touch` there under Controls, in the order of the alphabet. The node uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- **The own lines of three nodes change here too,** so that agents find them by the words they search with. That's a commit of its own, and nothing else in those files changes:
  - `compressor.rs`: "Squashes a sound: turns it down when it, or its trigger, gets loud. With another track as its trigger, that's pumping."
  - `stutter.rs`: "While it's held, repeats the last slice of sound in time with the song, like a glitch."
  - `sampler.rs`, two: its own line, "Plays recordings, whole or chopped into slices, at the pitch of the note." And the help of `sample`: "The recording. One that begins with a hit keeps its edge if the Notes box's attack is at its shortest." Both of the sampler's also stand in `crates/link/messages/dawai-nodes.json`, which a test compares
- List every id, unit, range and starting value in the pull request. Once the owner has a copy of dawai with this in it, they can never change.

**Checks**
- `NODE=touch cargo test -p nodes --lib -- touch:: every_node::`, then `./check quick`. The reviewer runs the full check, in its merging turn.
- No planted faults, and no more tests than these: the shared rules do the rest.
- **Once in dawai itself, through an agent's tools:** in a Notes box with a saw and a filter, a Touch moves the filter's `cutoff` by +60 st with Pitch, and then by +24 st with Velocity. Say what the replies were, and whether the help was enough. No recording.

**Not here:** a random number for each note. Random (#499) gives one, with `when` at Note.

**If something here turns out wrong,** trust what you measure, say so in the pull request, and tell architect-3 if it changes a setting. If the kit is missing something, don't work around it: tell the instruments lead.

**Needs:** nothing. **Builder:** sonnet.

Checked against main at 5a16033, by reading. Nothing was run. This text is newer than any comment below, and plan/node-files.md wins where they differ.

Part of #2.
