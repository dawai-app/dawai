Instruments lead: when a bass line's notes follow each other with no gap, finding the hits (#465) misses more than half of them. A chopped bass line needs each note. This finds a note by its pitch when it doesn't get louder.

**Why it happens.** `hits` looks for sound that gets louder. When one note ends just as the next begins, nothing does. Only the pitch changes, or the wave starts again.

**How it is now.** Counted on a plain JavaScript copy of #465. Eight notes, a quarter of a second each, with 4 ms between them: A1 A1 A2 A1 C2 G1 E1 E2. Twenty lines of each kind, with other starts for the waves. The first note isn't counted, so there are 140.

| | Found within 10 ms | Within 30 ms |
|---|---|---|
| One bare saw | 19 of 140 | 47 of 140 |
| Two saws, 7 cents flat and sharp | 31 | 63 |

**Done when,** in `crates/measure/src/hits.rs`:
- **A line played one note at a time gives a hit for each change of note,** also when nothing gets louder. A change is a semitone or more that's over within 40 ms.
- At least 9 in 10 of those changes are found within 15 ms, and half within 5. That's a goal, not something anyone has reached: nothing here has been tried.
- **The same note played again with no gap** is found when the wave clearly starts again. Give the share. There's no goal for it, because sometimes there's nothing to hear.
- Everything found before is still found, at the same places, and nothing new is found where no note begins.
- The words on `hits` say what it does with notes that touch.

**What to measure.** Three to six lines of each kind, with other starts for the waves, from E1 to E3, with notes of 125 ms and 250 ms:
- One saw, two saws a little out of tune, a square, a sine, and a saw through a filter at 300 Hz.
- 4 ms between the notes, none, and 5 ms and 20 ms where both sound.
- Steps of a semitone, a fifth and an octave. An octave is the hardest: the higher note's waves are all in the lower one's too.

Give found, missed and extra for each kind, before and after.

**It must find no extra hits in**
- A held note with vibrato, half a semitone to either side, five times a second.
- A note that glides to another over 200 ms or more.
- A held note while a filter opens or closes over it.
- Held and swelling low saws: everything #468 measures, no worse than it left it.
- A kick by itself. Its pitch falls all the time, and it's one hit.
- Chords, held or swelling, and steady noise.

**It must not lose, or add to,** what the tests already hold: First song (224 of 224 drums from each of 24 starts, 18 of 18 in beats 0 to 8, nothing extra), reviewer-95's 252 tries, the drums, and the full mixes.

**Settled with builder-35 on 24 December,** from small sums (`plan/drafts/turns` on aaw/builder-35-low-grid, and the comment of that day). Where this differs from the rough approach below, this counts:
- **The shape in that comment is right.** It finds 94 % within 15 ms and 84 % within 5.
- **Glides:** a false hit in about 6 of 360, nearly all in glides of an octave, is accepted. The words on `hits` say so.
- **`clear` doesn't count for these hits,** because it asks how much louder something gets. The words on `hits` say that too.
- **How strong such a hit is:** `added` compares with what was there before, so a change of a semitone would come out at almost nothing and be the first to go when there are more than 64. The old note has ended, so all of the new one is new. Count its lows after the change in full, without taking away what was there before.
- **Louder or quieter changes nothing,** as `hits` promises. So no limit is a fixed number: each goes by the loudest value in the whole sound. In the trial, `loud < 1e-4` and `1e-16` are fixed.
- **Within 60 ms of another hit it says nothing,** not 30 as in point 4 below: First song's bass was sometimes found twice.
- **Full mixes:** hits it adds there are counted in two lots. One where a bass note really changes, within 15 ms, is fine. Any other isn't. If there are more than a few of those, this look stays out of such sounds: tell the instruments lead before going further.

**Rough approach. Only thought out: nobody had tried it.**
1. **Ask whether the sound repeats.** Below 400 Hz, compare a stretch of about 35 ms with the same stretch 9 to 33 ms earlier. The distance where they match best is the length of one wave, so that's the pitch. If they never match well, it isn't one note at a time: leave this look out there. That should keep it away from drums, chords and full mixes.
2. **Find where it stops repeating, and then repeats again.** That's a change if the two wave lengths are a semitone or more apart, or if the length is the same but the wave starts again somewhere else.
3. **Find the place.** Take the sound one wave earlier away from the sound. While the note goes on, almost nothing is left. The change is where that suddenly grows.
4. Keep it only if no other hit is within 30 ms. The other one has the better place.

An octave up needs care: the higher note also matches at twice its own wave. Take the shortest distance that matches nearly as well as the best.

**Things to watch**
- **Try it in small sums first.** plan/drafts/low-hits on aaw/architect-3-7bae has the copy of #465's finder (`find.js`), the made-up sounds (`made.js`) and these lines (`touching.js`). `pitch.js` there already compares a sound with itself one wave earlier. It's scratch, never to be merged. If step 1 doesn't tell a bass line from the rest, stop there and tell the instruments lead what you saw.
- **How strong it is.** `strength` is what a hit adds, and a note that only changes pitch adds little. #403 keeps the 64 strongest, so these would be the first to go. Say what they come out at.
- **Time.** A minute of sound should still take under half a second in all. Comparing at every distance costs a lot. The lows need only about 3,000 samples a second, and a look every 10 ms.
- **Timing (#182)** uses `begins_near`. Leave that as it is, and make this a look of its own.

**Until this is in, an agent can**
- **Ask for equal parts,** such as `"8 equal"`. That's right for a line in even notes, and it's the best answer for most.
- **See that notes are missing:** the reply says how many hits were found and where.
- **Record it with short gaps:** make the notes a little shorter before recording them. Most are then found: in 240 notes of one saw with 80 ms between them, one was missed.
- **Give the places by hand** (#403, its first pull request): `{"set": {"chop.slices": [0, 0.75, 1.5]}}`. For a line the agent recorded itself this is the best way, because it knows where each note begins.

**Its own tests:** a few lines of each kind in quick, and the rest in a twin with `in_full` in its name, as checks/AGENTS.md says. Keep that one short too. One test for all the sounds that must have no extra hits.

**Checks that prove it:** the tests above. Break it in three ways and see it noticed: it takes vibrato for a change, it takes an octave for the same note, and it looks in chords too.

**Must stay true:** no number `measure` gives now changes. It knows nothing of the song.

**Not here:** chords that change with no gap, a bass under drums, and slow glides. Write down what it does with the first two.

**Yes needed:** the chief architect, since this is `crates/measure`.

**Needs:** #468 in main, because both change the same file. opus.

**When:** after #468, which is in main. Timing (#182) doesn't wait for it.

Read against #465 at 059bc68, with main at d30042d.

Part of #2.
