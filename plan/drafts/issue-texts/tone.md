Instruments lead: a plain oscillator: a sine, a triangle, or a square whose width can move. With `saw`, the filter, the envelope and the LFO, someone can build a synth from basic parts. Connect one Tone to another and it's FM, by hand.

**Read first:** plan/node-files.md, crates/nodes/AGENTS.md, and the two files this one is made from: `crates/nodes/src/all/saw.rs` (a tone that plays notes) and `crates/kit/src/sound/waves.rs` (the three waves). `noise.rs` shows a choice.

**Done when**
- `tone` plays notes, with these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `wave` | Choice: Sine, Triangle, Square | Sine | The shape of each cycle |
| `tune` | Semitones, -48 to 48, `fast` | 0 | Moves the pitch away from the note |
| `width` | Percent, 5 to 95, `fast` | 50 | How much of each cycle a square is up. It changes nothing on the other two |
| `phase` | Percent, -400 to 400, `fast` | 0 | Pushes it ahead in its cycle. 100 % is one whole cycle. Connect another tone here for FM that stays in tune |
| `level` | Level, -60 to 6, `fast` | -6 | How loud it is |

- **In a Notes box each note starts at the beginning of the cycle.** So two tones that shape each other sound the same on every note. Outside one it carries on through a new note, as `saw` does.
- **Changing `wave` while a note sounds stays in step:** from the change on, it's what it would have been with that wave all along. So it brings no gap, and two tones that shape each other keep their places.

**Rough approach**
- Start from saw.rs. The waves are in the kit (#476), and do the hard part:

| The kit's | Called | From the settings |
|---|---|---|
| `Sine` | `sine.next(hz, ahead)` | `ahead` is in whole turns: `phase` / 100 |
| `Triangle` | `triangle.next(hz, ahead)` | the same |
| `Square` | `square.next(hz, width, ahead)` | `width` goes from 0 to 1: the setting / 100 |

- Hand over `tune`, `width` and `phase` at every sample, with `.at(i)`, or FM won't work. Never add the push to a turn of your own: the kit keeps it apart, and that's what keeps it in tune.
- **The start of a note:** as saw.rs does it, with `clear` marking the voices and `begin` at the next `run`. But begin at `0.0`, not at `io.note.luck`, and begin all three waves.
- **Changing `wave`:** run only the wave that's chosen, because all three at once cost about twice what the square does, and six times the sine. But then the other two stand still. So keep each voice's turn in the node too, counted on by the same step as in waves.rs, without the push. When `wave` changes, begin the new one two steps behind that turn and run it for two samples unheard. The triangle and the square look at the two samples before, so without that they'd start with a gap.
- `test_with: { wave: Square }`, because `width` does nothing on the others and the shared tests want every setting to matter. `Try::node("tone")` then starts as a square: set it back in the tests that want a sine.

**What the waves do, so nothing surprises you**
- The sine and the triangle start at 0 and rise. A square is high first.
- The first sample is one step into the cycle, not at 0. The triangle and the square are one sample late, and the sine isn't.
- A square is 0 on average at any width. So a narrow one reaches further up than down: at 5 % it's 1.9 and -0.1 before `level`, and up to 0.16 past that at its corners. That's meant.
- A pitch that's too high for the sample rate is silent.

**Its own tests**
- In tune with each wave, and `tune` moves it, at 96,000 samples a second too.
- `phase` at 25 % starts a sine at its top. That catches turns and percent being mixed up.
- `phase` moved by a sine at the note's own pitch, as far as ±100 %: wherever the push is 0, the tone is where it would be without it. `pushed_hard_each_stays_in_tune` in `crates/kit/tests/waves.rs` shows how. Moved a little, it adds pitches that a plain sine doesn't have. `Try`'s `.hz()` counts how often a sound rises through 0, so it's wrong for a tone that's pushed.
- `width` at 25 % is up for a quarter of each cycle, at 1.5 times `level`, and down at half of it. Moved by a fast sound, it's the same as the kit's `Square` given the same width at each sample.
- A note begins at the start of its cycle: its first samples are a sine rising from 0. `Try` gives every note a `luck` of 0.5, so a tone that began there would fall instead. That a voice used again is like a new one is a shared test already.
- Outside a Notes box, a new note (`.note_begins`) doesn't start the cycle again.
- `wave` changed at a beat with `.then`: from the first sample that isn't the old wave's, it's the new one's, as if it had been chosen all along. Try sine to triangle, and sine to square.

A test that takes half a second or more goes in a longer twin, as checks/AGENTS.md says. None of these should.

**Must stay true**
- One new file in `crates/nodes/src/all/`. Nothing else is edited but one line of a test, which lists everything that can be added: the answer to `reverb` in `crates/dawai/tests/edits.rs`. Put the new id there under sources, in the order of the alphabet. The node uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- Starting values and ids are chosen with care: once dawai can save songs (#326), they can never change. List every id, unit, range and starting value in the pull request, as #264 did.
- `./check full` stays within its limit.

**Checks that prove it**
- `NODE=tone cargo test -p nodes --lib -- tone:: every_node::`, which is the shared rules and the tests above.
- Break the node once in each way they guard against, see them fail, and say in the pull request what you broke. One of them: begin at `io.note.luck`.
- What it costs to run, for each wave: `cargo run --release -p nodes --example hear -- tone wave=sine`, then `wave=triangle` and `wave=square`. Each writes over the last one's WAV.
- Format it with `rustfmt --edition 2024 crates/nodes/src/all/tone.rs`.

**The recording, which the pull request has to bring.** This is the first time anybody hears these waves, and the chief architect asked for it on #476. One WAV, with a list in the pull request of what begins at which second:
1. Each wave plain: a low note (A1, 33), a middle one (A3, 57) and a high one (A6, 93).
2. A square on A2 (45) with its `width` going slowly from 10 to 50 %, then swaying between 10 and 90 % about once in two seconds.
3. Each of the three waves on A2 with its `phase` pushed by a sine at the same pitch, from nothing up to ±100 % over four seconds.
4. A bell made by hand from two tones: a sine on A4 (69), pushed ±35 % by another 3.5 times as high, with the push dying away in about one second and the sound in three.
5. A held A2 that changes from sine to triangle to square, a second each.

`hear` can't make it: it plays one node, with settings that stand still. So write a small program with `Try`, using `.moves("width", …)` and `.moves("phase", …)`. `git show origin/sounds/noise:crates/nodes/examples/noise_recording.rs` is one to copy from. Put the program and the WAV on a branch of their own, `sounds/tone`, which is never merged, and say in the pull request how to make it again. Listen for what the numbers miss as far as you can: the largest step at each join, and anything over full level. Say plainly that nobody has listened yet.

**If the kit is missing something,** don't work around it. Tell the instruments lead, who takes it to the core.

**Known, and not to solve here**
- Plain waves are clean on high notes: at 4,186 Hz and 48,000 samples a second, the loudest wrong note is 132 dB under a sine, 84 under a triangle and 65 under a square. #476 measured that, so don't measure it again.
- A tone pushed hard on a very high note gets wrong pitches, as all FM does. Two sines, the second an octave up: at 2,093 Hz the strongest is -70 dB when pushed ±25 %, -33 at ±50 % and -4 at ±100 %. Two octaves lower than that it's clean.
- A triangle or a square that's pushed is in tune, but not promised to be clean. A square whose width moves faster than the tone itself isn't quite clean either.

**Needs:** nothing more. The waves (#123) are in main.

Checked against main at 5e0c3b5, by reading. plan/node-files.md wins where they differ.

Part of #2.
