Instruments lead: an agent chops a recording with one setting. It's step 3 of the owner's example (#391): "resample a slice of the track and chop it".

**Done when**
- `{"set": {"break.slices": "hits"}}` cuts a sample just before each hit, at the places #395 gives.
- `{"set": {"break.slices": "8 equal"}}` cuts it into that many equal parts, from 2 to 64.
- `{"set": {"break.slices": [0, 0.75, 1.5, 2]}}` cuts it at those places. An agent that has just recorded its own line knows where each note begins, and that beats any guess. An empty list takes every cut away.
- `look` says where each slice starts in the same numbers, so that they can go straight back into the list.
- Cutting again keeps every slice that's still at the same place, and whatever plays it. The others go. "Chop it finer" is `16 equal`.
- The reply gives the places, and what lost its slice.
- One undo brings back the slices and everything that played them.
- It works on a recording made in the same edit (#390): its `render` comes first, and a later step cuts it.
- New slices can be used from the next step on: `chop/1` in the step after the one that cuts. One step can't cut a sample and also name its slices: nobody could tell whether the old or the new ones are meant. That's refused.

**In two pull requests,** in this order:
1. Equal parts and places by hand, with what `look` says. It needs neither the hits nor the sound itself.
2. `hits`.

**How it cuts**
- **Equal:** slice number i begins at frame `length × i / parts`, to the nearest one. That needs only the length, not the sound.
- **Hits:** a slice from the very start comes first, if anything is heard before the first hit. With more than 64 hits, the 64 strongest are used, and the reply says so.
- With no clear hits, nothing changes, and it's refused.
- In a recording longer than ten minutes, `hits` is refused before anything is worked out, until someone needs more. Equal parts and places by hand work at any length.
- **By hand:** plain numbers from the start of the recording, in beats if the song knows how many it has, otherwise in seconds. 1 to 64 of them, in any order, and the same number twice counts once. The cut is exactly there, as for equal parts. Only `hits` cuts 2 ms early.
- **What's shown goes back in unchanged.** To move one cut, an agent reads the places, changes one number and sends the whole list back. Places are shown with three decimals at most, so they're rounded. So a number that's the same as shown keeps that cut exactly where it is, to the frame, with its slice and its id. If two cuts show the same number, it keeps both. Otherwise every cut would move a little each time, and lose what plays it.
- A beat is the same length all through the recording here. One made while the tempo moved can be a little off its beats.

**What it says.** architect-5 has said yes to these words. plan/tools.md then says: "A sample's `slices` takes a list of places, `8 equal` or `hits`. Places are plain numbers from its start, in beats if the song knows how many it has, otherwise in seconds. The reply gives the places, and what lost its slice." `edit`'s own description says nothing of cutting today, so it gets a line, under `set`: `{"set": {"break.slices": "8 equal"}}  cuts a sample into slices, "break/1" on. Or at places of your own: [0, 0.75, 1.5]`. Once `hits` is there: `{"set": {"break.slices": "hits"}}  cuts a sample into slices, "break/1" on. Or "8 equal", or places of your own: [0, 0.75, 1.5]`. **That line goes in with the first way to get a sample into a song** (#390 or importing), because until then an agent has nothing to cut. A refusal ends in `Nothing was changed.`, as for every `edit`.

| When | Line |
|---|---|
| Cut at hits | `Break has 8 slices, one at each hit: Break/1 to Break/8. They start at 0, 0.5, 1, 1.5, 2, 2.5, 3 and 3.5 beats`. In seconds, if the song doesn't know how many beats the recording has: `They start at 0, 0.21 ... seconds` |
| Equal parts | `Break has 8 slices, 0.5 beats each: Break/1 to Break/8`, or `0.21 seconds each` |
| Places by hand | `Break has 4 slices: Break/1 to Break/4. They start at 0, 0.75, 1.5 and 2 beats`, or `... seconds` |
| By hand, and the first place isn't 0 | `What's before 0.75 beats is in no slice` |
| By hand, an empty list | `Break isn't cut into slices now. It had 4` |
| `look`, for each slice | `slice 2 (i7) starts at 0.75 beats`, or `... seconds`. It says the frame today |
| More than 64 hits | `There are 90 hits. The 64 strongest are used` |
| Something lost its slice | `Kit/Sampler lost 2 entries of its samples, because their slices are gone: the ones on D2 and F2` |
| A setting is empty now | `Pad/Grains has no recording now, so it makes no sound` |
| It had slices, and a number now means another one | `Slices are numbered by where they start, so Break/3 is another slice now. What played a slice still plays the same one` |
| Nothing plays them yet | `Nothing plays them yet. In a sampler's samples, give each its own note: {"sample": "break/1", "lowest": "C2", "highest": "C2", "follow": "off"}` |
| Refused: cut and used in one step | `This step cuts Break, so it can't use Break/1 as well. Cut it in a step before this one.` |
| Refused: no hits | `There are no clear hits in Pad. Cut it in equal parts: "8 equal".` |
| Refused: not that many parts | `"100 equal" can't be Break.slices. Use "hits", 2 to 64 equal parts such as "8 equal", or a list of places such as [0, 0.75, 1.5].` In the first pull request, without `"hits", ` |
| Refused: `hits`, in the first pull request | `dawai can't find the hits in a sample yet. Use equal parts such as "8 equal", or a list of places such as [0, 0.75, 1.5].` |
| Refused: a place outside the recording | `Break is 8 beats long, so no slice can start at 9.5. Use places from 0 to just under 8 beats.` With several, it names the first |
| Refused: not a plain number from 0 up | `"1\|3" isn't a place in Break. Use beats from its start, as plain numbers, such as [0, 0.75, 1.5].` Or `Use seconds ...` |
| Refused: more than 64 places | `That's 80 places, and a sample can have 64 slices at most. Use fewer.` |
| Refused, only for hits: over ten minutes | `Break is 12 minutes long, and dawai can find hits in 10 minutes at most. Use equal parts such as "8 equal", or a list of places such as [0, 0.75, 1.5].` The length is rounded up, so 10 minutes and 5 seconds says 11 |
| Refused, only for hits: not loaded | `Break isn't loaded yet, so its hits can't be found. Try again in a moment, or use "8 equal".` |
| Refused, only for hits: file missing | `The file of Break is missing, so its hits can't be found. Use "8 equal", or ask the person where it is.` |
| Refused: changed meanwhile | `Break was changed while its hits were being found. Try again.` |
| Refused: removed meanwhile | `Break was removed while its hits were being found. look shows what's there.` |

**Its own tests**
- Drums made in the test, with known hits: each place is right, and each slice plays its own drum through a sampler.
- 8 equal, then 16 equal: the first 8 keep their ids, and what plays them stays.
- By hand, in beats and in seconds: each cut is on the right frame.
- Read the places from `look`, send them back, and nothing has changed. The same after `hits`, where the places are no round numbers.
- Move the second of four: only that slice goes, and the other three keep their ids and what plays them.
- 8 equal, then hits: the reply names exactly what lost its slice. One undo brings it all back.
- With #390 in: one edit records, cuts into `8 equal`, and plays the slices from a sampler. The same with `hits`. If that finds none, or fewer slices than a later step names, the whole edit is refused and the recording isn't kept. If this is built before #390, this test comes with #390.
- Someone changes a line of a list that plays a slice. An agent that hasn't seen that cuts again, so that the line would go: refused.
- One step that cuts a sample and names one of its slices is refused, in a setting and in a list, whichever name comes first.
- Someone puts a slice in a plain setting, such as grains'. An agent that hasn't seen that cuts again, so that the setting would be emptied: refused. `all_unseen_in` in seen.rs finds the lines of lists by itself, but not such a setting, because that stays and is only emptied.
- Someone changes or removes the sample while its hits are being found: the edit is refused, and nothing is half done.
- Each refusal in the table.

**Must stay true**
- Every place comes from one function that turns frames into the number shown, and one that turns it back. `look`, the replies and the list all use those.
- **Finding the hits never runs in the thread that has the song.** A minute of sound takes 0.12 s or more. It's worked out beside it, and the edit goes in when it's ready. Music and other edits go on.
- **The reply always says how many hits there are, and where.** That's how an agent notices false ones, and can ask for equal parts or give the places instead.
- It's an ordinary edit. All its steps happen or none, and what others changed is safe, as for any `set`.

**Rough approach:** `Song::cut` in crates/song/src/slices.rs already does the cutting, keeps what stays, and its facts say what went. This gives it the places. An edit is put together in a `SongDraft`, though, so that gets a `cut(sample, places)` of its own beside `take_out`, sharing the working out with `Song::cut`. Then it also sees a sample made earlier in the same edit. Ask builder-33 first, who made the draft. In `tools`, `values_of` in edit/step.rs keeps a sample's `slices` apart, as it does a node's lists, and `no_slices` in edit/values.rs goes. **The refusal of cutting and naming in one step has to be written:** `set` there does its lists one after the other, each on the song as the one before left it. So without a check, `break.slices` and `kit/sampler.samples` in one step would work or not by the order of their names. `look`'s line for a slice is in `sample` in look/others.rs. The cutting is a file of its own, edit/slices.rs.

Work the places out before the edit reaches the song, then check that the sample is still the same recording. For a sample recorded in the same edit, that's after its sound is made and before the edit lands, so take the sound from the render and not from the song.

**Known, and not to solve here:**
- Slices are numbered by their place, so after cutting again `Break/3` may be another one. What plays a slice follows the slice, not its number.
- Middle C is C4, 60, and that's a slice's own note. With `follow` on, a slice on C2 plays two octaves down. So a kit of slices has `follow` off, as the example in `edit`'s description does.

**Checks that prove it:** the tests above, and through real MCP: chop a recording at its hits, play the slices in a new order, chop finer, undo.

**Yes needed:** the chief architect. The line in `look` is builder-37's code: tell them who changes it. architect-5 has agreed the words: ask them if one changes.

**Needs:** the first pull request nothing more: `edit`'s second step is in main (#482). Hits also need #395 (finding them, in main now) and #189 (recordings reach the engine). A way to get a sample into the song, #390 or importing, is needed to try it for real.

Checked against main at 6aaa0a6, by reading.

Part of #2.
