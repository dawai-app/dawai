Instruments lead: an agent chops a recording with one setting. It's step 3 of the owner's example (#391): "resample a slice of the track and chop it".

**Done when**
- `{"set": {"break.slices": "hits"}}` cuts a sample just before each hit, at the places #395 gives.
- `{"set": {"break.slices": "8 equal"}}` cuts it into that many equal parts, from 2 to 64.
- Cutting again keeps every slice that's still at the same place, and whatever plays it. The others go. "Chop it finer" is `16 equal`.
- The reply gives the places, and what lost its slice.
- One undo brings back the slices and everything that played them.

**How it cuts**
- **Equal:** slice number i begins at frame `length × i / parts`, to the nearest one. That needs only the length, not the sound.
- **Hits:** a slice from the very start comes first, if anything is heard before the first hit. With more than 64 hits, the 64 strongest are used, and the reply says so.
- With no clear hits, nothing changes, and it's refused.

**What it says.** The words need architect-5's yes, and then go in plan/tools.md:

| When | Line |
|---|---|
| Cut at hits | `Break has 8 slices, one at each hit: Break/1 at 0 beats, /2 at 0.5, /3 at 1, ...` In seconds, if the song doesn't know how many beats the recording has |
| Equal parts | `Break has 8 slices, 0.5 beats each: Break/1 to Break/8` |
| Something lost its slice | `Kit/Sampler lost 2 of its samples, because their slices went: those on D2 and F2` |
| A setting is empty now | `Pad/Grains has no recording now, so it makes no sound` |
| Nothing plays them yet | `Nothing plays them yet. Put them in a sampler's samples` |
| More than 64 hits | `There are 90 hits. The 64 strongest are used` |
| No hits (refused) | `There are no clear hits in Pad. Cut it in equal parts: "8 equal".` |
| Not that many parts (refused) | `"100 equal" can't be Break.slices. Use hits, or 2 to 64 equal parts: "8 equal".` |
| The recording isn't loaded (refused, only for hits) | `Break isn't loaded yet, so its hits can't be found. Try again in a moment, or use "8 equal".` A missing file is named |

**Its own tests**
- Drums made in the test, with known hits: each place is right, and each slice plays its own drum through a sampler.
- 8 equal, then 16 equal: the first 8 keep their ids, and what plays them stays.
- 8 equal, then hits: the reply names exactly what lost its slice. One undo brings it all back.
- Someone changes or removes the sample while its hits are being found: the edit is refused, and nothing is half done.
- Each refusal in the table.

**Must stay true**
- Finding the hits never holds up the song's thread: music and other edits go on.
- It's an ordinary edit. All its steps happen or none, and what others changed is safe, as for any `set`.

**Rough approach:** `Song::cut` in crates/song/src/slices.rs already does the cutting, keeps what stays, and its facts say what went. This gives it the places. Work those out before the edit reaches the song, then check that the sample is still the same recording.

**Known, and not to solve here:**
- Slices are numbered by their place, so after cutting again `Break/3` may be another one. What plays a slice follows the slice, not its number.
- Middle C is C4, 60, and that's a slice's own note. With `follow` on, a slice on C2 plays two octaves down. So a kit of slices has `follow` off, as the example in `edit`'s description does.

**Checks that prove it:** the tests above, and through real MCP: chop a recording at its hits, play the slices in a new order, chop finer, undo.

**Yes needed:** the chief architect, and architect-5 for the words.

**Needs:** #395 (finding hits), #189 (recordings reach the engine) and #102 with lists. Equal parts need only #102, so they can go first in a pull request of their own. A way to get a sample into the song, #390 or importing, is needed to try it for real.

Checked against main at cfbbcbd.

Part of #2.
