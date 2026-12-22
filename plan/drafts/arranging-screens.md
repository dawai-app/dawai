# Arranging and editing: screen notes

**DRAFT: check against the core's design before using.**

Written by designer-1 for epic #3. Stopped part-way on 22 December 2026, when the owner paused the epic until the core's design is in.

**Unfinished**
- There is no mock-up. Nothing here has been drawn or tried, and the sizes are estimates.
- Nobody has confirmed that these are practical: architect-2 and the chief designer have the questions, but hadn't answered when this was saved.
- "What someone should see to say it's finished" isn't written for any piece.
- Exact words exist only where they're quoted below. Loading, failed and very full states are barely covered.

## Questions settled

These are my picks, sent to the lead and the architect. "Settled" doesn't mean agreed by them.

| Question | Answer |
|---|---|
| Where macro automation shows | In every track's lane menu, under "Shared by the whole song". One line per macro, the same whichever track is open. No new rows, because only the owner changes the layout |
| Whether clips can automate macros | No. Only their own track's settings |
| Tempo and signature changes | Edited from "122 bpm" and "4/4" in the top bar. Drawn as marks in one extra ruler row, which only appears when the song has a change after bar 1 |
| Which setting a lane shows | The lane's name is a menu. "Add lane" adds more |
| A clip's automation or the song's | One lane shows both. A "Song / Clip" switch picks which one you edit, and the other is faint |
| A hand taking over from automation | The line goes faint, a level line shows your value, and "Back to automation" appears by the lane and under the knob. It lasts until pressed, for each setting separately |
| Grid and triplets | One "Grid" menu that follows the zoom unless you choose |
| Managing tracks | "Add track" under the last track, a menu on each header, drag the name to reorder |
| Velocity | A strip of bars under the notes |
| Strong beats in 7/8 | Not marked. Only bars and beats |
| Step grid hits that are off the grid | Drawn at their true place |
| Landing on existing clips | The new clip wins. What's under it is trimmed, split or removed, as one undo |
| Touching fills with the same slice | They stay two. Each grabs the sound again at its own start |
| Clip launching and the song's automation and fills | They carry on under a launched clip |

## Still open

**For the owner, through the lead**
- Looping a stretch of the song while working on it. It isn't in product.md or the design, so it's left out here.
- Choosing the key ("F minor" in the top bar). No epic owns it.

**For the lead: clicks that differ from the clickable design.** The layout is the same.
- Clicking a clip only selects it. Double-click or Enter opens the track.
- Clicking a fill selects it. Delete removes it.
- Only the ruler jumps, and while playing the jump waits for the next bar.

**For the architect**
- Duplicating and deleting bars across all tracks, which moves everything later.
- If a person changes notes that an agent's waiting change also touches, does that change not land, with both told? And does a person's drag always count on release, even if the note was removed meanwhile?
- Waiting changes have to say which notes they add, change and remove, so the editor can draw them.
- Can a fill be drawn on a track with no Stutter effect? In the clickable design it can.

**For the chief designer**
- How selected things and the keyboard's place look on a timeline, where a raised background can't show.
- 12 px rows in the piano roll, below the 24 px minimum.
- Velocity as strength of colour, when brightness means sounding.
- A second row for the note tools below Clips and Sound, with that panel about 320 high instead of 282.
- Shared controls: messages with two buttons, a menu showing keys, a name edited in place, a two-way switch, a recording state, a notice inside an editor about an agent's change.

