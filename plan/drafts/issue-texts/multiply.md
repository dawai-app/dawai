Instruments lead: one sound times another. That's ring modulation: bells, robots and clangs. It also lets an envelope or an LFO open any sound, and turns a sound upside down. In the same pull request, a sound can move four more settings: Level's `level` and `pan`, the filter's `resonance`, and the kick's `tune`.

It's the first of the five basic parts on [the page](https://github.com/dawai-app/dawai/issues/2#issuecomment-8009721524), which botgod has agreed to.

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, and the node this one is made from: `crates/nodes/src/all/level.rs`. It's nearly the same node.

# 1. The node

**Done when**
- `multiply`, named "Multiply", takes a sound and gives a sound, with one setting:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `amount` | Percent, -100 to 100, `fast` | 100 | At 100 % the sound is as it came, at 0 % it's silent, and at -100 % it's upside down. |

- About, for `find` and the panel: "Multiplies the sound by a number that anything can move. For ring modulation, set amount to 0 % and let another sound move it by 100 %."
- It works in a Notes box, for each note by itself, and outside one.

**How:** each side times `set.amount.at(i) / 100.0`, at every sample. That's all of `run`. It remembers nothing, so it needs no `clear`. The kit, the engine and the song need nothing new.

**`test_with: { amount: 50.0 }`.** Without it a shared test fails: at 100 there's no room to go up, so a sound that only pushes up changes nothing. `Try::node("multiply")` then starts at 50, so set `amount` in each test of your own.

**Its own tests**
- At 100 the sound comes out exactly as it came, at 0 it's exactly silent, and at -100 it's exactly the same number with the other sign.
- **Two sounds multiplied:** `amount` at 0, moved by 100 with a sine at 300 Hz, and a sine at 1,000 Hz coming in. Every sample is one times the other, within a millionth. At 96,000 samples a second too.
- Left and right stay apart, and both are multiplied by the same.
- Moved by 200, it still never goes past 100 either way: nothing comes out louder than it came in.
- Turned from 100 to -100 while a loud tone plays, it doesn't click. Copy `changes_without_a_click` from level.rs, with its tone. On paper no sample is more than 0.015 from the last, so 0.018 is the most.

# 2. Four more settings a sound can move

| File | Setting | Why |
|---|---|---|
| `level.rs` | `level`, `pan` | The loudness of a finished sound, or of several together, can move at full speed. Today only the sources can |
| `filter.rs` | `resonance` | A sound can open and close the ring |
| `kick.rs` | `tune` | Rough, growling and metallic drums, and an envelope of your own for how the pitch falls |

**It's one word each:** `fast` after the range, as at the filter's `cutoff`. All three files already read these at every sample. How the kick sounds stays exactly as it is.

**Four tests elsewhere say that these can't be moved by a sound, so they change with it:**

| Where | Now | Make it |
|---|---|---|
| `crates/engine/tests/refusals.rs`, line 50 | a tone into `level`'s `pan` | a tone into `compressor`'s `ratio`, by 2, and "a sound can't move ratio" |
| `crates/dawai/tests/edits.rs`, line 749 | the saw into `bass/filter.resonance` | the saw into `drums/body.punch` by "+5 st". The answer ends "It can move tune and level" |
| `crates/translator/tests/values.rs`, line 246 | the filter's `resonance` isn't fast | the compressor's `ratio` isn't fast |
| `crates/tools/src/find.rs`, line 180 | what `find` says of `resonance` | the same, ending "A sound can move it." |

If any other test fails because of this, look at what it guards first. If it only used one of these as an example of a setting that's slow, give it another one. If it guards something else, ask me.

**Tests to add**
- In level.rs: moved by a sound, `level` and `pan` are right at every sample. Compare with the sound times what each should be at that sample.
- In filter.rs: noise comes in at a quarter of full level, with `cutoff` at 1,000 and `resonance` at 50, moved by 50 with a fast tone. For five seconds it's always a number and never reaches 16, and one second after the noise stops it's below a thousandth.
- In kick.rs: moved by a fast tone, `tune` is right at every sample. Work the pitch out in the test as `run` does, and compare.

