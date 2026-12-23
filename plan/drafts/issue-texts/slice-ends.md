Instruments lead: a slice that ends while it's still loud stops dead, and that clicks. It's part of the owner's example (#391), where slices are played in a new order. The chief architect chose how, and it was tried on paper first.

**Done when**
- A slice runs on for 1 ms past its end, fading out in a straight line. Its beginning stays as it is.
- The last slice has nothing after it, so it fades out over its own last 1 ms.
- A whole recording stays untouched, and shared instead of copied.
- What people and agents are told about a slice, its length and its beats, stays from cut to cut. Only the copy that's played is longer.
- plan/song-format.md, where it says a slice goes "from that slice to the next", gets the sentence about its end.

**Why this works:** a Notes box already fades every note in over its `attack`, a straight line of 1 ms. Together with the slice before it fading out, that adds up to the original.

**Tried in JavaScript, not in dawai** (`join2.js` in plan/drafts/first-song-model on `aaw/architect-3-7bae`, scratch, never to be merged). On the first song's drums, the whole song and a held chord, cut at the hits and in 8 equal parts:

| | As it is now | With this |
|---|---|---|
| The jump where a slice ends, played alone | up to 71 % of the loudest sample | up to 1.4 % |
| Slices in a row, Poly | up to 4.2 dB too quiet for 3 ms at a cut | the same as the original |
| Slices in a row, Mono | the same as Poly | at most 0.2 dB too quiet for 3 ms |

**The cost, to write down in the pull request:** with the box's `attack` at its lowest, 0.1 ms, two slices in a row are too loud for a moment at the cut: up to 3.3 dB over 3 ms in the trial.

**Its own tests**
- Slices in a row through a real Notes box give the original, at the song's rate and at another one.
- A slice that ends loud, played alone with `until` The end, doesn't click.
- The last slice fades within itself.
- A note let go right at the cut, with `until` Let go and the usual `release` of 20 ms: say how far a row of slices is from the original. This wasn't tried in the trial.
- After a cut is moved or taken away, the slice before it is made afresh, and a slice that didn't change is kept.
- Two cuts less than 1 ms apart, and a file that's shorter than the song says, are fine.

**Must stay true**
- No node changes, and the sampler's own tests stay as they are.
- Playing a slice costs what it did.

**Rough approach:** `Cut::make` in crates/translator/src/recordings.rs already copies a slice's sound, so the fade goes into that copy. 1 ms is counted at the recording's own rate. `Cut::is` has to compare whatever decides the fade, or an old copy is kept after a cut moves. `a_slice_lasts_until_the_next_one` in crates/translator/tests/values.rs expects a slice of exactly its own length, so it changes.

**Checks that prove it:** the tests above. Break each once and see it noticed. Give both numbers of the table for one real recording.

**When it's in main,** tell architect-5. The agents' instructions say what to do when a slice clicks, and that line then goes.

**Yes needed:** the chief architect. It comes after today's goal.

**Needs:** nothing. #189 will load the recordings, and this works on what's loaded.

Checked against main at cfbbcbd.

Part of #2.