**With live playing (designer-5)**
- One shared "give back" control for a held setting. Their proposal: the word "Held" under the value, and a 24 px button saying "Back to 35%" or "Back to automation". I agree with it, and it replaces my own wording under the knob.
- The clip menu also needs their "Add player". Their draft is [on issue #5](https://github.com/dawai-app/dawai/issues/5#issuecomment-7971800508).

## Agreed with other designers

- **Live playing (designer-5):** the clips grid, empty slots, launch buttons and the "Launched" label are theirs. In an empty slot, double-click or Enter makes a one-bar clip and opens it without launching. A waiting jump shows on the ruler, in the next 8 bars and in About to land.
- **Mixing (designer-3):** I accepted their slot, 190 x 24 in the second row of Song's track header, for level, Mute and Solo. A closed row is 56 high. M and S are theirs.

## Screen notes so far

### One set of keys for everything

The same keys work on clips, notes, automation points, fills, sections and tracks. The "place" is one grid step on one row, moved with the arrows.

| Keys | What they do |
|---|---|
| Arrows; Cmd+Left/Right | Move the place; jump to the next edge |
| Shift+arrows; Cmd+A | Select more; select all |
| Enter | Open what's there, or add something |
| Option+arrows | Move the selected thing |
| Shift+Option+Left/Right | Change where it ends |
| Cmd+Up/Down | Velocity |
| Cmd+D, Cmd+E, Delete | Duplicate, split, delete |
| Cmd+C, X, V | Copy, cut, paste, also between Song and Clips |
| Cmd+R, Cmd+Enter | Rename, open the menu |
| Cmd+T | Add a track |
| +, -, 0 | Zoom in, zoom out, whole song |
| F | Go to the playhead and follow it |
| Escape | Leave a drag, a menu or the opened track |
| Cmd+Z, Shift+Cmd+Z | Undo, redo |

### Timeline
- **Clips:** drag to move, drag an edge to trim, Option-drag to copy. Double-click an empty lane for a one-bar clip. Drag along an empty lane to select bars.
- While dragging, the clip is drawn over its neighbours. They change only on release.
- Trimming hides notes and never deletes them. Pulling past the loop's end repeats it. A split keeps the pattern going across the cut.
- **Snapping:** things snap to the Grid. Hold Cmd while dragging to ignore it. A note moved only up or down keeps its timing. In a group, the one you hold snaps and the rest keep their distance.
- **Grid menu**, beside "Whole song": follow the zoom, bar, 1/2, 1/4, 1/8, 1/16, 1/32, off, and a Triplets tick.
- **Following:** while playing, the view turns pages with the playhead. It never turns during a drag, and it stops when you scroll away or edit, until F or play.
- **Sections:** a name at a bar that lasts until the next name. Click selects its bars on every track; drag its start to move it. Deleting a section removes only the name.
- **Bars menu:** "Duplicate these bars" pushes everything later along. "Delete these bars" closes the gap.
- **Ruler:** a click jumps to the start of that bar. While playing it waits for the next bar, with a dashed mark at the target. "You: jump to bar 33". A second click replaces it.

### Tempo and signature
- Clicking either in the top bar edits the one at the playhead, or adds one "From bar 21 on".
- A tempo change arrives at once or glides from the one before, drawn as a slope.
- A signature change always starts a new bar. Clips, sections and later changes stay with the music, so a bar can be left short, and is shown as short. This fits the chief architect's answer on issue #17.

### Tracks
- The menu: rename, duplicate, add a track after, move up, move down, delete.
- Deleting doesn't ask first. A message says what went, with Undo, and names what it affected: "Bass's compressor has lost its trigger."
- A new track's name is ready to type, and Sounds opens beside it. Until it has one: "No sound yet. Add one from Sounds."
- An empty song shows the ruler, "Nothing here yet" and "Add track".

### Notes and steps
- A track shows a step grid if its instrument names its pads, otherwise a piano roll.
- **Piano roll:** click to add, drag right to stretch it, drag a note to move it, drag its right edge for length, double-click to remove. Shift-drag selects. A click on empty space with something selected only clears the selection. It scrolls up and down, and opens at the clip's notes.
- **Step grid:** click a box to switch it, drag to paint. Boxes follow the Grid, 1/16 when it follows the zoom. Clicking a box clears every hit nearest to it.
- **Velocity strip:** in the step grid it shows the selected row. Selected notes move by the same amount.
- Drawing where there's no clip makes a one-bar clip. Editing one repeat of a loop changes them all.
- A clip has a loop length you can type. Shorter hides notes.
- **Note tools** act on the selected notes, or all if none are selected. Swing sets an amount, so pressing it twice doesn't add up. Transpose is added beside Octave up and Octave down. Octave and transpose are off for drum rows: "Drum rows have no octave."

### Copying between Song and Clips
- **Put in the song:** at the next bar, one loop long. Then: Put “Rolling” in the song, bars 22 to 25. [Undo] [Change]. Change sets the first bar and how many bars.
- **Copy to Clips:** the first empty slot in that track, or a new row. Then: Copied “Answer” to row 4 in Clips. The song keeps its own.

### Automation
- Song shows several lanes at once. Below Clips and Sound there's one at a time. Closing a lane only hides it.
- Where a clip's line wins, the lane says "Clip's line plays here". A clip's line repeats with its loop.
- In the grid's clips there's only the clip's line.
- Any knob's menu has "Show its automation".

### Record moves
- It writes into whichever line is playing: the song's, or the clip's if it has one. A launched clip with none gets its own.
- It writes only while you hold the knob. On release the old line carries on. One undo for each move.
- Nothing is written while paused. While on, it says "Recording moves", in red.

### Fills
- Drag along a row to draw one, drag its edge to resize, drag it to another row to change the slice. Delete or double-click removes it. One fill at a time: a new one wins over what's under it.
- They belong to the song, not to clips. Below Clips and Sound, the tab shows the song's bars around the playhead.

### An agent changing what you're editing
- **Waiting:** what will change has dashed outlines in the editor, with the agent's shape, name, what, when, and Cancel.
- **Just landed:** "Moss changed 4 notes", with Undo, for a few seconds. Your selection stays.
- **You changed the same notes first:** the waiting change doesn't land. "Not landed: you changed these notes first."
