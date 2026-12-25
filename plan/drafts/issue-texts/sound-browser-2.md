Instruments lead: the Sounds tab also lists dawai's effects, and one press puts one on the selected track. It's the second part of the sound browser (69 in the list on #2), after #1009.

**Read first:** #1009 and what it brought: `crates/link/src/sounds.rs` and `app/views/sounds.tsx`. Then part 7 of [designer-2's spec](https://github.com/dawai-app/dawai/issues/2#issuecomment-7971757394). This ticket wins where they differ.

**Done when**
- The Sounds tab has a heading "Effects", between "Comes with dawai" and "In this song", with the twelve below.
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
| `eq` | EQ | Bass, middle and treble |
| `drive` | Drive | Warm to broken |
| `compressor` | Compressor | Evens out loud and soft |
| `gate` | Gate | Cuts off the quiet parts |
| `limiter` | Limiter | Keeps it under a ceiling |
| `echo` | Echo | Repeats in time |
| `room` | Room | From a small room to a hall |
| `chorus` | Chorus | Thick and swaying |
| `phaser` | Phaser | Hollow, and sweeps when moved |
| `width` | Width | Wider or narrower |
| `stutter` | Stutter | Repeats a slice while held |

Not listed: Multiply, which only makes sense once something is connected to it, Delay, which plays only the later sound and seems to do nothing by itself, and Level.

**EQ, Width and Stutter change nothing until they're turned or held.** That's fine: the box is there to turn.

## The window's half

- The heading and its rows, made as those of #1009 are.
- The line at the top is about sounds. Each effect's Add says where it goes, on hover and read aloud: "Add Echo to Bass".
- With no track selected, Add is off: "Select a track first."
- The notice: "Added Echo to Bass. **Undo**". On a track without a sound: "Added Echo to Bass. Nothing makes a sound there yet."
- The new box is chosen in the Sound view and the Sound tab, if one of them is open. The keyboard stays on the row.

**It always goes last, never after the chosen box,** though the spec says so. The panel doesn't know which box is chosen, and Echo, Room, Limiter and Stutter can't go inside a Notes box at all. Move earlier and Move later put it anywhere else.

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
