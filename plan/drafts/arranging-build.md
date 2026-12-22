# DRAFT: check against the core's design before using

How epic #3, arranging and editing, could be built. Written by its architect on 22 December 2026, then stopped when the owner paused the epic until the core's design is in.

**Unfinished**
- The chief architect has answered the 27 core needs, but by message only. Check them against the song format, tools and node kit once those are in main.
- The designer's answers arrived as work stopped. They're recorded in section 3, but **the build plan and tickets haven't been changed to match.** Section 3 lists the differences and two disagreements to settle.
- The epic lead hasn't reviewed the build plan or the tickets.
- Nothing here has been built, tried or measured.

## 1. What we need from the core

"!" marks the ones that are costly to add later. "Pick" is what the epic architect proposed.

**The chief architect said yes to all 27 as picked,** with these details:
- **4:** 960 ticks to a quarter note. Node settings in beats always mean quarter notes, whatever the signature.
- **10:** a jump is a hold point just before the new value, so two points never share a place.
- **16:** each edit lands and is saved by itself but carries a group, and undo treats the group as one.
- **18:** switches and choices change on the exact sample. A number that steps finishes within one block, under a millisecond, so it doesn't click.
- **19:** note tools get their own crate, `note-tools`, one file each, listed the way nodes are. It depends on `song`; `song` doesn't know it.
- **23:** when playing starts partway through a held note, the note starts afresh for what's left of it.
- **25:** the shared examples are in `crates/time/examples.json`.
- **Size:** those are the numbers they'll test.

**The song**
1. Fixed ids on tracks, clips, notes, sections, signature and tempo changes, curves and their points. Notes need them so two people can edit different notes in one clip, and undo stays exact.
2. ! A clip on the timeline is a start, a length and its own content: notes, loop start and length, and how far into the loop it begins. Without that last one, trimming the left edge or splitting restarts the pattern (the clickable design has this fault). Notes outside the visible part are kept. If it's longer than its loop, it repeats. A grid clip is the same content without a start.
3. Clips on one track's timeline never overlap. Pick: a validity rule, with one "put this clip here" operation in the project that trims or splits what's there. Dragging, "Put in the song", agents and "Keep what I'm hearing" all use it.
4. ! Positions are in quarter-note ticks, whatever the signature. In text, what is a "beat" in 7/8? Pick: the signature's bottom number, for positions and lengths alike, and the reply says so. A grid clip has no place in the song, so it carries its own signature, for display only.
5. Signature changes. Pick: stored at a position in beats, and each always starts a new bar, so the bar before may be short. Then inserting 7/8 earlier never makes a later change invalid and never moves notes. This affects #17.
6. Tempo changes: position, bpm, and either jump or glide to the next. Clips stay at their beats.
7. Sections: name and start, lasting until the next. Song end. Pick: worked out from the last clip or section, not stored. The mixing architect wants this as one function in the song part, used by export, `hear` and the app; they add the tail.
8. Track: name, colour, order. Deleting one takes its clips, curves and connections from other tracks in one step, and undo brings all of it back.
9. The design's top bar shows a key ("F minor"), so the song has to hold one.

**Automation**

10. One kind of curve: a target setting, and points with position, value in the real unit, and straight or hold to the next. A sudden jump must be storable. It belongs to the arrangement (song positions) or to a clip (clip positions; it loops and is copied with it).
11. ! A clip's curves may only move settings on its own track, not shared macros. Otherwise two playing clips can set the same thing, and "the playing clip's automation wins" has no answer.
12. A straight line in what scale? Hz and dB differ. Pick: each unit in the kit states its scale, and the engine, knobs and lanes all use that.
13. Who wins: hand, ramp, playing clip's curve, arrangement's curve, then the stored value. How long does a hand win? Pick: until someone gives that setting back to its automation, or presses "Back to the song". Undoing the knob move also gives it back. This is performance state, not saved. The window needs to see it.
14. An agent's edit to a setting that automation is moving. Pick: it changes the stored value, doesn't take over, and the reply says automation is hiding it.
15. Recording. Pick: it writes only while the knob is held, into whichever curve is moving that setting. If none is: the launched clip's, for a setting on that clip's track; otherwise the arrangement's.
16. ! A group of edits that can stay open, so one recording pass (record on to off) undoes as one step but is heard on the next loop and survives a crash.
17. "Replace this span of a curve" as one operation, and one function turning many timed values into few points. Drawing, recording, and the live epic's kept moves and ramps share both.
18. ! Hold points take effect on the exact sample, not at the next 32-sample block. Then stutter fills need nothing new in the song.

