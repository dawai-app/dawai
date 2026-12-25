Instruments lead: in the window, a person can't give a track a sound. "Find a sound" is off, and the Sounds tab says it isn't built yet. This builds its first part: a short list, with an Add button for each. It's the first piece of the sound browser (67 in the list on #2).

**Read first:** "Part 1: give a track a sound" in part 7 of [designer-2's spec](https://github.com/dawai-app/dawai/issues/2#issuecomment-7971757394), which says how it looks and behaves. This ticket wins where they differ. Then `crates/link/src/actions.rs`, `app/link/tracks.ts`, app/AGENTS.md and checks/AGENTS.md.

**Done when**
- The Sounds tab lists Saw, Tone, FM pair, Pluck, Kick, Metal noise and Noise, and below them the song's recordings.
- One press of Add gives the selected track that sound, if it has none. Otherwise it makes a new track with it, named after the sound, and selects it. The line at the top says which it will be.
- A track that has a sound is never changed.
- One undo takes all of it out again, the new track too.
- No sound is loud at the first press, and the seven are about equally loud.

**See it:** open a new song, press **Find a sound**, then Add beside Saw. Add a clip, write a note, press Play and hear it. Undo until the track is gone.

It's two pull requests by one builder: dawai's half, then the window's.

## 1. dawai's half: one new action

```
{ do: "add_sound"; as?: MadeUp; sound?: string; sample?: Ref; to?: Ref }
```

- Exactly one of `sound` (an id from the list below) and `sample` (a recording in the song). With `to` it goes on that track. Without it, a new track is made at the end. `as` is the track, either way.
- **The list goes to the window** with the nodes: `nodes` gets one more field, `sounds: { id: string; name: string; about: string; sort: "instrument" | "drum" }[]`, in the order below. An older window leaves it alone, so `VERSION` stays.
- **All of it is in a new file, `crates/link/src/sounds.rs`:** the list and what each one is made of. `actions.rs` only reads the fields and calls it. Nothing in `song`, `stage` or `dawai` changes. When #484 comes, its files take the list's place, and the window doesn't notice.

**What it does,** in one edit:
1. Without `to`: `add_track`, with `free_name` of the sound's or the recording's name ("Saw", then "Saw 2").
2. With `to`: refuse if the track has a sound (`Why::InTheWay`): "Track 3 has a sound already", "Add a new track instead". It has one if any of its nodes, not counting its own four, gives sound and takes none in. A Notes box counts, also an empty one. It also has one if another track is sent to it.
3. `add_node` with `is` "notes" in the track, called after the sound, with the settings below. Effects that are there already stay after it: `add_node` sees to that.
4. For a drum, one line in the box's `rows`: its name and its note.
5. `add_node` with the source in that box, at its level. For a recording it's a `sampler`, with one line in its `samples` that has the recording.

| id | Name | `about` | Sort | Notes box | Source, and its level to begin with |
|---|---|---|---|---|---|
| `saw` | Saw | Bright and buzzing | instrument | as it is | `saw`, -16 dB |
| `tone` | Tone | Plain and smooth | instrument | as it is | `tone`, -18 dB |
| `fm` | FM pair | Bells to metal | instrument | as it is | `fm`, -18 dB |
| `pluck` | Pluck | A plucked string | instrument | as it is | `pluck`, -12 dB |
| `kick` | Kick | Drum | drum | `until` The end, row Kick on 36 | `kick`, -8 dB |
| `metal_noise` | Metal noise | Hi-hat | drum | `until` The end, row Metal noise on 42 | `metal_noise`, -8 dB |
| `noise` | Noise | Hiss hit | drum | `attack` 0.1 ms, `decay` 150 ms, `sustain` 0 %, `release` 150 ms, row Noise on 38 | `noise`, -14 dB |
| a recording | its own | | | `attack` 0.1 ms. Shorter than 2 seconds: `until` The end | `sampler`, -9 dB |

- "As it is" means nothing is set. The same goes for every setting that isn't named here.
- Noise never ends by itself, so it doesn't get `until` The end. Its box makes it fall.
- **The levels are a first guess, by reading.** Measure each once, as one note of half a second at velocity 127, on C4 for an instrument and on its own row for a drum. Set the levels so each is as near to -18 LUFS as it can be, but no peak goes over -13 dB for an instrument (so four notes at once still stay under full level) or -6 dB for a drum. The peak wins. Put the seven numbers in the pull request.

**Its own tests, few:**
- In `link`: every one of the list goes on a new track and on an empty one, and what's made is valid. A track with a sound refuses, and so does one that's sent to. A track with only an effect keeps it, after the new sound. One undo brings the song back as it was.
- In `crates/dawai/tests/`: the measuring above, for all seven, in one test. It holds the two peaks, and 3 dB either side of the loudness the builder ended with. `one_note.rs` plays one note already.
- An example in `crates/link/messages/`, and `sounds` in `dawai-nodes.json`.

## 2. The window's half

- **`app/views/sounds.tsx`,** new: the tab, from `List`, `Day` for its headings, `Row` and `Button`. `Frame` in `frame.tsx` shows it where "The sound browser isn't built yet" stands.
- **`app/link/`:** `addSound` beside `addTrack` in `tracks.ts`. It asks for the one step above, then gives the notice with Undo: "Track 3 now plays Saw." or "Added the track Saw." The list comes from `known()`.
- **`findSound` works,** so take it out of `NOT_YET`. It opens the tab and puts the keyboard on the first row. "/" does the same, and Escape goes back to where the keyboard was. "/" is in `keys.ts` already. While someone types in a field, it's only a character.
- **A Find a sound button** in the Sound tab of a track that has no sound.
- **The top line** follows the selected track, by the same rule as step 2 above. dawai has the last word: if it refuses, its reason stands under the row, and nothing was added.
- **A new track is selected,** but its name isn't opened for typing: it has a good one, and the keyboard stays on the row.
- `gallery/` and `link/pretend.ts` stay as simple as they are: pretend makes a track with a box, or a box on the track.

**Its own tests, few:** one screen test with `problems(page)` in these states: no tracks, an empty track selected, a track with a sound selected, no recordings, 200 recordings with long names, refused. One that adds from the keyboard alone and undoes it.

**Not in this ticket,** though the spec's drawing or its states have it:
- "Missing" on a recording: the window isn't told yet. #487 brings that. Until then the track is silent.
- Who changed the track just now: dawai's own refusal is enough.
- Effects, search, trying a sound, importing, ready-made sounds. They're the next parts.
- Agents don't get these seven by name. They can make each one already, and #484 gives both the same list.

**Must stay true**
- The window never works out what a sound is made of. dawai does.
- No first press is loud.
- It's one edit, so all of it is added or none of it.

**Checks:** `./check quick` by the builder, the full check by the reviewer. No planted faults, and no long random runs.

**If something here turns out wrong:** say so here and ask architect-3. A different level or word needs no asking.

**Needs:** nothing that isn't in main. #1005, #1006 and #173 come after it.

**Builder: sonnet.** `link` and the app aren't core, and the measuring is a test alone. **Yeses:** the chief architect's for the first pull request (the action, `sounds` in `nodes`, and the levels). designer-2's for the second.

Checked against main at 304be8a5, by reading. Nothing was run: no level here has been measured or heard.

Part of #2.
