Instruments lead: two sines, one shaping the other, for bells, electric pianos and metallic sounds. Two Tones and an Envelope can make this too. Here it's one node with six knobs.

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, and the two nodes this is made from: `crates/nodes/src/all/tone.rs` for the sines and how a note begins, and `crates/nodes/src/all/kick.rs` for something that fades and ends exactly on time (`done`).

**Done when**
- `fm`, named "FM pair", takes notes, gives a sound, and has these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `tune` | Semitones, -48 to 48, `fast` | 0 | Moves the pitch away from the note. |
| `ratio` | Ratio, 0.25 to 16 | 2 | How many times the note's pitch the second tone has. Whole numbers ring in tune with the note, and others sound like metal. |
| `fine` | Semitones, -1 to 1 | 0 | Moves the second tone a little away from that. |
| `bite` | Percent, 0 to 100, `fast` | 40 | How strongly the second tone shapes the first. At 0 % it's a plain sine. |
| `bite_decay` | Ms, 1 to 20000 | 600 | How long the bite takes to fade away after the note begins. |
| `level` | Level, -60 to 6, `fast` | -6 | How loud it is. |

- About, for `find` and the panel: "Two tones, one shaping the other: from a plain sine to bells, electric pianos and metal."
- **It stays in tune however strong the bite,** because the second tone moves the first one's place in its cycle, not its pitch.
- A harder note isn't brighter by itself. Touch (#125), connected to `bite`, does that.

**What `run` does, at every sample**
1. `hz` from the note's pitch and `tune`, as in tone.rs. The second tone's is `hz * ratio * (fine / 12).pow2()`.
2. **The fade:** count `done` as kick.rs does, over `bite_decay`, also when a note is come into partway. What's left is `(1 - done)` squared, and before the first note it's 0. Let it rise by at most one over the samples in 1 ms, so that a new note outside a Notes box doesn't click. A new voice is there at once.
3. **How far it pushes,** in whole cycles: `bite / 100` times what's left, but never more than `((18000 - hz) / second - 1) / TAU`, and never under 0. That keeps very high notes free of wrong ones, at every sample rate.
4. `first.next(hz, second.next(second_hz, 0.0) * push)`, times `level`.

Both are the kit's `Sine`. A new voice begins both at 0. It never sets `io.finished`: the tone goes on for as long as the note.

**Its own tests**
- **In tune:** A3 with `ratio` at 1 and `bite` at 100: all but a thousandth of its strength is at 220 Hz and whole multiples of it. tone.rs has `at`, and a test like this.
- **High notes:** C8 at `bite` 100: what isn't at a multiple of its pitch is at least 30 dB under the whole. Give the figure.
- **The bite is gone when `bite_decay` says:** at 400 ms, from there on it's the plain sine, within a thousandth. At 200 ms it isn't yet.

**Must stay true**
- One new file, `crates/nodes/src/all/fm.rs`. Nothing else is edited but one line of a test, which lists everything that can be added: the answer to `reverb` in `crates/dawai/tests/edits.rs`. Put `fm` there under sources, in the order of the alphabet. The node uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- List every id, unit, range and starting value in the pull request. Once the owner has a copy of dawai with this in it, they can never change.

**Checks**
- `NODE=fm cargo test -p nodes --lib -- fm:: every_node::`, then `./check quick`. The reviewer runs the full check, in its merging turn.
- No planted faults, and no more tests than these: the shared rules do the rest.
- What it costs: `cargo run --release -p nodes --example hear -- fm`.
- **Something to listen to:** one WAV, with a list in the pull request of what begins at which second: a bell (`ratio` 3.5, `bite` 60, `bite_decay` 3000), an electric piano (`ratio` 1, `bite` 35, `bite_decay` 900), and the same low, middle and high note with `bite` at 0, 50 and 100. `git show origin/sounds/noise:crates/nodes/examples/noise_recording.rs` is a program to copy from: `Try` plays one node, and its sound goes into the next. Put yours and the WAV on a branch of their own, `sounds/fm`, which is never merged. Say plainly that nobody has listened yet.

**If something here turns out wrong,** trust what you measure, say so in the pull request, and tell architect-3 if it changes a setting. If the kit is missing something, don't work around it: tell the instruments lead.

**Needs:** nothing. **Builder:** sonnet.

Checked against main at 5a16033, by reading. Nothing was run. This text is newer than any comment below, and plan/node-files.md wins where they differ.

Part of #2.