**Edit**

19. Note tools (swing, humanise, transpose, octave, reverse, snap) in Rust, beside the project, one file each with a description like a node's. `edit` runs them by name, `find` lists them, the app makes its buttons from them. What's stored is the resulting note changes.
20. Many changes to notes, clips or points in one edit, all or nothing. One copy action for clips, from grid or song to grid or song.
21. A person's note edit in a playing clip is heard at once. Deleting a sounding note ends it.
22. Playing one note through a track's instrument without changing the song, for clicking piano keys and dragging notes.
23. Notes held over an edge. Pick: a note ends at its clip's or loop's end. Starting partway through a held note (jump, trim, split) plays the rest of it.

**To the window**

24. The whole song, then small numbered changes, each saying who made it and echoing the window's own change id.
25. Playhead: audio clock time and song position as heard, so after any delay compensation. The window also needs bar lines and tempo. Pick: the window does that maths itself, with one file of worked examples that both the Rust and TypeScript tests run.
26. Per track: what's sounding (timeline, launched clip and its loop position, or stopped). Changes waiting to land: track, position, who.
27. Live values of moving settings, only for those the window asks for, droppable like meters. A clock stamp on knob moves, so recording puts them where they were heard.

**Size to plan for:** 30 tracks, 300 bars, 1,000 timeline clips, 50,000 notes, 20,000 curve points. One edit mustn't cost more because the song is big.

**Not asked for by name:** one core action, "give back these settings", that frees a setting held by a hand or a ramp. Item 13 implies it, and the live epic needs it too.

## 2. Agreed with the other architects

**Instruments (architect-3)**
- A stutter fill is ordinary stepped automation of two settings on the stutter node: `hold` (on or off) and `slice` (a number of beats, 0.03125 to 2). Nothing new in the song.
- The lane's four rows write 1, 0.5, 0.25 and 0.125. Triplets are 1/3 and 1/6. Any other value is drawn on the nearest row with its real value written on it.
- Changing `slice` while `hold` stays on keeps the same caught sound. A fresh catch happens only when `hold` goes off and on again. Touching fills are one catch, and touching fills on the same row are one longer fill. **The designer disagrees: see section 3.**
- Repeats follow musical time from the fill's start. Jumping into a fill catches from where you land.
- Drawing over a fill replaces the part it covers.
- The first fill on a track with no stutter adds one last in the patch, in the same undo step. Deleting the fills leaves it. With several, the first is used, with a menu.
- The step grid's row names come from the patch's Notes boxes: pitch, name and choke group. Any rows means a step grid, none means a piano roll. They have asked the chief architect for this; I haven't seen an answer.
- The patch editor's tab: opens at a target, knows when it's hidden, owns keys, scrolling and zooming while focused, and receives dropped files.
- "Turn into a sample" is a button in the notes toolbar. It gets the track, the clip being looked at, and the selected range in beats if there is one.

**Mixing (architect-4)**
- Level, pan, mute, each feed's amount and the limiter's settings are to be ordinary node settings, so our lane automates them with nothing extra. Mute can be set but not added to. Solo and the loudness target aren't automatable.
- On the Song timeline they need only header controls: level, mute, solo and a meter, readable at our smallest row height.
- Master has a row with a header and lanes, but no clips.

