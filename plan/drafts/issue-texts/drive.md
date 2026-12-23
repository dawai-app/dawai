Instruments lead: makes a sound warmer, dirtier or broken. In a Notes box it works on each note by itself, which is how basic synths get their bite. After one, it works on all the notes together.

**Done when**
- `drive` takes a sound, with these settings:

| Setting | Unit and range | Starts at | Help |
|---|---|---|---|
| `shape` | Choice: Soft, Hard, Fold, Crush | Soft | How it bends the sound |
| `amount` | Db, 0 to 36, `fast` | 12 | How hard the sound is pushed into it |
| `tone` | Hz, 200 to 20000 | 20000 | Takes the highs off afterwards. At the top it does nothing |
| `mix` | Percent, 0 to 100 | 100 | How much of the bent sound is heard, against the sound as it came |
| `level` | Level, -60 to 6 | -6 | How loud it is afterwards |

- Soft, Hard and Fold are the clipping from the kit.
- Crush keeps each sample for longer and rounds it to fewer steps, more so as `amount` goes up. At 0 it changes nothing. It's meant to add false pitches.
- With Hard, `mix` at 100 and `tone` at the top, no sample is ever louder than `level`.

**Its own tests**
- Hard never passes `level`, with a loud tone and with noise.
- With `mix` at 0 and `level` at 0 dB, the sound comes out as it came in. (It may lose up to half a dB at 10,000 Hz.) Halfway, nothing cancels: the sound as it came is held back by as many samples as the clipping is late.
- Crush sounds the same at 48,000 and 96,000 samples a second, so it goes by time and not by samples.
- Turning any setting while it plays doesn't click.
- Another sound and an envelope can move `amount` at every sample. The pull request says what that costs to run.

**Must stay true**
- One new file in `crates/nodes/src/all/`. Nothing else is edited but one line of a test, which lists everything that can be added: the answer to `reverb` in `crates/dawai/tests/edits.rs`. Put the new id there under Effects, in the order of the alphabet. The node uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- Starting values and ids are chosen with care: once dawai can save songs (#326), they can never change. List every id, unit, range and starting value in the pull request, as #264 did.
- `./check full` stays within its limit.

**Rough approach:** push, bend, `Filter`'s lows for `tone`, mix, level. A filter can pass the top by a little even when it's wide open, so fade it out of the way over the last bit of `tone`'s range. The clipping (`Clip`, #399) is one and a half samples late, so the sound as it came is `line.between(1.5)`. Give Crush that held-back sound too, so that all four shapes come out together. The shared rule allows up to three, so `delays` isn't needed. If yours is later than that, declare it.

**Checks that prove it:** the shared rules in `every_node.rs`, plus the tests above. Break the node once in each way they guard against, see them fail, and say in the pull request what you broke. Also say what it costs to run, and render a short WAV with `cargo run --release -p nodes --example hear`, which prints the cost too. Say in the pull request how to make it again, so anyone can listen.

**If the kit is missing something,** don't work around it. Tell the instruments lead, who takes it to the core.

**Something to listen to:** the short tune `hear` plays through every effect, dry (`mix=0 level=0`) and with each shape at 12 and 24 dB. It writes over its file each time, so copy each one away.

**Known, and not to solve here:** a sound that doesn't swing evenly around zero goes into Drive as it is, and gives other overtones. That's a real effect, so nothing is taken out before it, and what comes out can lean to one side too. A Filter that lets the highs through, with its cutoff at 20 Hz, takes that out. dawai doesn't do it by itself (the chief architect, on #491). When this is in main, player-1 measures one such sound through it. If that shows something bad, a cut goes in here, after the bending.

**Needs:** #399, the clipping.

Checked against main at 647d6ab. plan/node-files.md wins where they differ.

Part of #2.
