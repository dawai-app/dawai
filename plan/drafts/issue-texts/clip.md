Instruments lead: three ways to push a sound too hard, for any node to use: soft, hard and folding. It was the second half of #123.

**Done when,** in `crates/kit/src/sound/`:
- There's soft clipping, hard clipping, and folding, where what goes over the top comes back down. Each takes a sound and gives one, for one voice or eight, left and right.
- Hard clipping never passes 1, whatever comes in.
- A quiet sound goes through all three as it came, within half a dB up to 10,000 Hz.
- Each has a line in plan/node-files.md, with how many samples late it comes out.

**Its own tests**
- High notes get fewer wrong pitches than plain clipping gives them. Print a table: each kind, at 1,047, 2,093 and 4,186 Hz, pushed by 12 and 24 dB, plain and yours.
- Hard never passes 1: with a loud tone, with noise, and with a sound that jumps from one side to the other.
- Silence stays silence, and the same going up as going down.
- At 96,000 samples a second it's no worse.

**Must stay true:** it reserves nothing while running, and the filter, saw and `Peaks` give what they gave.

**Rough approach:** don't clip each sample. Take the average of the curve between one sample and the next, worked out from the curve's integral. That's cheap, and an average can't pass the top. Doing it at 2 times the rate helps a little more, and 4 times hardly beats 2. Coming back down from there has to use weights that are never below 0, or it passes the top. Worked out in JavaScript, strongest wrong pitch against the note:

| Pushed by 12 dB, at 1,047 / 2,093 / 4,186 Hz | Plain | Averaged | Averaged, at 2 times the rate |
|---|---|---|---|
| Soft | -92 / -52 / -26 dB | -98 / -60 / -32 | -102 / -65 / -37 |
| Hard | -48 / -38 / -22 | -55 / -47 / -29 | -60 / -53 / -33 |
| Folding | none / -85 / -3 | none / -94 / -12 | none / -98 / -14 |

The middle column is the least to accept. **Averaging also dulls the highs:** by about 2 dB at 10,000 Hz, and 12 at 20,000. Make up for that before the clipping, as `Saw` does for itself, because afterwards it could pass the top. The table was made without that. If you find something cleaner that still never passes 1, better: give its cost in ns a voice a sample beside this one's. Where two neighbouring samples are almost the same, the average divides nothing by nothing: use the plain curve there.

**Checks that prove it:** the tests above. Break each once and see it noticed.

**Yes needed:** the chief architect, since this is the kit.

**Needs:** nothing. It can be built beside #123, but both add a line to `sound.rs`. Drive waits for this.

Checked against main at cfbbcbd. plan/node-files.md wins where they differ.

Part of #2.