**Live playing (architect-6)**
- Copying clips both ways is ours, as one copy action.
- "Keep what I'm hearing" uses our "Clear and put clips" and "Curves: replace a span, thin out points", with no screen. It writes ordinary clips and ordinary automation.
- A kept hand move on a setting the clip's own curve also moves goes into the kept clip's curve. If the move is longer than the loop, Keep first writes the clip out at full length. That's their work.
- A finished ramp holds a setting just as long as a hand does.
- "Back to the song" is theirs and gives back every held setting. One shared control gives back a single setting. Whichever ticket starts first builds it. It doesn't know what is holding the value.
- Their landing flags (L8b) and launched-clip drawing (L6) are drawn over our tracks, through the slots.

## 3. What the designer answered

**Two disagreements to settle first**
- **Touching fills.** The designer wants each fill to grab the sound again at its own start, so touching fills must not merge. The agreement with architect-3 says touching fills are one catch, and with two plain curves there's nothing to mark the join.
- **Undoing a recording.** The designer wants one undo for each knob move. The epic lead's brief and core need 16 say one for each pass.

**Settled by the designer**
1. **Macros** get no rows of their own. They're in every track's lane menu, under "Shared by the whole song", one line per macro. Any knob's menu has "Show its automation".
2. **Tempo and signature** marks sit in one extra ruler row, shown only when the song has a change after bar 1. Clicking "122 bpm" or "4/4" in the top bar edits the one at the playhead, or adds one from there on. A tempo change arrives at once or glides from the one before over a number of bars, drawn as a slope. Signatures only change on bar lines. A bar left short is shown short.
3. **Lanes:** the name is a menu, and "Add lane" adds more. Closing one only hides it. Several can be open in Song, one at a time in the dock.
4. **Song or clip:** one lane shows both lines. A "Song / Clip" switch says which you edit; the other is faint. It says "Clip's line plays here" where that wins. In Clips there's only the clip's line.
5. **A hand over automation:** the line goes faint, a level line shows your value, and "Back to automation" appears by the lane and under the knob. It lasts until pressed.
6. **Grid:** one menu: follow the zoom (default), bar, 1/2 to 1/32, off, plus Triplets. The step grid uses it too (1/16 when following the zoom). Holding Cmd while dragging ignores it.
7. **Tracks:** "Add track" under the last one; a menu on each header (rename, duplicate, move, add after, delete); drag the name to reorder. Delete doesn't ask: it says what went, with Undo.
8. **Velocity:** a strip under the notes. In the step grid it shows the selected row.
9. **7/8:** bars and beats only.
10. **Notes off the step grid** are shown at their true place. Clicking a box clears every hit nearest to it.

**Also settled**
- One landing rule for drag, paste, duplicate, "Put in the song" and Keep: the new clip wins, and what's under it is trimmed, split or removed, as one undo.
- Recording: on release the old line carries on. Nothing is written while paused.
- Song fills and song automation carry on while a clip is launched on the track.
- Drawing notes where there's no clip makes a one-bar clip.
- A clip has a loop length you can type. Shorter hides notes, never deletes them.
- The other assumptions stand: a dragged clip is drawn on top until release; trimming hides notes; splitting keeps the pattern going; swing sets an amount; note tools act on the selection, or on everything.

**Where the tickets don't match yet**
- "A glide over a number of bars from the one before" isn't quite core need 6, which glides from one change to the next. Check that the song format can hold it.
- 9 needs "duplicate track". 11 and 25 need the ruler row and the top bar. 13 needs "drawing makes a clip". 20 and 22 need the lane menu and the Song / Clip switch.
- The single-setting control is called "Back to automation" here and "Back to 35%" by the live epic.