**Nothing in the first song may change.** Render it before and after, with `cargo run --release -p dawai -- render --first-song --to <file.wav>`: the two files are the same to the last byte. Nothing in it moves these four with anything fast, so if they differ, something else is wrong.

**What it costs to run,** in the pull request, before and after, on the same computer:
1. **Standing still:** `cargo run --release -p nodes --example hear -- level`, and the same with `filter` and `kick`. Every track has a Level, so this counts for every song.
2. **Moved:** in a copy of `voices` in `crates/engine/examples/speed.rs`, which you don't commit, add a cable from the envelope to the filter's `resonance`, by 20. Give the line for 64 voices held. Main can play that too, but works it out once in every block, so the difference is what the word `fast` costs.

**If standing still costs more than 0.3 ns a sample more for each of eight voices, take the word away again in that file,** and say so. The rest still goes in.

# For all of it

**Must stay true**
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- Starting values and ids are chosen with care: once dawai can save songs (#326), they can never change. List Multiply's id, setting, unit, range and starting value in the pull request, as #264 did. `checks/full/nodes-keep-old-songs` shows the four new `fast` ones. They're allowed: `fast` can always be added.
- No file is touched but the four tests above, `level.rs`, `filter.rs`, `kick.rs`, the new `multiply.rs`, and one more line in `crates/dawai/tests/edits.rs`: the answer to `reverb` lists everything that can be added, so `multiply` goes in under Effects.
- `./check full` stays within its limit.

**Checks that prove it**
- `NODE=multiply cargo test -p nodes --lib -- multiply:: every_node::`, and the same for `level`, `filter` and `kick`. Then `./check quick`. The reviewer runs the full check, in its merging turn.
- Break Multiply twice and see its tests fail: read `amount` once for each block, and leave out the sign. Say in the pull request what you broke.
- Format with `rustfmt --edition 2024` and the four node files.

**Something to listen to:** one WAV, with a list in the pull request of what begins at which second:
1. A sine at 440 Hz, multiplied by one at 110 Hz, then at 187, then at 610. Two seconds each.
2. A bell: a sine at 440 Hz times one at 617, with both dying away in two seconds.
3. `noise` times a slow sine at 3 Hz, then at 60.
4. A saw through `filter` at 600 Hz, with its `resonance` moved from 0 to 100 % by a sine at 5 Hz, then at 90.
5. A kick with `tail` at 1,000 ms, its `tune` moved by 12 semitones with a sine at 90 Hz, then at 400.
6. A saw through `level`, with `pan` moved all the way from side to side by a sine at 2 Hz, then at 70.

`Try` makes all of it, with `.moves("amount", 100.0, …)`. `git show origin/sounds/noise:crates/nodes/examples/noise_recording.rs` is a program to copy from. Put yours and the WAV on a branch of their own, `sounds/multiply`, which is never merged. Say in the pull request how to make it again, and say plainly that nobody has listened yet.

**Known, and not to solve here**
- Two sounds multiplied are quieter than either: two at -6 dB give -12. That's right. A cable can move `amount` by up to 200 % to make up for some.
- Only the middle of a stereo sound's two sides moves a setting. The engine does that everywhere.
- When both sounds have the same pitch, what comes out no longer swings evenly around zero: a sine times itself averages half its peak. The same happens, less so, when a sound moves a loudness or a cutoff. A Filter that lets the highs through, with its cutoff at 20 Hz, takes that out. dawai doesn't do it by itself (the chief architect, on #491).
- Two very bright sounds multiplied give pitches too high for the sample rate, which come back as wrong ones. A ring modulator is rough anyway.
- Loudness moved in dB never goes through zero, so moving Level isn't ring modulation. That's why Multiply is a node of its own.

**If the kit is missing something,** don't work around it. Tell the instruments lead, who takes it to the core.

**Needs:** nothing more. **Yes needed:** the chief architect's, because `level.rs` and three of the tests are core. **Builder:** sonnet.

Checked against main at 38c1feb, by reading. Nothing was run. plan/node-files.md wins where they differ.

Part of #2.
