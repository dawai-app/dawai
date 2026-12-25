Instruments lead: a sound file dropped on the window becomes a recording in the song. This is the window's side. dawai's side comes first, in a ticket of its own (71 in the list on #2). This is 70.

**Read first:** "Import (L)" in part 7 of [designer-2's spec](https://github.com/dawai-app/dawai/issues/2#issuecomment-7971757394). This ticket wins where they differ. Then the ticket for dawai's side and what it brought in `app/link`, `onDrop` in `app/views/window.tsx`, `app/views/sounds.tsx` from #1009, and app/AGENTS.md.

**Done when**
- A sound file dropped on a track that has no sound gives it a Sampler with that recording.
- Dropped anywhere else in the window, it goes into the song, and stands under "In this song" in the Sounds tab.
- **Import a file…** in the Sounds tab does the same as the second, for someone who can't drag.
- A file that can't come in says why, and the others still do.
- Nothing that's dropped ever opens in place of dawai's window.

**See it:** drop a drum hit on an empty track, write a note, press Play and hear it. Undo once, and the track is empty again.

## What to do

- **What's under the pointer** decides, and `DropHere` says it while the file is still held: "Add a Sampler with it" over a track without a sound, or else "Import". It's the rule for "has no sound" from #1009.
- **One edit for each file:** `add_sample`, and on such a track `add_sound` with that sample after it. Several files dropped at once are one group, so one undo takes them all back.
- **Several on a track without a sound:** the first goes on the track, the rest into the song.
- **One after another.** Each has its row under "In this song" with `Progress` and Cancel. If the Sounds tab isn't open, it opens. The keyboard stays where it was.
- **If the track has a sound by the time the file has come,** the file goes into the song and nothing else happens to the track.
- **Notices, with Undo:** "Imported rain on tin.", "Track 3 now plays rain on tin.", or "Imported 12 files." If the song has it already: "rain on tin is in this song already."
- **Failed:** a `Refusal` in its row, with dawai's reason: "notes.pdf isn't a sound file."
- **A folder** can't come in: "Drop the files in it, not the folder."
- **What a drop must not do.** `window.tsx` catches one already while the window is up. Look whether that's also so while dawai is opening, when it's away, and when it has stopped. Words dragged into a field stay the field's.

**Its own tests, few:** one screen test with `problems(page)`: held over an empty track, over a track with a sound, coming in, failed, 30 files at once. One that drops a file in every state the window can have, and sees that the page is still there. One that imports from the keyboard with the button.

**Not in it:** dropping on a Sampler, on a kit or between boxes, renaming and removing a recording, "Missing", and putting back a lost file. Those are 42 and 44 in the list on #2.

**Must stay true:** the person's file is only read. Without a Cancel or a refusal, no file is lost on the way without a word.

**Checks:** `./check quick` by the builder, the full check by the reviewer. No planted faults.

**If something here turns out wrong:** say so here and ask architect-3.

**Needs:** dawai's side of this, and #1009.

**Builder: sonnet.** **Yes:** designer-2's.

Checked against main at 304be8a5, by reading. Nothing was run. The arranging lead found the gap.

Part of #2.
