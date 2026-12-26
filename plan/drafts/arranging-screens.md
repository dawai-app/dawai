# Arranging and editing: screen notes

**DRAFT.** Checked on 23 December 2026 against main at `fb25d92`: look.md, core.md, song-format.md, tools.md, app/look and app/views. By designer-1, for epic #3.

- **Drawn:** all four parts, as mock-ups you can try. The last section says how to open them, and what isn't in them.
- **Waiting for a yes:** architect-2 on the parts marked (A). The chief designer has answered the [list at the end](#for-the-chief-designer).

## What changed because of main

- **Kept:** the one set of keys (now in `look/keys.ts`), selecting and moving clips, landing on clips, trimming, the Grid menu, the velocity strip, lanes and the Song / Clip switch, macros in every track's menu, Put in the song, Copy to Clips, the track menu.
- **Changed:**
  - An agent's waiting change comes forward with yours. Yours doesn't stop it.
  - A tempo change says "jump to it" or "glide to it", because that's what the song stores.
  - Undoing Record moves takes back the whole pass, on to off.
  - Touching fills join into one catch.
  - Undoing the move also gives a held setting back. "Back to the song" doesn't: it's only about clips.
  - If someone removes what you're dragging, the drag ends and says who.
  - Master's settings are in every track's lane menu, so Master needs no row in Song. The owner's design has none.
  - A clip has a loop length but no loop start.
- **Dropped:** duplicating and deleting bars, "Not landed: you changed these notes first", and my own selected look and message controls, because the shared ones do it.
- **New:** choosing the key.

## Selecting and snapping

The keys are in [keys.ts](../../app/look/keys.ts), the same for clips, notes, points, fills and sections.

- **The place** is one Grid step on one row, drawn as four corners. Selected things have a solid pale edge.
- **Click** selects, and Shift-click adds. A click on empty space clears the selection.
- **Dragging:** a draft is drawn over the song. Escape drops it, and letting go makes one edit. Option while dragging copies.
- **Snapping** is to the Grid. Cmd while dragging ignores it. A note moved only up or down keeps its timing. In a group, the one you hold snaps and the rest keep their distance.
- **Grid menu:** Follow the zoom, 1 bar, 1/2, 1/4, 1/8, 1/16, 1/32, Off, and a "Triplets" tick. Following the zoom goes no finer than 1/16. In Song it's beside the ruler, with "Whole song" after it, and keeps one width, so neither moves under the pointer (#277). It's also at the end of the note tools everywhere. It's one choice for all views. Its button says what's in use: "Grid: 1/16".

## The timeline

- **Loop selected bars:** L loops exactly those bars, and turns the loop off if it's already on them. Right-click inside them, also on a clip there, or Cmd+Enter: a menu: "Loop these bars", ticked while they loop, then Duplicate, Copy, Delete, "Insert empty bars before" and "Delete and close the gap". The selection stays.
- **Zoom:** pinch, Cmd-scroll, or + and −. 0 or "Whole song" shows everything: the last clip and its 8 empty bars, and any more the playhead has reached. "Whole song" shows whenever you're zoomed in, not only with a track open.
- **Scroll:** sideways and down. The ruler and track names stay put. There are always 8 empty bars after the last clip, for the next one. Playing carries on in silence past them, and 8 more come each time the playhead reaches the last one, so the whole song isn't drawn smaller at every bar. They go when the playhead comes back.
- **Following:** while playing, the page turns with the playhead, but never during a drag. It starts with the bar that's playing. Scrolling away, zooming in on something else or editing stops it, until F or Play.
- **The way back (#277):** whenever the playhead is out of view, playing or paused, a small button sits at the ruler's edge on the side it went: "‹ Bar 17" or "Bar 17 ›", with a line in the playhead's colour at the edge. It does what F does. Pointing at it says "Follow the playhead (F)". The ruler ignores the second click of a double click, so the music never jumps.
- **Bars** can differ in length, and a short bar is drawn short. Bar numbers thin out before they touch. When every bar has one, the bar you're partway through has its number at the left edge, until the next one would touch it or the way back is there.
- **The ruler:** click a bar number to jump to the start of that bar. The sections' row above them doesn't jump. While playing it waits for the next bar: a dashed line with "Next bar" at the target, and "jump to bar 33" in About to land, with Cancel. A second click replaces the first. Paused, it's at once.
- **Clicking a lane never jumps.**

## Clips on the timeline

- Click selects. Double-click or Enter opens the track at that clip. Double-click on an empty lane makes a one-bar clip.
- **Move:** drag, also to another track, or Option+arrows. If the clip's automation doesn't fit the new track, it's left out, and the notice says so: "Moved to Lead. Its Filter: Cutoff automation didn't fit and was left out." [Undo]
- **Trim:** drag either edge, or Shift+Option+Left/Right for the end. It hides notes and never deletes them. A clip under 21 px wide has no edges to drag, so it can still be moved; zoom in to drag them. Pulled past its loop, the clip repeats, with a notch at each repeat. When repeats are under 20 px apart, the notches go.
- **Split:** Cmd+E at the place, or at the playhead if there's no place. The pattern carries on across the cut. The second part is then selected. If the clip has a player: "Split “Rolling”. Its player, Hat variations, stays with the first part." [Undo], or "Its 2 players stay with the first part." With none, nothing is said. If the place or playhead isn't inside the selected clip: "“Rolling” can only be split somewhere inside it. Put the place or the playhead there."
- **Landing on another clip:** the one you put down wins. What's under it is trimmed, split or removed, as one undo. During the drag, the clip is drawn over them in its resting colour, because it isn't sounding there yet.
- **Selecting bars:** drag along an empty lane, or choose **Select its bars** (Cmd+A) in a section's menu for its bars on every track. The keyboard then goes to the first track. Copy, cut, paste and Delete act on the clips in those bars, trimming those at the edges. Nothing later moves.
- **Copied bars (#1236):** Duplicate brings the tracks' automation and fills along, and so does Paste back on the same tracks while the clips are as they were when copied. What's on no track comes only with every track selected. Otherwise only the clips come: "Pasted the clips. The automation in those bars wasn’t copied." (or "fills … weren’t", or "automation and fills … weren’t"), with Undo.
- **Bars in or out of the whole song (#1235):** "Insert empty bars before" puts in as many as are selected, and selects them. "Delete and close the gap", and "Delete with its bars" in a section's menu, take them out. All three are about every track: "Added 4 bars at bar 17, on every track." or "Removed bars 17–20 on every track.", each with Undo.
- **Pasting into a song with too few tracks:** "Pasted 4 of 6 clips. There’s no track below “Pads” for the rest." [Undo] (#779).
- **Removed while you drag an edge:** "Moss removed “Rolling”, so it wasn't trimmed." [Undo theirs].
- **Bars keep the song's automation and fills.** Only if there are some, Delete says: "Deleted the clips in bars 17–24 on 2 tracks. The song's automation and fills there stay." [Undo]. It names only what's there. Cut says the same, starting "Cut the clips". Copying, and moving one clip, say nothing about it.
- **Clip menu:** Open, Rename, Duplicate, Split, Copy, Copy to Clips, Add player, Delete.
- **Narrow clips,** under 28 px, show no name. It shows when you point at them.

## Sections

- A name at a bar, lasting until the next. Drag its start to move it. The music doesn't move.
- **A click in the row** chooses the place there, a whole bar, and never jumps. On a section's name it chooses that section. Only the bar numbers below jump.
- **Double-click, or Enter at the place:** on a section's name, or in the bar where one starts, it renames that one. On any other bar it adds one there, also inside another section, which then ends there. Cmd+R renames too. Delete removes only the name.
- **Typing the name** is as everywhere else: Enter or a click elsewhere keeps it, and Escape doesn't. A new section starts with an empty name and isn't in the song until its name is kept. With no name, nothing is added, and a rename keeps the old name.
- **Dropped where another one starts,** it takes that one's place: "“Verse” took the place of “Drop” at bar 17." [Undo].
- With no sections the row says "Double-click to name a part of the song".

## Tempo, signature and key

One button in the top bar, "122 bpm  4/4  F minor", opens one panel with all three, for what's true at the playhead. When the window is narrow it shows only the tempo.

- **Tempo:** 20 to 400. If the song's tempo changes, the panel says "From bar 17" and says what comes next, "At bar 21: 140 bpm", with "Jump to it / Glide to it".
- **Signature:** top 1 to 32, bottom 1, 2, 4, 8, 16 or 32. "Notes stay where they are. Only the bar lines move."
- **Typing a tempo, or the signature's top number,** takes effect on Enter or on leaving the field, also by closing the panel with a click elsewhere. Otherwise typing 200 would first play at 20. Escape puts the old number back and leaves the panel open. A second Escape closes it. Menus and "Jump to it / Glide to it" act at once.
- **A number that can't be used** changes nothing. After Enter the field says "From 20 to 400", or "From 1 to 32", and waits. On leaving it, the old number comes back. It doesn't say so while you're still typing.
- Both have "Change from bar 21" (the next bar line) and "Remove this change", except for the one at the start. The panel then shows the new change. While you play on, it stays on the place you opened it for.
- **In the ruler:** changes after bar 1 get a row of their own under the bar numbers, such as "7/8" and "90 bpm". A glide is a slope between two. Click one to open the panel for it, drag it to move it. With no changes the row isn't there. Where two marks are too close, the first shortens to "4/4 …", then to only its edge.
- **A panel opened from a mark sits under that mark.** The top bar's button opens its own, for the playhead.
- **A mark dropped where another of its kind is** takes its place: "7/8 took the place of 4/4 at bar 17." [Undo], or "140 bpm took the place of 90 bpm at bar 17." With both at once: "7/8 and 140 bpm took the place of 4/4 and 90 bpm at bar 17." If clips are then off the bar lines, the same notice goes on to count them. A tempo and a signature at one bar are one mark and move together.
- **Nothing replaces the start.** A mark dropped on bar 1 goes back, and a notice says "The signature at the start can’t be replaced. Change it in the panel instead." Or "The tempo at the start …".
- If clips then start off a bar line, a notice counts them: "3 clips no longer start on a bar line." [Undo]
- A change may leave the bar before it short.
- While the tempo glides, the top bar shows the tempo now, in whole numbers so it counts and doesn't flicker.
- Opening the panel puts the keyboard in the tempo field.
- **Key:** one of 12 notes, and one of seven modes, major and minor first, in two menus, or "No key". The core allows nothing else. With none, the top bar says "No key". "Agents and players go by this. Your notes don't change." The black keys' names in the first menu change with the mode, so it says F♯ minor and G♭ major: the spelling with the fewest sharps or flats (the table is on #158). With no key the second menu goes, and it says "Agents and players choose their own notes."

## Tracks

- **"Add a track"** sits under the last track in Song, and Cmd+T works everywhere. Its name is ready to type, and Sounds opens beside it. Until it has a sound, it says "No sound yet. Add one from Sounds."
- **Track menu,** from a small button that shows when you point at or focus the header (its room is always kept), a right-click, or Cmd+Enter: Open, Rename, Duplicate, Add a track after, Move up, Move down, Delete. The keys it shows work when the track's name has the focus. Moving keeps the focus on the name.
- **Reorder:** drag the name. A line shows where it will go, and the moving track's name area has a selected thing's pale edge. Option+Up/Down does the same.
- **Delete** doesn't ask. The notice says what it did, only the parts that are true, with Undo: "Deleted Kick and its 6 clips. Bass and Chords lost their trigger." "Hats now goes nowhere, so it's silent."
- **Duplicate** copies the clips, sound, sends and trigger. The copy, like any new track, takes the first colour no other track has, then the next in turn. What other tracks send to it, or trigger from it, stays with the original. Players aren't copied: "Duplicated Bass as Bass 2. Its player, Hat variations, wasn't copied." [Undo]. With more: "Its 2 players weren't copied." With none, only the first sentence.
- **Header:** 24 px for the name and launch buttons, then 24 px for level, Mute and Solo (mixing). The same open or closed.

## The note editor

The same one in Song and below Clips and Sound.

- **In Song** it's in a panel at the bottom, not inside the timeline (#1163). A track's name opens it on that track; "Close", Escape or the same name again closes it. Its tabs are Notes, Sound, Automation and Fills. It shows the selected track. The timeline doesn't zoom or jump.

- **Which kind:** a step grid if the track's Notes box has rows, otherwise a piano roll. With no Notes box: "This track has nothing that plays notes. Add a sound from Sounds."
- **Piano roll:** 12 px rows. It scrolls up and down, and opens at the clip's notes. A strip of keys, with each C named, sits left of the first beat, so it never covers a note. For drums it holds the row names. Pressing there plays that note, without changing the song.
- **Add:** click an empty place, and drag right to make it longer. A new note is as long as the last one. With something selected, the first click only clears the selection. The new note isn't selected: the place goes to it, so the next click adds another, and Delete removes the note at the place when nothing is selected.
- **Change:** drag to move, drag either end for length, double-click or Delete to remove. Shift-drag selects a box, and Shift-click adds a note or takes it out. At the edge of the loop, or the highest or lowest pitch, a drag and the arrows just stop.
- **Removed while you hold it:** the drag ends and nothing is said. If only other selected notes go, the drag carries on. A change that's refused names the clip: "“Rolling” wasn’t changed." and why.
- **Same start, same pitch:** the song allows one, so the note you put down replaces the other.
- **Repeats** of the loop are all shown, with a line between them. Editing any one edits them all.
- **Where there's no clip,** adding a note makes a one-bar clip, shorter if another clip is close. A click on an empty place on a track's lane in Song lets go of its clip, so Notes shows what's heard.
- **Loop length:** "Loop 4 bars", a number field beside the clip's name. In a narrow window, names give way to it, and the bar doesn't wrap. Shorter hides notes past the end, and longer shows them again. A longer loop also makes a clip in the song longer, if it played its loop exactly once, up to the next clip (#1233). Under Song, what of its loop a shorter clip never plays is dimmed: "Not played: the clip is shorter than its loop." (#1237). From 0.01 to 64, parts of a bar included; a number that can't be used says "From 0.01 to 64" after Enter, as the tempo does. "2 bars" is read as 2. Words with no number say "Type a number of bars, such as 4". Clicking away from a number that can't be used brings the old one back, and the words stay; so too for tempo and beats in a bar.
- **Step grid:** click a box to switch it, drag to paint or clear. Boxes follow the Grid, 1/16 when it follows the zoom, and there are none where one would be under 7 px. A hit is drawn at its true place, so swing shows. Clicking a box clears every hit nearest to it. Notes on no row get a last row, "Other notes", so nothing is hidden (A). A drag stays on the row where it began. "Other notes" can be cleared but not added to. With no boxes a press does nothing, and pointing says "Turn the Grid on to change hits." or "Zoom in to change hits." A screen reader hears "empty", "velocity 96" or "2 hits".
- **Scrolling:** up and down moves through the pitches. Sideways, and zooming, move the clip in Notes. Automation and Fills in Song move with the timeline, and stay lined up with it.
- **Which clip Notes shows in Song:** the one on the track last selected by itself, otherwise the one playing, otherwise the one nearest the playhead. One whole clip with its own zoom. Selecting several changes nothing. Automation's "Clip" line uses the same clip.
- **Heights:** piano rows 12 px. Drums 30 to 48 px a row; they scroll if they don't all fit. Below the last drum it's plain dark.
- **Drum names** too long for the strip take two lines, then "…", and pointing at one says it in full.
- **Escape** clears the selection first, then closes the panel in Song.
- **Hearing a note (#164):** a key or drum's name while held, a note when pressed, drawn or dragged to a new pitch, a drum box when painted; by keyboard, adding a note or Option with Up or Down. The key that's down is lit. When nobody hears it, a passing notice says why: "“Bass” is muted, so you don’t hear it.", "Another track is soloed, so you don’t hear “Bass”.", "“Bass” has nothing that plays notes.", "“Bass” is still loading, so you don’t hear it yet."
- **Velocity:** a strip 36 px high under the notes, 1 to 127. Drag a bar, or across to paint. Selected notes move together. In a step grid it shows the row you're on. By keyboard, Tab to the strip: Up and Down change it by 10, with Shift by 1. Cmd+Up and Down do the same from the notes.
- **A grid clip's bar lines** use its own signature, or the song's first.

## Note tools

- They act on the selected notes, or all if none are. The buttons come from the tools' own descriptions, then "Turn into a sample" (instruments), then the Grid menu.
- **At once:** Octave up, Octave down, Reverse, Snap to grid.
- **With a small panel:** Swing (50 to 70 %, in whole numbers, and 1/8 or 1/16 notes), Humanise (timing and velocity, and "Try again"), Transpose (semitones). You hear it as you change it. Closing leaves one undo, and Escape puts everything back (A). The panel opens where it leaves the notes in sight, because you turn it while looking at them: above the tools, as below Clips.
- **Someone else changes one of the notes while a panel is open (#165):**
  - Letting go is refused once. Under the knobs, plain, until the next let-go that works: "Moss changed these notes too, so your last change wasn't made. The next one starts from how they are now." The knobs go back to where they are when the panel opens.
  - Escape is refused: the panel closes, and a notice says "Moss changed these notes too, so Swing couldn't be taken back. They stay as they are." No Undo.
  - None of the notes are left: the panel closes. "Moss removed these notes, so Swing was closed." Or "You removed these notes somewhere else, so Swing was closed.", or with nobody to name, "These notes were removed meanwhile, so Swing was closed."
- Swing sets exact places, so twice is the same as once, and 50 % is straight again. It takes away a humanised feel on the notes it moves. Triplets stay as they are.
- **Snap to grid** uses the Grid menu's choice. With the grid Off, the button is switched off, and says why on hover: "The grid is off".
- **Reverse** turns selected notes round between the first one's start and the last one's end. With none selected, it's the whole loop.
- **When two notes land on one place** the longer stays, and it says so: "Snapped 16 notes. 2 landed on others and were removed." [Undo]. With one: "1 landed on another and was removed." Reverse starts "Reversed 16 notes." If none went, it says nothing.
- A step grid has no Transpose or Octave. If a note would go out of range: "Two notes would be too high. Nothing was changed."

## Copying between Song and Clips

- **Put in the song:** at the next bar line, or right at the playhead if it's on one, one loop long. Put “Rolling” in the song, bars 22–25. [Undo] [Change]. Change has "From bar" and "Bars". The form under Change is titled "Where “Rolling” goes", with Change and Cancel. It says "Type a bar number, from 1." or "Type a whole number of bars, from 1."
- **Put a row in the song:** "Put in the song" in the row's menu in Clips, after Launch. Every clip of the row goes to its own track, after the song's last clip, all as long as the longest loop, up to whole bars. One change, one Undo. Put “Verse” in the song, bars 9–12. [Undo] [Change]. Change moves or lengthens them all. An empty row's line is off: "This row is empty." Once a copy is changed: "Moss changed “Verse” since, so it can't be changed from here. Drag the clips or their ends instead." Once one is gone: "Moss removed part of “Verse”, so it can't be changed from here."
- **The clip's player isn't copied,** either way round, and the notice adds "Its player, Hat variations, wasn't copied." or "Its 2 players weren't copied."
- **Change is refused (#155):** the notice becomes "You changed “Rolling” since, so it can't be changed from here. Drag the clip or its ends instead." [Show it]. Or "Moss changed “Rolling” since, …". If the clip is gone: "Moss removed “Rolling”, so there's nothing to change." With nobody to name: "“Rolling” was removed, so there’s nothing to change." A change near the clip, not to it: "Moss changed this part of the song since, so “Rolling” can’t be changed from here. Drag the clip or its ends instead."
- **Copy to Clips:** in the panel's bar beside "Close" in Song, and in the clip menu. It goes in the track's first empty slot, or a new row. Copied “Answer” to row 4 in Clips. [Undo] [Show it]. With several selected: "Copied 3 clips to Clips.", and Show it goes to the first. While the clip shown in the panel is one from Clips playing over the song, the button is off: "This clip is in Clips already."
- Copy and paste do the same. The clip's automation goes with it. Changing one never changes the other.
- **In the grid,** double-click or Enter on an empty slot makes a one-bar clip and opens it, without launching.

## Automation

- **A lane's name is a menu:** "Has automation" first, then the track (Level, Pan, Mute), each node by name, "Sends" ("Reverb: Level"), then "Shared by the whole song" (macros, then Master). Values inside a list, such as one drum's level, can't be automated, so they aren't there.
- **"Add lane"** is below. In Song, Automation shows the lanes you last had on that track, or up to three that have automation. Closing one only hides it. Below Clips and Sound there's one lane.
- **Song / Clip switch:** which line you edit. The other is faint. Where a clip's own line plays: "The clip's line plays here". It repeats with the clip's loop. Shared settings have no switch, because clips can't move them.
- **Points:** click to add, drag to move, Delete removes. Option-drag draws freehand (A). A point's menu has "Straight to the next", "Hold until the next", a value to type, and Delete. Enter on a chosen point types its value. A freehand stroke never changes the line outside it. A first click on an empty line puts the point at the knob's value, so nothing sounds different. In a clip where the song already has a line, it goes where you clicked. Shift and drag selects points in a box. Paste goes to the playhead on the Grid, and only what is in that stretch makes way. Cmd+D puts the copy as many whole bars later as the selection touches. Pasted into another kind of setting, points keep their height. Cmd+A, C, X and V work as on notes. When nothing fits before a clip's end: "Nothing was pasted. The points would be past the clip's end."
- **A sudden jump** is one upright line. Drag the upright and both ends go sideways. Drag an end up or down and only that end moves. Put a point down where there already is one, at another height, and the two make a jump. Delete one end and the other stays, and the line goes on to the next point as it did. Underneath, it's two points one tick apart.
- **A first line takes the knob over for the whole song,** at the old value outside what was drawn. So it says so, with Undo: "Filter: Cutoff now follows a line for the whole song." Later changes to that line say nothing.
- **A clip's first line covers the song's for that whole clip.** Only if the song has one: "In “Answer”, Filter: Cutoff now follows the clip's line, not the song's." [Undo]. If the song has none: "In “Answer”, Filter: Cutoff now follows the clip's line." [Undo]
- **Removing the last point removes the line:** "Filter: Cutoff is set by its knob again." [Undo]. In a clip, when the song has a line: "In “Answer”, Filter: Cutoff follows the song's line again." [Undo]
- With one point the line is level, and dragging the point moves all of it.
- **One notice per action.** If two sentences are true, they share it. A notice is plain words: who did it is named, with no mark. A notice with Undo goes once its change is undone, however that was done.
- **In a lane's menu** Master's own settings are "Master: Level", its other nodes' "Master limiter: Push". Two nodes of one name on a track: the second is "Filter 2: Cutoff".
- **Points close together:** one less than 6 px from the last dot drawn gets no dot, unless it's selected. The line is always whole, and zooming in shows them.
- **A shared setting's line is grey,** not the track's colour, because it belongs to no track.
- **What's moving it,** when it isn't the line, is said at the lane's top right, with its value: "Held by you", "Ramp by Moss", "Player: Hat variations". The line is then faint, and a level line shows the value. Beside it, and under the knob, is "Turn back on".
- **It stays off** once a hand, a ramp or a player has moved the setting, also after they've finished, until someone asks for it back. No knob goes back by itself. The lane then says "Automation off: 1.6 kHz", with "Turn back on", and pointing at it says since whose. In a clip the song's line is faint too, and "The clip's line plays here" isn't said.
- **Launching a clip with its own line for the setting turns that line back on,** whoever launches it, also when it's launched again. "Automation off" or "Held by you" goes, and the line is bright again. Launching any other clip leaves it off.
- **The line can be drawn while it's off,** and that doesn't switch it on. The notice about a first line then ends "It's off for now. Press Turn back on to hear it."
- **A waiting change** is a dashed line, with the agent's row above the lane.
- **Below Clips,** the Clip line shows the clip's own bars. The Song line shows the song's bars round the playhead.
- **Any knob's menu** has "Show its automation". Levels, pans and sends have it too, after "Move this with…". A setting that can't be automated has no such line. A big knob or Master opens on the selected track, or the first.

## Record moves

- The button says "Recording" in red. It writes from the moment you take a knob: into the line that's moving that setting, or would if it weren't off; if there's none, the launched clip's; otherwise the song's.
- The line grows behind the playhead as you turn. Let go, and the knob stays where it is, and that's recorded too, until recording is off or playing comes to a place where you took that knob during this recording. A jump ends it too, or anything else that takes the setting. So an earlier sweep in the same recording isn't wiped, but if nothing loops, the line goes on growing over what was there until recording is off. dawai tells the window when it ends. After what was recorded, the old line carries on. A new line keeps the last recorded value.
- **A line that was off is on again** once something is recorded into it, but it plays only when playing comes to a place where you took that knob, or at the next jump or Play. Until then the knob and the lane say "Automation back at bar 17", or "Automation back at the next Play", with "Turn back on" beside it, and nothing snaps. Small knobs, levels and pans keep the "A", with a bright dashed edge.
- If the track's open, its lane appears by itself. Nothing else on screen moves.
- Paused, turning a knob is an ordinary edit, and it says "Press Play to record."
- On stopping: "Recorded 3 settings, bars 17–24." [Undo] [Show it]. If some got their first line, it adds "Filter: Cutoff and Filter: Reso now follow lines for the whole song.", or "3 of them now follow lines for the whole song." With one setting: "Recorded Filter: Cutoff, bars 17–24. It now follows a line for the whole song." If it went into a clip and is the clip's first line, which only happens when the song has none either: "Recorded Filter: Cutoff in “Answer”, bars 1–4. It now follows the clip's line." Those bars are the clip's own. One setting recorded into two lines: "Recorded Filter: Cutoff in “Answer” and in the song.", without bars, because a clip's parts aren't bars of the song. A recording also goes into a clip whose own line is playing. Then it's only the first sentence.

## Stutter fills

- Drag along a row to draw. Drag an end to resize, up or down to change the slice, sideways to move. Click selects, Delete or double-click removes.
- **Touching fills are one catch,** drawn as one shape, joined by an upright where the slice changes. A gap means a fresh grab.
- **A fresh grab with no real gap:** Cmd+E inside a fill cuts it, shown as a notch. Underneath, the hold goes off for one tick (A).
- Drawing over a fill replaces that part. Slices that aren't one of the four rows, such as triplets, sit on the nearest row with their value written on them.
- The first fill on a track adds a Stutter to its sound, in the same undo: Added a Stutter to Hats. [Undo]. If the Stutter was already there: "Stutter: Hold and Stutter: Slice now follow the fills for the whole song." [Undo]
- Fills belong to the song and carry on under a launched clip. Below Clips and Sound, the tab shows the song's bars round the playhead.

## When an agent is changing it

An agent's edit is in the song at once and heard later, so the editor shows both.

- **Waiting:** what's new has dashed edges. What's about to go stays, also with a dashed edge, and says "going" when you point at it (A). A row at the top of the editor: ▲ Moss, thin out the low notes: 2 new, 2 going, in 3 bars. [Cancel]. It's the shared `Row`, on one line. If there are more: the soonest, then "2 more".
- **You change something it touches:** yours is heard at once, and what's needed of theirs comes with it. The row says "Came forward with your change".
- **Just landed:** ▲ Moss, changed 4 notes. [Undo], for 5 seconds. Your selection and scroll position stay. Nothing flashes.
- **Someone removes what you're dragging:** "Moss removed “Rolling”, so it wasn't moved." [Undo theirs]. An Option-drag ends "so it wasn't copied."
- **An agent removes the track you have open:** it closes, and the notice says who, with Undo.

## When it's finished

What someone should see. Every one also needs: all of it by keyboard, one action is one undo, the screen check passing in every state, and right in 7/8 and across a change of signature.

### First

**1. Timeline.** Open a song that goes from 4/4 to 7/8 at bar 9. Bars from 9 on are shorter, the numbers match, and the playhead crosses bar 9 without a jump. Zoom, scroll and press 0: names and ruler stay put.
- *Empty:* "No tracks yet". *Very full:* 30 tracks and 300 bars scroll smoothly, and no numbers touch. *Loading, failed:* the window's own screens. *Agent:* it adds a signature change, and the lines move while your view stays where it was.

**2. Clips on the timeline.** Each clip shows its name, notes and repeats. The sounding ones are lit and nothing else is.
- *Empty:* only bar lines. *Very full:* 1,000 clips, and names shorten rather than overlap. *Loading:* the clip says so in plain words. *A missing sample (#277):* "Sample missing" in dark words on red, as in Clips, never faded. When the words don't fit, a red square with "!", at the very edge of a clip under 32 px, and plain red in one under 18 px. Pointing at it says it in full. A drawing that failed, such as "Flags failed", has the same red label, at the lane's lower right. *Agent:* a waiting clip has a dashed edge until it lands.

**3. Move, copy and delete clips.** Drag a clip into the middle of a longer one: the long one is in two parts, and both keep their pattern. One undo restores it. Escape halfway changes nothing.
- *Empty lane:* drops anywhere. *Very full:* 200 selected clips move together. *Failed:* the notice names any automation left out. *Agent:* it removes the clip you're dragging, the drag ends, and it says who.

**4. Trim and split.** Shorten a clip from both ends, then pull back: every note returns. Split a looping clip and play across the cut: it sounds the same as before.
- *Very full:* a clip too narrow for its edges can still be trimmed by keyboard. *Agent:* it changes a note you had hidden, and pulling the edge back shows the new one.

**5. Note editor: seeing notes.** Open Bass in Song: the whole clip shows in the panel at the bottom. The same clip below Clips shows the same notes. A drum track shows named rows.
- *Empty clip:* just the grid, ready to click. *No clip:* "No clip yet", with "Add a clip". *Very full:* 2,000 notes scroll smoothly. *Loading:* notes show while samples load. *Failed:* "This track has nothing that plays notes." *Agent:* its new notes have dashed edges until they land.

**6. Note editor: changing notes.** While a clip loops, add a note just ahead of the playhead and hear it on this pass. Delete a note that's sounding and it stops. Move, lengthen and copy several.
- *Failed:* out of range, nothing changes, and it says why. *Agent:* change a note that Moss is about to change. You hear yours at once, and the row says theirs came forward.

### Then

**7. Step grid.** Click and paint hits in 4/4, 7/8 and triplets. Swing a pattern: hits sit off their boxes, and can still be cleared. *Very full:* 16 rows scroll. *Notes on no row:* they're in "Other notes".

**8. Velocity and hearing notes.** Drag one bar and hear the difference. Move a whole chord. Press a key at the left and hear it, with nothing in the log.

**9. Note tools.** Swing at 60 % twice is the same as once. Escape in a panel puts everything back. With notes selected, only those change. *Empty clip:* the tools are switched off.

**10. Loop length.** Set "Loop 2 bars" on a 4-bar clip: it repeats sooner. Set 4 again: every note is back.

**11. Copying between Song and Clips.** Copy, change the copy, and the original is the same. "Put in the song" says which bars, and Change moves it. *Full column:* a new row appears.

**12. Tracks.** Add, name, move and delete. Delete Kick: the notice names the tracks that lost their trigger. Undo: they duck again. *Very full:* 30 tracks reorder with the list scrolling. *Agent:* it deletes the track the panel shows, and it says who.

**13. Sections.** Name, move and remove parts of the song. No clip moves. *Agent:* it renames the one you're typing in, and what you type wins when you press Enter.

**14. Signature changes.** Put 7/8 at bar 9: the lines change, no note moves, and the notice counts clips that no longer start on a bar line. Remove it and everything is back.

**15. Tempo changes.** Glide from 100 to 140 over 8 bars while playing. The top bar counts up, the playhead stays with the sound, and no clip moves.

**16. Key.** Choose "G major". The top bar says so, an agent's `look` says so, and no note changes.

**17. Seeing automation.** Pick Filter: Cutoff from a lane's menu. The line matches what the knob does. A macro shows the same line from any track. *Empty:* "Nothing is automated yet." *Very full:* a long menu scrolls. *Failed node:* "Failed, switched off". *Agent:* a waiting line is dashed.

**18. Drawing automation.** Draw a filter opening and hear it. Type a value for a point. Hold steps jump, and straight ones slide.

**19. A clip's automation, and who's winning.** With both lines, the clip's plays, and the lane says so. Turn the knob: "Held by you", and "Turn back on" gives it back. Start a ramp, then a player: each is named, and once it's finished the lane says "Automation off". Launch a clip with its own line, and that line is on again.

**20. Record moves.** Record a sweep, play those bars again and hear it, then undo the whole pass in one step. *Paused:* it says to press Play.

**21. Stutter fills.** Draw 1/16 into 1/32: one sound that speeds up, drawn as one shape. Leave a gap: it grabs again. *No Stutter:* one is added, and it says so.

## For the chief designer

Answered on 23 December 2026.

- **Yes, for our builders in app/views:** the clicks in Song, the Grid menu with "Whole song" after it, "Add a track", the track menu button, and a dashed edge on a timeline clip that's waiting to land.
- **Yes, and the chief designer builds it:** the panel below Clips and Sound at 344 px, bar lines of any length in `drawGrid`, the ruler and the position, the held state and give-back button ([#111](https://github.com/dawai-app/dawai/issues/111)), and one top bar button for tempo, signature and key. We fill its panel.
- **To show:** `Row` at the top of an editor, for an agent's change.
- **Shared with instruments:** how a line and its points look, and their keys. Not the control itself.

## The mock-ups

In `app/drafts/arranging/`, with the real controls:

1. **The timeline: drawn, and partly built.** Zoom, scroll, following, the empty bars and the Grid menu are the real ones, from `app/views` (#151). In `app/`, run `npx vite --config drafts/arranging/vite.config.ts` and open port 5313. `?state=` takes `usual`, `picked`, `drag`, `waiting`, `full` or `empty`. Clicking, dragging, trimming, splitting, zooming and the keys work. Drag-selecting bars and paste don't yet. Sections are built, in the real window, and no longer drawn here.
2. **The note editor: drawn.** Same page, with `?open=bass` or `?open=kick` in Song, and `?view=Clips&open=bass` below Clips. Add `&agent=waiting` or `&agent=landed`. Adding, moving, stretching, selecting, painting, velocity, the tools and the keys work. Copy, paste and a new clip from an empty place don't yet.
3. **Automation, recording and fills: drawn.** Same page, with `?open=bass&auto=` and `usual`, `clip`, `held`, `recording`, `recorded`, `ramp`, `player`, `waiting` or `empty`. Below Clips, add `&view=Clips&tab=Automation` or `&tab=Fills`. Points, jumps, freehand, typing a value, fills and the keys work. Real recording doesn't: it's a picture. A slice that isn't one of the four rows isn't drawn.
4. **Tracks and the top bar: drawn.** Same page. Point at a track for its menu, or drag its name. `&times` opens the panel for tempo, signature and key, `&nokey` has none, `&at=70` puts the playhead in the glide. Click or drag a mark in the ruler. The mock-up changes the tempo at each key you type; the real one waits for Enter. Sounds opening beside a new track isn't drawn: that panel belongs to instruments.
