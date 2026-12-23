Instruments lead: finding the hits (#465) takes the waves of a low, buzzing sound for hits of their own. Then `"hits"` chops a held bass note into pieces. This makes such a sound give only the hits it has.

**Why it happens.** At 41 Hz a wave comes every 24 ms, and each one is a small, sharp rise. #465's close look asks whether 2 ms are louder than the 8 ms before them, and nearly every such wave is. With two saws a little out of tune, the waves also line up now and then, and that looks like something new.

**Done when,** in `crates/measure/src/hits.rs`:
- Held or swelling saws from 41 to 110 Hz, alone, in pairs and in chords, give no extra hits, in at least the share of tries below.
- Everything #465 finds is still found, at the same places.
- The words on `hits` about very low, buzzing sounds say how it is now.

**What to measure.** Each kind 30 times, with other starts for the waves. 48,000 samples a second, 1.2 s long, overtones up to 9,000 Hz, each as loud as 1 over its number. "Held" comes in over 5 ms and has one hit. "Swelling" comes in over 0.4 s and has none. A pair is one note twice, 7 cents flat and 7 sharp.

| Tries that are wrong, of 30 | #465 now | The rough way below | At most |
|---|---|---|---|
| One saw at 55, 62 and 82 Hz, swelling | 27, 27, 15 | 0, 0, 0 | 1 each |
| One saw at 41 Hz, swelling | 30 | 16 | 16 |
| One saw at 41 to 82 Hz, held | 0 | 0 | 0 |
| A pair at 55, 62 and 82 Hz, held | 21, 21, 10 | 0, 0, 0 | 1 each |
| A pair at 55, 62 and 82 Hz, swelling | 22, 23, 19 | 1, 0, 0 | 1 each |
| A pair at 41 Hz, held and swelling | 18, 18 | 10, 9 | 10 each |
| A chord from 41 Hz, held and swelling | 26, 23 | 10, 11 | 11 each |
| A chord from 55 Hz, held and swelling | 9, 16 | 4, 5 | 5 each |
| A chord from 82 Hz, held and swelling | 1, 4 | 0, 1 | 1 each |
| A line of eight notes, a pair each, with 80 ms between them | 13 | 1 | 1 |

Better than the last column is welcome. One saw at 33 Hz (23 of 30 when it swells) is below what most basses play: write down what it does.

**It must not lose**
- First song: every drum from beat 8 to 64 from all 24 starts, and all 18 hits of the kick and bass in beats 0 to 8. Two of those bass notes, at beats 0.75 and 4.75, are the easiest to lose: each comes right after another, and is found 12 ms early, on that one's last wave.
- reviewer-95's trial: one hit in all 252 tries.
- Every test in tests/hits.rs, unchanged. In full mixes at 170 bpm, no more quiet hats missed than now.
- The same at 44,100 and 96,000 samples a second.

**The catch: notes that touch.** When a bass line's notes follow each other with no gap, #465 already misses more than half of them. In 140 notes of bare saws it finds 47 with one saw and 63 with a pair. The rough way finds only 37 and 43, because it takes some real notes for waves that go on. **Aim to keep 47 and 63.** If you can't, put both numbers in the pull request and ask the instruments lead before it goes to review. Finding the notes it misses today isn't part of this: that needs a look at the pitch, and would be a ticket of its own.

**Rough approach.** Tried in plain JavaScript, on a copy of `hits.rs` that gives the same results as #465 for First song and the 252 tries. It's in plan/drafts/low-hits on aaw/architect-3-7bae: `pitch.js` is this version, `wave.js` has the first two rules. It's scratch, never to be merged.

After the close look has found where a hit begins, and before the swells are taken out, leave it out when all of these are so:
1. **It's no louder than what came just before.** Its loudest 2 ms are less than 5 dB above any 2 ms of the 35 ms before it. Look from 800 Hz up and from 5,000 Hz up, and take whichever stands out more.
2. **There were waves.** Something in those 35 ms rose at least half as steeply, in dB. Without this, quiet hats after a clap go missing.
3. **Few bands jumped.** The rough look's average rise is under 0.9 dB. This is what keeps the two bass notes in First song.
4. **The wave goes on.** Below 400 Hz, what comes after it matches the sound one wave earlier. If the sound doesn't repeat within 33 ms, as a chord doesn't, this can't tell, and the first three decide.

Then, for a swell: it isn't a hit if the same highs are still more than 3 dB louder 60 to 120 ms later than in its first 55 ms. This only counts when no other hit comes within 120 ms.

The look for a hidden kick stays as it is. **The numbers were chosen on the same sounds they were counted on,** so try them on others too: other starts for the waves, other pitches in between, and a bass through a filter.

**What's left to work out, for the builder:** none of this ran in Rust, and the time it takes wasn't measured. A minute of sound should still take under half a second.

**Its own tests:** a few tries of each row in quick, and all of them in a twin with `in_full` in its name, as checks/AGENTS.md says. Two notes that touch, at different pitches, with the count as it is.

**Checks that prove it:** the tests above. Break each rule once and see it noticed.

**Must stay true:** no number `measure` gives now changes, and `begins_near` keeps what it promises to timing (#182).

**Not here:** finding notes that touch, echoes, and hits closer than 30 ms.

**Yes needed:** the chief architect, since this is `crates/measure`.

**Needs:** nothing more: #465 is in main (62e9476). opus.

**When:** after #403 (Slices) and before #182 (timing). Until then somebody who chops a bass line sees in the reply how many hits were found, and can ask for equal parts instead.

Read against #465 at b49ce92 (only its tests have changed since, up to 059bc68), with main at 9f42f8c.

Part of #2.
