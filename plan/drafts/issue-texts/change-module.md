Instruments lead: a person puts another module in a box's place: a Tone for the Saw, an EQ for the Filter. It's 80 in the list on #2, a piece of building a sound from basic parts by hand.

**Read first:** "Swapping a node" in plan/song-format.md, `swap` in `crates/song/src/actions/swap.rs`, `crates/tools/src/edit/swap.rs`, which does it for agents, and #1396 and what it brought.

**Today:** the core can do it and agents use it. By hand you have to add the new one, connect it as the old one was, and remove that.

**Done when**
- A box's menu has **Change to…**, with the modules that can take its place.
- What fits stays: its place, its cables, what moves it, its automation. What didn't fit is said.
- It's never suddenly louder. One undo brings the old one back.

**See it:** in a sound with a Saw, a Filter and an envelope on its Cutoff, change the Saw to a Tone while it plays, then the Filter to a Drive. The notice says what the Drive had no place for. Undo both.

## dawai's half, in `crates/link`

**One new action:** `{ do: "swap_node"; id: Ref; is: string }`. It's the song's `swap`.

- **Its name:** one that still has the name of what it was, such as "Filter" or "Filter 2", gets the new one's by `free_name`. A name that someone gave it stays.
- **How loud a source is:** `level` stays by the song's rule, and that isn't safe: a Saw in a Pluck's place would be far louder. So for two sources in `SOUNDS`, the new `level` is **as loud as the old one was**, by each sound's measured loudness at its level in `SOUNDS`. **But it's never above the new sound's own level in `SOUNDS`,** because a Pluck or a Metal noise is mostly peak and would clip. That holds for one that had been turned up, too. It stays within what `level` may be. When only one of the two is in `SOUNDS`, the new one gets the lower of the level that's there and the one it begins at when it's added. (Corrected on 26 December, after builder-239 measured the first rule: a Saw for a Pluck came out 10.6 LU louder.)
- **Changing back and forth doesn't make it quieter each time.** Pluck, Saw, Pluck ends where it began. Saw, Pluck, Saw ends quieter once, and stays there after that. That's why the limit is one fixed level for each sound, and doesn't move with the old one's.
- What had no place is in the answer's `outcome` already, as `cleared`.
- Refused as the song does: a source for an effect, a Notes box for something else, a track's own.

## The window's half

- **Change to…** opens the panel of "+ Add", with the search and only one group: the same sort as the box. There's no "Goes in". The one that's there now isn't listed, nor is a Notes box. What can't be in a Notes box is faded as there.
- A Notes box, the Mixer and a send don't have "Change to…".
- The notice: "Filter is a Drive now. **Undo**" If something went: "Filter is a Drive now. Cutoff and what moved it are gone. **Undo**" More than two are counted: "4 settings are gone."
- The box keeps its place, and stays chosen.

**Its own tests, few**
- In `crates/dawai/tests/`, with the real nodes: each source of `SOUNDS` in the place of each other one is at most 6 LU louder than what was there, and peaks no higher than it does by itself when it's added. Changed back and forth three times, the level after the second and third time is that after the first. A curve and an envelope on `level` stay.
- An envelope on a filter's Cutoff goes when a Drive comes, is told, and is back after one undo.
- One screen test with `problems(page)`: from the keyboard, in a Notes box and outside one, and refused.

**Not in it:** another instrument for the whole track. That's #1238.

**Must stay true:** the window never works out what stays.

**Checks:** `./check quick` by the builder, the full check through the queue. No planted faults.

**If something here turns out wrong:** say so here and ask architect-3.

**Needs:** #1396.

**Builder: sonnet.** **Yeses:** the chief architect's, for the action, and designer-2's.

Checked against main at acc5c4b8, by reading. Nothing was run.

Part of #2.