**Asked by the designer, not answered yet**
- a. "Duplicate these bars" and "Delete these bars" across all tracks, moving everything later. This plan leaves that out (section 7).
- b. If a person changes notes that an agent's waiting change also touches, that change doesn't land and both are told. A person's release of a drag always counts, even if the note was removed meanwhile. Ticket 6 currently says the drag ends.
- c. Waiting changes say which notes they'd add, change and remove, so the editor can draw them. That's a new core need.
- d. A fill can be drawn on a track with no Stutter. Already agreed with architect-3: the first fill adds one.

## 4. How it's built

**Three pieces in Rust, beside the song, with no screen.** The app, agents through `edit`, and "Keep what I'm hearing" all use the same ones.
- **Clear and put clips:** trims, splits or removes what's in the way.
- **Note tools:** one file each. No eighth tool. Only the resulting note changes are stored, so undo needs nothing special.
- **Curves:** replace a span, and turn many values into few points.

**Four pieces in the app**
- **The timeline:** zoom, scroll, bar lines and playhead, kept in one place. Everything on it asks this one object where a beat is.
- **One shared GPU drawing surface.** Chromium allows only about 16 per page (from memory, not checked), so a lane can't have its own. Each lane hands shapes to the shared one, other epics' lanes included.
- **One note editor** with two kinds of row: piano keys, or named drum rows. It's the same in an opened track and in the dock below Clips and Sound.
- **One curve editor.** Automation and tempo use it. The fills lane is another way to draw two ordinary curves.

All dragging works one way: a draft is drawn over the song, Escape drops it, and letting go sends one edit. The app keeps no song data of its own.

**What could be hard**
- **Drawing speed.** [The research](../evidence/app-measurements.md) drew 2,000 clips at 120 frames a second, without React, real edits or 50,000 notes. Ticket 4 proves it at full size, early.
- **Odd signatures.** Bars differ in length, and a bar before a change can be short. Nothing may assume four beats. One function gives the bar lines, and every test song includes 7/8 and a change partway.
- **Tempo changes under clips.** Clips are stored in beats, so they don't move. The timeline is spaced by beats, not seconds. The risk is the playhead during a gliding tempo: the app and engine must do the same sum.
- **Editing a clip while it plays.** Deleting a sounding note must end it, and a new note just ahead must sound on this pass. Mostly the core's work, tested from the editor.
- **An agent's waiting edit.** The song has it at once, the sound later, so the editor can show notes you don't hear yet. The live epic's flags explain that. (D)
- **Recording.** Each value has to land where the person heard it, not when it arrived.

## 5. Draft tickets, in build order

"(D)" marks tickets the designer's answers affect.

**True for every one**
- One action is one undo step. Undo returns exactly what was there.
- Whatever the app does, an agent can do through `edit`.
- It works by keyboard, and what's drawn is also in the hidden list for screen readers and tests.
- It works in 7/8 and across a signature change.
- Editing never interrupts the sound.
- App tickets need a designer's yes. Rust beside the song probably needs the chief architect's.
- At most one browser test each: the research suggests 40 for the whole app to start with. Everything else is tested as plain logic.

### First: what others wait for

