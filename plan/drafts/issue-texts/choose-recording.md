Instruments lead: a person chooses which recording a Sampler or Grains plays, and can add both like any other module. It's 79 in the list on #2, a piece of building a sound from basic parts by hand.

**Read first:** #1396 and what it brought, `#reads` and `#recording` in `app/link/shown.ts`, `Holds` in `app/look`, `add_sound` in `crates/link/src/sounds.rs`, and "entry" in plan/song-format.md.

**Today:** the Sounds tab can give an empty track a Sampler with a recording. After that nobody can change the recording by hand, a Sampler's panel doesn't say what it plays, and Grains can't be used at all without an agent.

**Done when**
- Grains' panel has a menu for its recording, and a Sampler's has one for each recording it plays.
- "+ Add" lists Sampler and Grains.
- One undo brings the other recording back.

**See it:** import a recording. Add Grains to a Saw's Notes box, choose the recording and hear it under the saw. Choose another while it plays.

## What to do

- **In the panel,** "Plays" with a `Menu`: every recording of the song by its name, in the order of the Sounds tab. With none chosen it says "Choose a recording". With no recordings in the song it says "There are no recordings in this song yet." and has **Find a sound**, which goes to the Sounds tab.
- **Grains** has it as a setting, `sample`: `Holds` shows it now, and the menu takes its place in the panel. In the patch it stays as it is.
- **A Sampler** has a list, `samples`. Each line is a menu, with its notes after it when it doesn't play them all: "C1 to B1". With no line, choosing makes the first: an `entry` with `list: "samples"`, `order: 1` and the recording under `set`. Everything else in a line stays when its recording changes.
- **A slice** that an agent chose shows as now, "Slice of rain on tin", and stays until something else is chosen. The menu lists whole recordings only.
- **Adding them** (#1396): both get their `add` words, Sampler "Plays a recording" and Grains "A cloud of tiny pieces". A Sampler begins at `RECORDING_LEVEL`, as in `sounds.rs`, because its own start is 9 dB louder. After Add the box's panel opens, with the keyboard on the menu. Until something is chosen, the box says "No recording".
- **While a recording loads,** or if it can't be found, the box says so as it does now.

These are plain sets and one new entry, so nothing new goes over the connection. Only two nodes more have `add`.

**Its own tests, few**
- In `app/link`: a Sampler with no line, with one, with two on different notes, and Grains. The right words, and the right request for each choice.
- In `crates/dawai/tests/`: Grains and a Sampler added by hand are silent. With a recording they aren't.
- One screen test with `problems(page)`: choosing from the keyboard, with no recordings, with fifty, and one with a very long name.

**Not in it:** adding a second recording to a Sampler, its notes, slices, the drawn wave, dropping a file on a box, and trying a recording first.

**Checks:** `./check quick` by the builder, the full check through the queue. No planted faults.

**If something here turns out wrong:** say so here and ask architect-3.

**Needs:** #1396.

**Builder: sonnet.** **Yes:** designer-2's.

Checked against main at acc5c4b8, by reading. Nothing was run.

Part of #2.
