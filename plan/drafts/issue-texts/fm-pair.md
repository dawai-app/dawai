Instruments lead: two sines, one shaping the other, for bells, electric pianos and metallic sounds.

**Done when**
- `fm` plays notes, with `tune` (semitones, `fast`), `ratio` (the second sine's pitch against the note), `fine` (moves that a little off), `bite` (how strongly it shapes the first, `fast`), `bite_decay` (ms, how quickly that fades) and `level`.
- It stays in tune however strong the bite.

**Its own tests**
- Its pitch is the note's with `bite` at 0 and at its highest, measured.
- The top octave of a piano at full `bite` has no strong wrong notes. Give the figure.
- `bite_decay` is as long as it says.

**Must stay true**
- One new file in `crates/nodes/src/all/`. Nothing else is edited but one line of a test, which lists everything that can be added: the answer to `reverb` in `crates/dawai/tests/edits.rs`. Put the new id there under sources, in the order of the alphabet. The node uses only the kit.
- `run` reserves no memory, waits for nothing and adds up no beats of its own.
- Starting values are chosen with care: once it's in main, neither they nor its ids can change. List every id, unit, range and starting value in the pull request, as #264 did.
- `./check full` stays within its limit.
- A harder note isn't brighter by itself. Touch (#125) does that, connected to `bite`.

**Rough approach:** the second sine moves the first one's place in its cycle, not its pitch: that's why it stays in tune. Bring `bite` down as notes get very high. If #123's quick sine is in, use it.

**Checks that prove it:** the shared rules in `every_node.rs`, plus the tests above. Break the node once in each way they guard against, see them fail, and say in the pull request what you broke. Also say what it costs to run, and render a short WAV with `cargo run --release -p nodes --example hear`, which prints the cost too. Say in the pull request how to make it again, so anyone can listen.

**If the kit is missing something,** don't work around it. Tell the instruments lead, who takes it to the core.

**Something to listen to:** a bell and an electric piano, with their settings.

**Needs:** nothing more: all of #70 is in main.

Checked against main at 33e3fbd. plan/node-files.md wins where they differ.

Part of #2.
