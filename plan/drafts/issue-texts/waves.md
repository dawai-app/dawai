Instruments lead: a plain oscillator's waves, for any node to use: a sine, a triangle, and a square whose width can move. The saw's and the filter's maths are already in this folder. Clipping used to be part of this ticket and now has its own.

**Done when,** in `crates/kit/src/sound/`:
- There's a sine, a triangle, and a square with a width, at any pitch, for one voice or eight.
- All three are 0 on average, at any width, so nothing thumps when one starts. A narrow square then reaches further one way than the other: say how far.
- Each sample can also say how far to push the wave ahead in its cycle, in turns, forwards or back. That's how one oscillator shapes another and stays in tune.
- `begin` starts these voices at a place in the cycle, as `Saw` has it.
- There's a quick sine for a whole turn. `Wide::sin` works out one voice at a time, and the quick one inside filter.rs is private and only covers a quarter turn.
- Each has a line or two in plan/node-files.md, so a node's author can find it.

**Its own tests**
- High notes have almost nothing at pitches that shouldn't be there. Give the figure for each wave at 1,047, 2,093 and 4,186 Hz, and for #70's saw beside them.
- The square's width can move at every sample without a click.
- Pushed ahead by a sine as strongly as four turns, each wave keeps its average pitch. This only has to be clean for the sine.
- All of it at 96,000 samples a second too.

**Must stay true**
- It reserves nothing while running.
- The saw and the filter sound the same as before.

**Rough approach:** a square is two saws a `width` apart, one taken from the other. `Saw` keeps its place to itself, so share its smooth `fall` rather than using two of them. A triangle has corners and no jumps, so it needs the same idea one step smoother. The saw comes out one sample late, and these may too: say so on the page. crates/kit/tests/sound.rs already measures wrong notes (`strength`, `tone_and_rest`), so put these tests there. Give the cost of each in ns a voice a sample.

**Checks that prove it:** the tests above. Break each once and see it noticed.

**Yes needed:** the chief architect, since this is the kit.

**Needs:** nothing more. Tone and Metal noise wait for this.

Checked against main at 647d6ab. plan/node-files.md wins where they differ.

Part of #2.