**1. The timeline frame.** Opus.
- Done: Song shows a ruler with bars, one empty row per track, zoom, scroll, "Whole song" and a moving playhead. Clicking the ruler jumps.
- See it: open a song that changes from 4/4 to 7/8 and zoom in.
- Approach: one timeline object plus the shared drawing surface.
- Checks: beat to pixel and back for random signatures and zooms; a screenshot.
- Needs core: musical time (#17), the app window, the song and playhead sent to the window.

**2. Slots for other epics.** Opus.
- Done: another epic can add, as one file each, a track header control, a lane, a drawing over a track, a dock tab and a notes toolbar button. A track opens in place. The dock shows below Clips and Sound. Master gets a header and lanes, but no clips.
- See it: a small example of each, in tests only.
- Must stay true: a slot owns no song data. One that fails doesn't take the others down.
- Approach: lanes and drawings get the visible beats, beat to pixel, grid lines and row height. Tabs and buttons get what section 2 lists.
- Checks: the five examples; one made to fail.
- Needs: 1.

**3. Clear and put clips.** Opus.
- Done: "clear bars A to B on these tracks" and "put these clips here" trim, split or remove what's there.
- See it: through `edit`, put a clip in the middle of a looping one. Both sides keep their pattern.
- Must stay true: usable from outside our screens, because "Keep what I'm hearing" calls it. Clips never overlap. Hidden notes are kept.
- Checks: thousands of random clears and puts, where every note outside the span plays as before (except one held over a cut, which follows the core's rule) and undo is exact.
- Needs core: the song format with a loop offset, edit, undo.

**4. Clips on the tracks.** Opus.
- Done: clips show their name, notes and repeats.
- See it: scroll and zoom the full-size song on the Mac.
- Must stay true: smooth on a full-size song.
- Checks: a script makes that song; drawing work per frame is measured in the check; the Tester measures frames on the Mac. If it isn't smooth, stop and tell the architect before building on it.
- Needs: 1.

**5. Curves: replace a span, thin out points.** Opus.
- Done: both work as plain functions and through `edit`.
- Must stay true: usable from outside our screens. Nothing outside the span changes. The thinned curve stays within a stated distance of the original.
- Checks: random curves, including sudden jumps and holds.
- Needs core: the curve format and each unit's scale.

### Arranging

**6. Select, move, duplicate and delete clips.** Opus. Builds the shared drag.
- Done: drag one or many clips, also to another track. A clip's automation for settings the new track lacks is dropped, and the app says so.
- Checks: a browser drag; Escape changes nothing; someone else deleting the clip mid-drag ends the drag cleanly.
- Needs: 3, 4.

**7. Trim, split and rename clips.** Sonnet.
- Done: pull either edge, split at a point, type a name.
- See it: trim, then pull back. The notes return.
- Checks: splitting changes nothing you hear, apart from a held note's restart.
- Needs: 6.

**8. Copy clips between Song and Clips.** Sonnet.
- Done: "Copy to Clips" and "Put in the song" use one copy action, with the clip's automation.
- See it: copy, change the copy, and the original is untouched.
- Must stay true: the action works from grid or song to grid or song.
- Needs: 2, 3. The Clips button also needs the live epic's grid.

**9. Add, rename, reorder and delete tracks.** Sonnet. (D)
- Done: all four, in the app and through `edit`.
- See it: delete a track that triggers another's compressor, then undo. Everything is back.
- Needs: 2. Needs core: deleting a track as one step.

**10. Sections.** Sonnet. (D)
- Done: add, name, move and delete them in the ruler.
- Must stay true: moving a section doesn't move the music.
- Needs: 1.

**11. Time signature changes.** Sonnet. (D)
- Done: add, change and delete them in the ruler.
- See it: put 7/8 at bar 9. The bar lines change and no note moves.
- Checks: random changes, comparing the notes before and after.
- Needs: 1.

### Notes

**12. The note editor, showing.** Opus.
- Done: a clip's notes in an opened track, in line with the timeline, and in the dock. Repeats show too.
- Checks: screenshots of both; clips in 7/8.
- Needs: 2, 4.

**13. Add, move, lengthen, select and delete notes.** Opus.
- Done: all of these, by mouse and keyboard, on a grid you can change.
- See it: edit a clip while it plays.
- Must stay true: a new note ahead of the playhead sounds on this pass. Deleting a sounding note ends it.
- Checks: those two, on rendered sound; two people editing different notes in one clip both succeed.
- Needs: 6 (the drag), 12. Needs core: immediate note edits.

**14. Velocity, copy and paste, and hearing notes.** Sonnet. (D)
- Done: a velocity strip, notes copied between clips, and a note heard when you click a key or drag.
- Needs: 13. Needs core: playing one note without changing the song.

**15. The step grid.** Sonnet. (D)
- Done: a track whose instrument names its rows gets a grid. Click to add or remove. Notes off the grid stay where they are.
- See it: a drum clip in 7/8, and one with swing.
- Needs: 13. Needs core: row names on the patch.

**16. Note tools: the frame, with transpose and octaves.** Opus.
- Done: one file per tool, listed by `find`, run by `edit`.
- See it: add a test tool as one file, and it appears in both.
- Must stay true: a note pushed out of range is refused with a reason, never dropped.
- Needs core: edit, find. It doesn't need the app, so it can start early.

**17. Swing, humanise, reverse and snap.** Sonnet.
- Done: all four, as in 16.
- Must stay true: swing sets an amount, so twice is the same as once. Humanise with the same seed gives the same notes.
- Checks: worked examples, plus random clips where no note is lost or leaves the clip.
- Needs: 16.

**18. Tool buttons.** Sonnet.
- Done: made from the tools' own descriptions. They act on selected notes, or all if none are selected. Octaves are refused, with a reason, on drum rows.
- Needs: 13, 16.

**19. Loop start and length of a clip.** Sonnet. (D)
- Done: change both in the note editor, for grid and timeline clips.
- Needs: 13.

### Automation

**20. The automation lane, showing.** Opus. (D)
- Done: pick a setting and see its curve and its value now, for tracks, shared macros and Master.
- Must stay true: a line drawn straight is heard straight, in that unit's scale.
- Needs: 2, 5. Needs core: automation in the engine, live values.

**21. Draw and edit automation.** Opus.
- Done: add, move, delete and draw points, hold or straight.
- See it: draw a filter opening and hear it.
- Checks: the rendered value matches the drawn curve.
- Needs: 6, 20.

**22. Clip automation, and who's winning.** Opus. (D)
- Done: edit a clip's own curves. The lane shows when the clip, a ramp or a hand is winning. One control gives the setting back.
- Must stay true: hand, ramp, clip, arrangement, in that order.
- Checks: every pair.
- Needs: 21. Needs core: held settings. The control is shared with the live epic's ramp ticket (L11): whichever starts first builds it.

**23. Record moves.** Opus. (D)
- Done: turn it on, move a knob, and the move is automation. It writes only while the knob is held.
- See it: loop 4 bars, record a sweep, hear it next time round, undo it in one step.
- Must stay true: the step that turns many values into few points is the one in 5, usable from outside our screens.
- Checks: a scripted move lands where it was heard; a crash partway keeps what was recorded.
- Needs: 5, 22. Needs core: open undo groups, clock stamps.

**24. Stutter fills lane.** Sonnet. (D)
- Done: draw, change and delete fills as blocks, by the rules in section 2.
- Must stay true: a fill is ordinary automation.
- Checks: fills start on the exact sample of the beat, also with a tempo change.
- Needs: 21, and the stutter node from the instruments epic.

**25. Tempo changes.** Sonnet. (D)
- Done: add, change and delete them, sudden or gliding.
- See it: a glide from 100 to 140 while playing. No clip moves, and the playhead stays with the sound.
- Needs: 21.

## 6. Who can work at once

- **Once the song format and edit exist:** 3, 5 and 16, side by side. They need no app.
- **Once the window shows a song:** 1, then 2 and 4 together.
- **After that, three lines:** arranging (6–11), notes (12–19), automation (20–25). Tickets 6 and 13 hold up the most, so they go first in their lines.

## 7. Not included

- Inserting or removing bars so later music moves along, moving a section with its music, and marking strong beats in 7/8. product.md doesn't ask for them. The designer has since asked for the first.
- Flags, ramps and the clip grid (live), the patch editor and "Turn into a sample" (instruments), and mixer controls (mixing). They plug into ticket 2.
