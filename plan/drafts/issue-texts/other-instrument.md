Instruments lead: a person puts another instrument on a track from the Sounds tab, and keeps its clips, its effects and its automation on those.

**Where this came from:** the arranging lead's architect found the gap on 25 December 2026. With Bass selected, "Add" makes a new track. To change Bass's sound you had to know to remove its box in Sound first, and trying three sounds meant doing that three times.

**Read first:** "Swapping a track's instrument" in plan/song-format.md, `swap_instrument` in `crates/song/src/actions/swap.rs`, `add_sound` in `crates/link/src/sounds.rs`, `put_sound` in `crates/song/src/actions/sound.rs`, and `app/views/sounds.tsx`.

**Done when**
- With a track selected that has a sound, each instrument, drum, starter sound and recording in the Sounds tab also has **Use**, which puts it on Bass. **Add** still makes a new track.
- Bass's clips and effects stay. What went is said.
- One undo brings the old sound back whole. Nothing is suddenly loud.

**See it:** select the bass in First song while it plays, and try Saw, Pluck and Clap on it, one after another. Undo three times.

## The core's half

`swap_instrument` puts in one node, with a box round it at most. The Sounds tab's sounds are more than that: a Notes box with settings of its own and a named row, a recording, or a file with many nodes. So let what comes in be made by whoever asks:

- Split what's there in two. The first half takes the old instrument out and remembers what its sound went into. The second joins what's new to that.
- In between, a function that's given does the adding, on a track that has no sound now. Whatever it joined up by itself is then joined to what the old sound went into. All of it goes through `whole`, so it all happens or none.
- `swap_instrument` for agents uses the same, and does what it does today.
- If another track is sent to this one, the track still counts as having a sound for `add_sound`. Here that's no reason to refuse.

## The connection

`add_sound` gets `instead?: true`, only with `to`, and never for an effect. Without it, a track that has a sound is refused as now. What went is in `outcome`: the boxes that went with the old sound, if they aren't there yet, and `lost_trigger` as now.

## The window

- The second button on a row says **Use**, because the rows have no room for a track's name. On hover, and to a screen reader, it's "Use on Bass". It's there only while the selected track has a sound. On a track without one, Add does that.
- While it's there, the line at the top says "Use puts it on Bass. Add makes a new track." in place of "Adds a new track".
- The keyboard stays on the row, so the next one can be tried at once.
- The notice: "Bass now plays Saw, through the effects it had. **Undo**" If other tracks lost a trigger it adds: "Pad's Compressor lost its trigger."
- If the new sound is a drum on one note, and the track's notes are on others, it adds: "It only plays C2, and Bass has other notes." Otherwise it's just silent, and nobody knows why.

**Its own tests, few**
- In `song`: a sound of several nodes in place of one, of two layers, and of one that went two ways. What stays, stays joined up. One undo brings back the song record for record.
- In `crates/dawai/tests/sounds.rs`: each sound in the place of each other one is about as loud as it is on a new track.
- One screen test with `problems(page)`: no track selected, one without a sound, one with, and refused.

**Not in it:** trying a sound without changing the song (#190), and changing one box for another.

**Checks:** `./check quick` by the builder, the full check through the queue. No planted faults.

**If something here turns out wrong:** say so here and ask architect-3.

**Needs:** nothing that isn't in main.

**Builder: opus,** because it's in `song`. **Yeses:** the chief architect's, for the core and `instead`, and designer-2's.

Checked against main at acc5c4b8, by reading. Nothing was run.

Part of #2.
