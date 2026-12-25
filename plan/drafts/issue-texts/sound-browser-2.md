Instruments lead: the Sounds tab also lists dawai's effects, and one press puts one on the selected track. It's the second part of the sound browser (69 in the list on #2), after #1009.

**Read first:** #1009 and what it brought: `crates/link/src/sounds.rs` and `app/views/sounds.tsx`. Then part 7 of [designer-2's spec](https://github.com/dawai-app/dawai/issues/2#issuecomment-7971757394). This ticket wins where they differ.

**Done when**
- The Sounds tab has three headings: "Instruments" (the seven, until now "Comes with dawai"), "Effects" with the twelve below, and "In this song".
- One press puts the effect last on the selected track, before its level. Everything on the track goes through it.
- One undo takes it out again, and the sound is joined up as before.
- No effect makes a track suddenly loud when it's added.

**See it:** select the bass in First song, add Echo and hear it, move it earlier with its menu (from the ticket before this one), and undo both.

## dawai's half

- **No new action.** `add_sound` from #1009 takes an effect's id too. `sort` in the list can now also be `"effect"`.
- For an effect, `to` has to be there: "An effect needs a track", "Select one first". It's never refused because the track has a sound, and a track without one takes it too.
- It's one `add_node` in the track, called by `free_name`: "Echo", then "Echo 2". Every setting is where the node starts.

| id | Name | `about` |
|---|---|---|
| `filter` | Filter | Darker or thinner |
| `echo` | Echo | Repeats in time |
| `room` | Room | Reverb, small to huge |
| `drive` | Drive | Warm to broken |
| `compressor` | Compressor | Evens out loudness |
| `chorus` | Chorus | Thicker and wider |
| `phaser` | Phaser | Sweeping swirl |
| `eq` | EQ | Bass and treble |
| `width` | Width | Narrower or wider |
| `gate` | Gate | Cuts what's quiet |
| `stutter` | Stutter | Repeats while switched on |
| `limiter` | Limiter | Holds a ceiling |

Not listed: Multiply, which only makes sense once something is connected to it, Delay, which plays only the later sound and seems to do nothing by itself, and Level.

**EQ, Width and Stutter change nothing until they're turned or switched on.** That's fine, but Stutter's box has to show its `hold` as a switch that works. Look whether it does today. If a box can't switch it yet, say so here before building more: Stutter is then left out until it can.

## The window's half

- The headings and rows, made as those of #1009 are.
- **A dim line under "Effects"** says where one goes, and follows the selection: "At the end of Bass". With no track selected it says "Select a track first.", and each Add is off.
- The notice: "Added Echo to Bass. **Undo**". On a track without a sound its box says "Not connected", as such a box does today, until there's a sound.
- The new box is chosen in the Sound view and the Sound tab, if one of them is open. The keyboard stays on the row.

**In this ticket it always goes last.** The spec also has "After Filter on Bass", for a chosen box. That comes with adding in the patch (33 in the list on #2): today each view keeps its own chosen box, and the panel knows of none. Until then Move earlier and Move later put it where it should be.

**Its own tests, few**
- In `link`: each of the twelve goes on a track with a sound and on one without, in the right place, and one undo brings the song back as it was. Without `to` it's refused.
- Beside #1009's measuring: a saw through each of the twelve comes out at most 6 dB louder than it went in. One that doesn't is brought down here with a setting of its own, and the pull request says which.
- The screen test of #1009 gets two more states: no track selected, and an effect added.

**Not in it:** controls such as an LFO (they move nothing until they're connected, which comes later), search, and trying.

**Must stay true:** it's one edit, and the window never works out where the effect is joined.

**Checks:** `./check quick` by the builder, the full check by the reviewer. No planted faults.

**If something here turns out wrong:** say so here and ask architect-3. A different word in the list needs no asking.

**Needs:** #1009, and remove from #1005's first piece, so that nobody is stuck with an effect.

**Builder: sonnet,** best the same one. **Yeses:** the chief architect's for `sounds.rs`, designer-2's for the screen.

Checked against main at 304be8a5, by reading. Nothing was run.

Part of #2.
