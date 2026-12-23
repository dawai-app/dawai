Instruments lead: a plain oscillator: a sine, a triangle, or a square whose width can move. With `saw`, the filter, the envelope and the LFO, someone can build a synth from basic parts. Connect one Tone to another and it's FM, by hand.

**Done when**
- `tone` plays notes, with these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `wave` | Choice: Sine, Triangle, Square | Sine | The shape of each cycle |
| `tune` | Semitones, -48 to 48, `fast` | 0 | Moves the pitch away from the note |
| `width` | Percent, 5 to 95, `fast` | 50 | How much of each cycle a square is up. It changes nothing on the other two |
| `phase` | Percent, -400 to 400, `fast` | 0 | Pushes it ahead in its cycle. 100 % is one whole cycle. Connect another tone here for FM that stays in tune |
| `level` | Level, -60 to 6, `fast` | -6 | How loud it is |

- In a Notes box each note starts at the beginning of the cycle. So two tones that shape each other sound the same on every note. Outside one it carries on through a new note, as `saw` does.

**Its own tests**
- In tune with each wave, and `tune` moves it, at 96,000 samples a second too.
- `phase` moved by a sine at the note's own pitch, as far as ±100 %, leaves its pitch where it was. Moved a little, it adds pitches a sine doesn't have.
- `width` at 25 % is up for a quarter of each cycle, and moving it doesn't click.
- The same note twice is the same sound, sample for sample.
- High notes: give the strongest wrong pitch for each wave at 2,093 and 4,186 Hz.

**Must stay true**
- One file in `crates/nodes/src/all/`, and nothing else edited. It uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- Starting values and ids are chosen with care: once dawai can save songs (#326), they can never change. List every id, unit, range and starting value in the pull request, as #264 did.
- `./check full` stays within its limit.

**Rough approach:** start from saw.rs, and use #123's waves, which take the push ahead. `test_with: { wave: Square }`, because `width` does nothing on the others and the shared tests want every setting to matter. `Try::node("tone")` then starts as a square: set it back in the tests that want a sine.

**Checks that prove it:** the shared rules in `every_node.rs`, plus the tests above. Break the node once in each way they guard against, see them fail, and say in the pull request what you broke. Also say what it costs to run, and render a short WAV with `cargo run --release -p nodes --example hear`, which prints the cost too. Say in the pull request how to make it again, so anyone can listen.

**If the kit is missing something,** don't work around it. Tell the instruments lead, who takes it to the core.

**Something to listen to:** each wave, and a square with its width going slowly from 10 to 50 %. Then an FM bell made by hand from two tones. `hear` plays one node with settings that stand still, and starts as a square here because of `test_with`, so say `wave=sine` for a sine. For the moving width and the bell, write a small throwaway program that isn't committed.

**Known, and not to solve here:** a tone pushed hard on a very high note gets wrong pitches, as all FM does. Two sines, the second an octave up: at 2,093 Hz the strongest is -70 dB when pushed ±25 %, -33 at ±50 % and -4 at ±100 %. Two octaves lower than that it's clean.

**Needs:** #123, the waves.

Checked against main at 647d6ab. plan/node-files.md wins where they differ.

Part of #2.
