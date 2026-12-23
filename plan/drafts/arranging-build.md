# DRAFT: the build plan for arranging and editing

Epic #3. Written by its architect. Checked against main at `f0f89ee`, open pull request #114, and tickets #58–61, #69–71, #76, #89–94, #97–108 and #111–113, on 23 December 2026. It replaces the draft of 22 December.

The screens, and what someone should see when each piece is finished, are in `arranging-screens.md` on branch `aaw/designer-1-bfc5`.

**Unfinished**
- The questions for the chief architect in section 6 aren't answered.
- The epic lead hasn't agreed these tickets.
- Nothing has been built. One thing was tried, in a throwaway copy: how fast today's drawing is (section 2).

## 1. The old tickets

| Draft | Now | Why |
|---|---|---|
| 1 Timeline frame | Change → 1, 7 | `app/views` has the ruler, rows and playhead. It lacks zoom, scroll and bars of different lengths |
| 2 Slots | Change → 8 | Every lane and tab is already drawn. What's missing is a file of its own for each, and the shared timeline. Master has no row in Song |
| 3 Clear and put clips | Drop | Core #61. What it leaves out goes to #61 (section 5) |
| 4 Clips on the tracks | Change → 6, 7 | Already drawn, but too slow at full size, and it can't show a clip that starts partway into its loop |
| 5 Curves | Split → 5 | Core #61 replaces a stretch. Thinning out points is in nobody's ticket |
| 6 Move, copy, delete clips | Keep → 9 | Nothing in main does it |
| 7 Trim, split, rename | Keep → 10 | |
| 8 Copy between Song and Clips | Keep → 11 | Core #61 and #102 copy. The buttons and words are left |
| 9 Tracks | Change → 12 | Adds duplicating, by the rule agreed with mixing |
| 10 Sections | Keep → 13 | |
| 11 Signatures | Merge → 14, 15 | One top bar button for tempo, signature and key (#113) |
| 12 Note editor, showing | Change → 16 | Notes, repeats and drum rows are drawn. Scrolling, key names, "Other notes" and the clip's own start aren't |
| 13 Change notes | Keep → 17 | |
| 14 Velocity, paste, hearing | Split → 19, 20 | Playing one note has no core ticket, so it mustn't hold up the rest |
| 15 Step grid | Keep → 18 | |
| 16 Note tools, frame | Split → 2, 4 | The tools need only the song. The `shape` step needs `edit` |
| 17 Swing and so on | Change → 3 | Two notes can't share a start and pitch, so "no note is lost" was wrong |
| 18 Tool buttons | Keep → 21 | |
| 19 Loop start and length | Merge → 19 | The format has a loop length and no loop start |
| 20 Automation, showing | Change → 22 | A lane is drawn, with one curve, no holds and no scale |
| 21 Draw automation | Keep → 23 | |
| 22 Clip automation, who's winning | Change → 24 | A player can win too. Core #108 decides who, and the shared knob has the held state |
| 23 Record moves | Split → 25, 26 | It's half in `stage` and half in the window |
| 24 Fills | Change → 27 | Drawn already. Cutting a fill is new |
| 25 Tempo | Merge → 14, 15 | |
| – | New → 28 | Showing an agent's waiting change in the editor. No draft had it |

## 2. How it's built

- **`app/views` stays.** Song, the open track and the editor are changed in place. Nothing starts over.
- **Bars of different lengths.** `beatsInBar` is used in all of `app/views`, and even `drawGrid` assumes it. The chief designer makes the grid, ruler and position take a list of bar starts (#113). We supply that list, from one small TypeScript copy of `crates/time`, held to the same examples.
- **One timeline object** says which beats are visible and turns a beat into a pixel. Every lane uses it.
- **One way to drag:** a draft over the song, Escape drops it, letting go is one edit.
- **Note tools** are one file each in `crates/note-tools`. The song is changed by ordinary changes, so undo needs nothing special.
- **Recording** is a small part of `stage`, on top of the core's hand on a knob (#108).

**Tried: drawing speed.** A made-up song of 30 tracks, 990 clips and 49,500 notes (99,000 drawn, with repeats), whole song on screen, in the sandbox's browser, which has no graphics chip.

| | Our own code, each frame |
|---|---|
| As in main | 20–33 ms |
| Notes gathered into one shape for each loudness | 26 ms |
| One kept picture for each clip | 12 ms |
| One track open, 4 bars showing, as in main | 1.4 ms |

60 frames a second allows 16 ms for everything, so main is too slow for a full song. It wasn't measured on the Mac. The earlier research drew 36,000 shapes in 0.1 ms with WebGL2.

**What could be hard**
- **Drawing speed,** above. Ticket 6 comes first and needs nothing from the core.
- **A line cut partway.** Replacing part of a curve has to add a point at each edge, or the line outside it changes. The value there depends on the unit's scale, which `song` has to be told.
- **Notes that land on each other.** The one moved wins. Snap and Reverse keep the longer, and say how many went.
- **Recording.** Each value has to land where it was heard, and what's kept if the program stops partway has to be said.
- **Editing while an agent's change waits.** The song has it, the sound doesn't, and the editor shows both.

## 3. Tickets, in build order

**True for every one**
- One action is one undo, and undo brings back exactly what was there.
- What the app does, an agent can do through `edit`.
- It works by keyboard, with the keys in `app/look/keys.ts`.
- It's right in 7/8 and across a signature change.
- The screen check passes in every state. At most one new browser test. A screenshot is in the pull request.
- App tickets need a designer's yes. `song`, `stage` and `link` need the chief architect's.

**1. The window's bars, beats and seconds.** Sonnet.
- Done: TypeScript turns ticks, bars and beats, and seconds into each other, and gives every bar's start and the next line. The gallery has a song that goes from 4/4 to 7/8 and back, with a glide.
- See it: that song in the gallery, bar numbers and position right.
- Must stay true: the same answers as `crates/time`. A bar before a change can be short. Reading it on every frame reserves nothing.
- Approach: its own small folder in `app/`, since `look/` knows nothing of songs. Give #113 the list it asks for.
- Checks: every example in `crates/time/examples.json`, in `./check quick`.
- Needs: nothing for the maths. #113 for the picture.

**2. Note tools: the frame, with transpose and octaves.** Opus.
- Done: a tool is one file with a name, help and settings, found by itself. It takes some notes and gives the changes. Transpose, Octave up and Octave down are there.
- See it: add a test tool as one file, and it's listed.
- Must stay true: a note pushed out of range refuses the whole thing, with how many. Notes keep their ids. What happens when two land on one place is settled once, for every tool.
- Approach: describe settings the way nodes do.
- Checks: worked examples; random clips, where the result is always valid and undo is exact.
- Needs: #58, #59.

**3. Swing, humanise, reverse and snap.** Sonnet.
- Done: all four. Swing takes an amount and 1/8 or 1/16. Humanise takes timing and velocity, and a seed.
- See it: swing at 60 % twice is the same as once.
- Must stay true: 50 % swing is straight. The same seed gives the same notes. If two notes land on one place the longer stays, and it says how many went.
- Checks: worked examples in 4/4, 7/8 and triplets; random clips.
- Needs: 2.

**4. Agents can use the note tools.** Sonnet.
- Done: the `shape` step works as tools.md shows, with `bars`, and `find` lists every tool with its help.
- See it: an agent swings a clip over real MCP.
- Must stay true: a new tool needs no change here.
- Checks: each tool's help example runs. An unknown tool is refused, with the ones there are.
- Needs: 2, #102 (`edit`, which leaves this step out), and `find`: no core ticket yet.

**5. Few points from many values.** Sonnet.
- Done: a list of timed values becomes few points, within a stated distance of every value.
- See it: a 4-bar sweep of about 500 values becomes a handful of points, drawn over each other.
- Must stay true: usable from `stage` with no window, because "Keep what I'm hearing" uses it. Distance is measured in the unit's own scale. A sudden jump stays a jump. A switch or a choice gives only `hold` points.
- Checks: random curves, with jumps and holds.
- Needs: #58, #69 (units and scales), and question 2.

**6. A full-size song draws smoothly.** Opus.
- Done: with 30 tracks, 300 bars, 1,000 clips and 50,000 notes, our code takes under 4 ms a frame while playing, and under 8 ms while zooming or scrolling.
- See it: the full-size song in the gallery, on the Mac, with frames counted by the Tester.
- Must stay true: the pictures in plan/look haven't changed.
- Approach: first keep what stands still apart from what moves. If zooming is still too slow, draw clip bodies and notes with WebGL2 on one surface behind the lanes. Not one surface each: browsers allow only a few. Agree with the chief designer to do #76 here, since it's the same code.
- Checks: a script makes the song. A check measures our own time per frame, counting processor time.
- Needs: nothing. It uses a made-up song. The chief designer's yes, since it changes `look/`.

**7. Zoom, scroll and follow in Song.** Opus.
- Done: designer-1's "The timeline": zoom, scroll, following, 8 empty bars after the end, "Whole song", the Grid menu, and jumping from the ruler. A clip that starts partway into its loop is drawn right, with a mark at each repeat.
- See it: open a song that goes to 7/8 at bar 9, zoom in, press 0.
- Must stay true: names and ruler stay put. One object answers where a beat is.
- Approach: `range()` in `SongView` becomes that object. `Placed` in model.ts gains how far into its loop a clip starts.
- Checks: beat to pixel and back, for random zooms and signatures.
- Needs: 1, 6, #113. A jump that waits for the next bar comes from the live epic (its L2). Until then it jumps at once.

**8. A file of its own for each lane, tab and tool button.** Opus.
- Done: Song, the open track and the editor are split up. Another epic adds a lane, a drawing over a track, a tab or a notes tool button as one file. A tab can be opened at something, uses its own keys while focused, and takes dropped files. Clicks select, and an open track keeps its level, Mute and Solo.
- See it: a small example of each, in tests only.
- Must stay true: none of them owns song data. One that fails shows that it failed, and the rest carry on. Nothing looks different otherwise.
- Approach: files found by name, as `app/panels/<id>.tsx` will be. A lane gets the timeline object, the track and the grid.
- Checks: the examples, one of them made to fail; the pictures.
- Needs: 7.

**9. Select, move, copy and delete clips.** Opus. Builds the shared drag and selection.
- Done: designer-1's piece 3, with selecting bars.
- See it: drag a clip into the middle of a longer one. Both parts keep their pattern, and one undo restores it.
- Must stay true: many clips moved together never trim each other. If someone removes what's being dragged, the drag ends and says who.
- Checks: one browser drag; Escape changes nothing; the rest as plain logic.
- Needs: 8, #61 with the additions in section 5, #106.

**10. Trim, split and rename clips.** Sonnet.
- Done: designer-1's piece 4, and renaming.
- See it: shorten a clip from both ends, pull back, and every note returns.
- Must stay true: a split changes nothing you hear, except that a held note starts again at the cut.
- Checks: random splits, compared by the notes that play.
- Needs: 9.

**11. Copy between Song and Clips.** Sonnet.
- Done: "Put in the song", "Copy to Clips", their notices with Undo and Change, and double-click on an empty slot.
- See it: copy, change the copy, and the original is the same.
- Must stay true: it's the same copy `edit` makes, with the clip's automation. Nothing launches.
- Checks: both ways, and a full column making a new row.
- Needs: 9, #61, #111 (notices).

**12. Add, rename, duplicate, reorder and delete tracks.** Sonnet.
- Done: designer-1's piece 12.
- See it: delete Kick, and the notice names the tracks that lost their trigger. Undo, and they duck again.
- Must stay true:
  - A duplicate keeps its own sends, its own trigger and what macros move in it. What other tracks send to the original, or trigger from it, stays with the original only.
  - Deleting says which tracks now go nowhere and are silent. The sends that led to it go too: mixing is settling that with the chief architect.
- Checks: duplicate and delete in random songs; undo is exact.
- Needs: 8, #61 (copy, with section 5), #106, question 5.

**13. Sections.** Sonnet.
- Done: designer-1's piece 13.
- See it: move a section, and no clip moves.
- Must stay true: a section can start off a bar line after a signature change, and is drawn where it is.
- Checks: one of each action, as plain logic.
- Needs: 7, #106, question 5.

**14. The tempo, signature and key panel.** Sonnet.
- Done: the top bar button's panel shows and changes what's true at the playhead, adds a change from here on, and removes one. Tempo says "Stay" or "Glide to it". Key is a note and a mode.
- See it: put 7/8 at bar 9. The lines change, no note moves, and the notice counts clips that no longer start on a line.
- Must stay true: the first tempo and signature can be changed but not removed. An odd key an agent wrote is shown as it is.
- Checks: random changes, comparing every note before and after.
- Needs: 1, #106, #113 (the button and its empty panel), questions 4 and 5.

**15. Tempo and signature changes in the ruler.** Sonnet.
- Done: a row under the bar numbers, only when there's a change after bar 1. Click one for its panel, drag it to move it. A glide is a slope.
- See it: glide from 100 to 140 while playing. The top bar counts up, and the playhead stays with the sound.
- Must stay true: clips, sections and later changes stay where they are in beats.
- Checks: the playhead against the program's own position, across a glide.
- Needs: 7, 9 (the drag), 14.

**16. The note editor: seeing notes.** Opus.
- Done: designer-1's piece 5: 12 px rows that scroll, key names, repeats with a line between, the clip's own start and signature, and "Other notes".
- See it: open Bass in Song. Each note is exactly under its place in the lane above.
- Must stay true: 2,000 notes scroll smoothly. The same editor in Song, Clips and Sound.
- Approach: change `Notes` in editor.tsx, which draws rows and repeats already but adds up from the clip's position and steps in sixteenths.
- Checks: screenshots, in 4/4 and 7/8.
- Needs: 8.

**17. The note editor: changing notes.** Opus.
- Done: designer-1's piece 6.
- See it: while a clip loops, add a note just ahead of the playhead and hear it on this pass. Delete one that's sounding, and it stops.
- Must stay true: the note you put down replaces one with the same start and pitch. Two people changing different notes in one clip both succeed.
- Checks: those two, on rendered sound, through the program with no window.
- Needs: 9, 16, #97 (edits while playing), #106, question 3.

**18. The step grid.** Sonnet.
- Done: designer-1's piece 7.
- See it: paint in 7/8 and in triplets, swing it, and hits sit off their boxes but can still be cleared.
- Must stay true: rows come from the track's Notes boxes, in order.
- Checks: which box a hit is nearest to, for random notes and grids.
- Needs: 17.

**19. Velocity, loop length, and copying notes.** Sonnet.
- Done: designer-1's velocity strip and piece 10, and cut, copy and paste of notes between clips.
- See it: set "Loop 2 bars" on a 4-bar clip, then 4 again, and every note is back.
- Must stay true: a shorter loop hides notes and never removes them.
- Checks: paste into a clip in another signature.
- Needs: 17, #113 (the taller editor).

**20. Hear a note when you press a key or drag one.** Sonnet.
- Done: pressing a key at the left, or dragging a note to a new pitch, plays it through the track's instrument.
- See it: nothing appears in the log, and nothing is saved.
- Must stay true: it never waits for a bar, and stops when you let go.
- Checks: the note is in the sound, and the song is unchanged.
- Needs: 17. Core: playing one note without changing the song. No core ticket yet.

**21. Tool buttons and their panels.** Sonnet.
- Done: designer-1's piece 9. Buttons and panels come from the tools' own descriptions.
- See it: with notes selected, only those change. Escape in a panel puts everything back.
- Must stay true: each let-go is one edit, all in one group, always worked out from the notes as they were when the panel opened.
- Checks: a new tool file shows up as a button with no other change.
- Needs: 2, 3, 17.

**22. Automation: seeing it.** Opus.
- Done: designer-1's piece 17: the lane menu, several lanes, macros and Master under "Shared by the whole song", and the setting's value now.
- See it: pick Filter: Cutoff. The line matches what the knob does.
- Must stay true: a line drawn straight is what's heard, in the unit's scale. Hold points are drawn as steps.
- Approach: `Track.automation` in model.ts holds one curve of 0 to 1. It becomes a list of curves with real values and each setting's scale.
- Checks: random curves, the drawn height against the value the engine gives.
- Needs: 8, #92, #108, #106 with live values (section 5).

**23. Automation: drawing it.** Opus.
- Done: designer-1's piece 18, with freehand.
- See it: draw a filter opening, and hear it.
- Must stay true: changing one stretch never changes the line outside it.
- Checks: the rendered value against the drawn curve.
- Needs: 5, 9, 22, #61.

**24. A clip's automation, and who's winning.** Sonnet.
- Done: designer-1's piece 19.
- See it: turn the knob: "Held by You". "Back to automation" gives it back.
- Must stay true: the order is core.md's: hand, ramp, player, clip, arrangement, stored value. The lane only shows it and never works it out.
- Checks: a screenshot of each. The order itself is tested in #108.
- Needs: 23, #108, #111.

**25. Record moves: the recording.** Opus.
- Done: while recording is on, a held knob's values become points in the curve core.md names. From on to off is one group.
- See it: with no window, turn a knob over a 4-bar loop. It's heard on the next time round, and one undo removes the pass.
- Must stay true: values land where they were heard. On release, an old curve carries on. A setting with no curve keeps its old value up to the move, and stays where it was left after it. Paused, nothing is recorded.
- Approach: in `stage`, on top of #108. Write an edit when the knob is let go, and each time the loop goes round. So if the program stops, at most the turn since then is lost.
- Checks: scripted turns, across a loop, a tempo change and a launched clip; stopping the program partway.
- Needs: 5, #61, #97, #98 (values on the running clock), #108. The chief architect's yes.

**26. Record moves: in the window.** Sonnet.
- Done: designer-1's piece 20. The line grows behind the playhead, and the notice says what was recorded.
- See it: record a sweep, play it again, undo it in one step.
- Must stay true: nothing else on screen moves. Red is only for recording.
- Checks: one browser test.
- Needs: 22, 25, #111.

**27. Stutter fills.** Sonnet.
- Done: designer-1's piece 21. The first fill on a track adds a Stutter last in its sound, in the same undo.
- See it: 1/16 into 1/32 is one sound that speeds up. Leave a gap, and it grabs again.
- Must stay true: a fill is ordinary automation of `hold` and `slice`. Touching fills are one catch. Cutting one ends the first a tick early, so the second starts exactly on its beat.
- Checks: starts on the exact sample across a tempo change; a click at a cut.
- Needs: 23, #70 (the real stutter), #61 (put a node in).

**28. An agent's change, seen where you're editing.** Opus.
- Done: designer-1's "When an agent is changing it", in the note editor, the lanes and on the timeline.
- See it: Moss has a change waiting on the bass. What's new and what's going have dashed edges, with who, when and Cancel.
- Must stay true: your selection and place stay. What's shown matches what will land.
- Checks: random waiting changes: what's drawn once they land is the song.
- Needs: 17, 23, #94, #106 with what waiting changes contain (section 5).

## 4. What can start, and what runs side by side

| When | Tickets |
|---|---|
| **Now** | 1 and 6, side by side. Neither needs the core |
| After #58 and #59 | 2, then 3 |
| After #113 | 7, then 8. Both change the same files as 6, so one after the other |
| After #58, #69 and question 2 | 5 |
| After #61, #106 and 8 | 9 and 16, then 10–13 and 17. 14 needs only 1, #106 and #113 |
| After #102 and `find` | 4 |
| After #92, #106 and #108 | 22, then 23, 24, 27. 25 needs #97 and #98 too |

- **Everything that changes a real song in the window waits for #106,** which waits for #93, #98 and #108. Until then only 1–3 and 5–8 can be finished, and part of 16.
- 9 and 17 hold up the most. Do them first in their lines.

## 5. What to ask the core lead to add

**To #61 (larger actions):**
> - Clear a stretch of the timeline on one or more tracks, with nothing in its place. Clips inside it go, and ones across its edges are trimmed or split.
> - Put, move or copy several clips at once, on one or several tracks, as one change. The ones being moved are lifted out first, so they never trim each other.
> - A clip cut at its start keeps its pattern: `from` goes on by as much as was cut.
> - Copy a track with everything in it. Cables into its nodes are copied, such as its trigger and what macros move. So are its own sends. Cables that other tracks send to it, or take from it, aren't.
> - Moving or adding a note or a point where there already is one replaces it.
> - Replacing a stretch of a curve leaves the value outside that stretch as it was, so a line that crosses an edge gets a point there. The value at that point follows the unit's scale.

**To #106 (the window):**
> - A clip on the timeline says how far into its loop it starts.
> - The window gets the value now of moving settings, only for those it asks for. They can be dropped, like meters.
> - A change that's waiting comes with everything it adds, changes and removes, so the editor can draw it.
> - The position is where the song is heard, after delay is evened out.
> - For each track: whether it follows the timeline, plays a launched clip and where that is in its loop, or is stopped.

**Who builds the steps in `edit`:** #102 says the core builds `curve`, `copy` and `move`, and leaves note tools to us. So `shape` is ticket 4. **`find` has no ticket yet,** and #102 doesn't mention it.

## 6. Questions for the chief architect

Only what the plan doesn't answer.

1. **What happens when playback reaches the end of the song?** It ends with its last timeline clip. Pick: it plays on in silence until someone stops it, so launched clips and later edits carry on.
2. **Where does "few points from many values" live?** Pick: `song`, beside "replace a stretch". `stage` uses it for Record moves and Keep. It needs each setting's scale, and so does cutting a line at an edge. Can the list `song` is handed say the scale?
3. **Does removing, shortening or moving a note that's sounding end it at once?** Pick: yes, with the box's ordinary release. You agreed to this by message on 22 December, but it isn't in core.md or #97.
4. **What may `song.key` hold?** Pick: a note and one of seven modes, such as "F minor" or "D dorian", because players work with it. Anything else is refused.
5. **Can an agent do these through `edit`?** Pick for each:
   - Duplicate a track: `copy` takes a track too.
   - Clear bars: a step `{"clear": ["bass", "drums"], "bars": "17-24"}`.
   - Move a section, or a tempo or signature change, and set a track's colour and place in the order: `set` takes every field by its name in the song format, such as `section@33.at`.
6. **Playing one note through a track without changing the song.** You agreed to it on 22 December. Which ticket? Pick: a small one on `stage`, after #108. The instruments epic probably wants it too.
7. **Writing the jump down.** You said a jump in a curve is a `hold` point just before the new value. song-format.md doesn't say so. Pick: one line there, saying "one tick before".

## 7. The 27 answers against the plan

**In the plan as answered:** 1, 3, 4, 5, 6, 8, 9, 11, 12, 14, 15, 16, 18, 19, 23. The song's size is there for tracks and notes, but not for clips (1,000) or curve points (20,000).

| | What's different or missing |
|---|---|
| 2 | A clip has a loop length but no loop start. Nothing needs one |
| 7 | The song ends at its last timeline clip. The answer was the last clip or section. Fine for us. Mixing was told the old one |
| 10 | How to store a jump isn't written down (question 7) |
| 13 | There's one more: a player, between a ramp and the clip's curve |
| 17 | Replacing a stretch is there. Turning many values into few points isn't (question 2) |
| 20 | Several clips at once isn't in #61. The rest is |
| 21 | A person's edit lands at once. Ending a deleted note isn't there (question 3) |
| 22 | Missing (question 6) |
| 24 | In #106, except what waiting changes contain |
| 25 | The shared examples are there. "As heard" isn't |
| 26 | Core.md keeps it. #106 doesn't say the window gets it |
| 27 | Live values for the window are missing |

## 8. Agreed with others

- **Instruments:** fills are stepped automation of `hold` and `slice`. Changing `slice` keeps the caught sound. "Turn into a sample" is a button beside the note tools, given the track, the clip and any selected stretch in beats. The patch editor's tab can be opened at something, uses its own keys while focused, and takes dropped files.
- **Mixing:** the duplicate rule in ticket 12. Level, pan, mute and sends are ordinary settings, so our lane automates them. They're asking the chief architect about sends left behind when a track is deleted. Whether Master gets a row in Song is between designer-1 and designer-3; the plan here has none.
- **Live playing:** Keep uses #61 and ticket 5. Their next-8-bars strip and flags use ticket 1's bars. Their flags and launched-clip drawing go in ticket 8's place for drawing over a track.
- **Chief designer:** #113 (bar lists, taller editor, one button), #111 (held knobs, notices) and #76 (Clips drawing, to be done with ticket 6 if they agree) aren't ours to build, except as said.

## 9. Left out

- Duplicating or deleting bars so later music moves, moving a section with its music, and strong beats in 7/8. product.md doesn't ask for them.
- Looping a stretch while editing. That waits for the owner.
