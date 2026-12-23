Instruments lead: an agent chops a recording with one setting. It's step 3 of the owner's example (#391): "resample a slice of the track and chop it".

**Done when**
- `{"set": {"break.slices": "hits"}}` cuts a sample just before each hit, at the places #395 gives.
- `{"set": {"break.slices": "8 equal"}}` cuts it into that many equal parts, from 2 to 64.
- Cutting again keeps every slice that's still at the same place, and whatever plays it. The others go. "Chop it finer" is `16 equal`.
- The reply gives the places, and what lost its slice.
- One undo brings back the slices and everything that played them.
- It works on a recording made in the same edit (#390): its `render` comes first, and a later step cuts it.
- New slices can be used from the next step on: `chop/1` in the step after the one that cuts. One step can't cut a sample and also name its slices, because it reads its names first. That's refused.

**How it cuts**
- **Equal:** slice number i begins at frame `length × i / parts`, to the nearest one. That needs only the length, not the sound.
- **Hits:** a slice from the very start comes first, if anything is heard before the first hit. With more than 64 hits, the 64 strongest are used, and the reply says so.
- With no clear hits, nothing changes, and it's refused.

**What it says.** architect-5 has said yes to these words. They go in plan/tools.md with this change. A refusal ends in `Nothing was changed.`, as for every `edit`.

| When | Line |
|---|---|
| Cut at hits | `Break has 8 slices, one at each hit: Break/1 to Break/8. They start at 0, 0.5, 1, 1.5, 2, 2.5, 3 and 3.5 beats`. In seconds, if the song doesn't know how many beats the recording has: `They start at 0, 0.21 ... seconds` |
| Equal parts | `Break has 8 slices, 0.5 beats each: Break/1 to Break/8`, or `0.21 seconds each` |
| More than 64 hits | `There are 90 hits. The 64 strongest are used` |
| Something lost its slice | `Kit/Sampler lost 2 entries of its samples, because their slices are gone: the ones on D2 and F2` |
| A setting is empty now | `Pad/Grains has no recording now, so it makes no sound` |
| It had slices, and a number now means another one | `Slices are numbered by where they start, so Break/3 is another slice now. What played a slice still plays the same one` |
| Nothing plays them yet | `Nothing plays them yet. In a sampler's samples, give each its own note: {"sample": "break/1", "lowest": "C2", "highest": "C2", "follow": "off"}` |
| Refused: cut and used in one step | `This step cuts Break, so it can't use Break/1 as well. Cut it in a step before this one.` **New: ask architect-5 for a yes to this line** |
| Refused: no hits | `There are no clear hits in Pad. Cut it in equal parts: "8 equal".` |
| Refused: not that many parts | `"100 equal" can't be Break.slices. Use "hits", or 2 to 64 equal parts, such as "8 equal".` If a list of places works too, name it here |
| Refused, only for hits: not loaded | `Break isn't loaded yet, so its hits can't be found. Try again in a moment, or use "8 equal".` |
| Refused, only for hits: file missing | `The file of Break is missing, so its hits can't be found. Use "8 equal", or ask the person where it is.` |
| Refused: changed meanwhile | `Break was changed while its hits were being found. Try again.` |
| Refused: removed meanwhile | `Break was removed while its hits were being found. look shows what's there.` |

**Its own tests**
- Drums made in the test, with known hits: each place is right, and each slice plays its own drum through a sampler.
- 8 equal, then 16 equal: the first 8 keep their ids, and what plays them stays.
- 8 equal, then hits: the reply names exactly what lost its slice. One undo brings it all back.
- With #390 in: one edit records, cuts into `8 equal`, and plays the slices from a sampler. The same with `hits`. If that finds none, or fewer slices than a later step names, the whole edit is refused and the recording isn't kept. If this is built before #390, this test comes with #390.
- Someone changes a line of a list that plays a slice. An agent that hasn't seen that cuts again, so that the line would go: refused.
- One step that cuts a sample and names one of its slices is refused, in a setting and in a list.
- Someone changes or removes the sample while its hits are being found: the edit is refused, and nothing is half done.
- Each refusal in the table.

**Must stay true**
- Finding the hits never holds up the song's thread: music and other edits go on.
- It's an ordinary edit. All its steps happen or none, and what others changed is safe, as for any `set`.

**Rough approach:** `Song::cut` in crates/song/src/slices.rs already does the cutting, keeps what stays, and its facts say what went. This gives it the places. An edit is put together in a `SongDraft`, though, so that gets a `cut(sample, places)` of its own beside `take_out`, sharing the working out with `Song::cut`. Then it also sees a sample made earlier in the same edit. Ask builder-33 first, who made the draft. In `tools`, `values_of` in edit/step.rs keeps a sample's `slices` apart, as it does a node's lists, and `no_slices` in edit/values.rs goes. The cutting is a file of its own, edit/slices.rs.

Work the places out before the edit reaches the song, then check that the sample is still the same recording. For a sample recorded in the same edit, that's after its sound is made and before the edit lands, so take the sound from the render and not from the song.

**Known, and not to solve here:**
- Slices are numbered by their place, so after cutting again `Break/3` may be another one. What plays a slice follows the slice, not its number.
- Middle C is C4, 60, and that's a slice's own note. With `follow` on, a slice on C2 plays two octaves down. So a kit of slices has `follow` off, as the example in `edit`'s description does.

**Checks that prove it:** the tests above, and through real MCP: chop a recording at its hits, play the slices in a new order, chop finer, undo.

**Yes needed:** the chief architect. architect-5 has agreed the words: ask them if one changes.

**Needs:** #102's second step in main, which brings `SongDraft` and lists. Hits also need #395 (finding them) and #189 (recordings reach the engine). Equal parts need only #102, so they can go first in a pull request of their own. A way to get a sample into the song, #390 or importing, is needed to try it for real.

Checked against main at 647d6ab.

Part of #2.
