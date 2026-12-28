# The new window: its tickets

**DRAFT**, by chief-designer-1, 27 December 2026, checked against main at `13c488c1`. The owner picked drawing F: "F, let's go with that". The drawing is `design-f.html` on branch `aaw/chief-designer-tidy`, commit 5a4f7e7a, and becomes [plan/design/](../../design/). Delete this file once every ticket here is on GitHub.

## For every ticket here

- **The drawing is what the screen is checked against:** open it in Chrome, with the busy and the nearly empty song, at 1440 × 900 and 1080 × 600. It doesn't settle letters, spacing or how a knob is drawn: those are plan/look.md and app/look.
- **After every merge dawai works whole.** No button that does nothing, and nothing that could be done yesterday is gone. Old and new may stand side by side for a day.
- **Behaviour stays:** what's heard, what waits, saving, faults and undo, as plan/look.md has them. Only where a thing stands, and what it's called, changes.
- **Reached by keyboard,** and `problems(page)` passes in every state.
- **Pictures in the pull request:** both sizes, busy and nearly empty.
- **Yes:** chief-designer-1, on the pictures.
- **Names** are in plan/look.md, "Words" (until that's merged: branch `aaw/designer-6-f-plan`).
- **Not drawn and not written here?** Ask chief-designer-1. Don't invent a control.
- **Mac app:** it's Electron, so only Chrome's engine counts. Safari needn't work.

# Part 1: the frame

F1 to F4 change the same files (`frame.tsx`, `window.tsx`, `views.css`), so one after the other. New things go in files of their own from the start. After F4 the frame stands, and the owner gets a copy. Then F4b, and after it F5 to F8 side by side. F9 can start at once.

## F1. The browser stands at the left, Agents at the right, and both open and close

**Why first:** it's the change people see most, and everything else finds its place around it.
**Done when**
- Two buttons at the right end of the top bar, "Browser" and "Agents", with an icon and a hint. Agents has the number of upcoming changes on it. Each opens and shuts its panel, and looks pressed while it's open.
- The browser is at the left, in all three views: 256 px, 206 in the small window. It holds today's Sounds tab, whole: search, what the menu shows, Add, Use, import, a recording's menu. `/` opens it with the search ready.
- Agents is at the right, 236 px: Upcoming changes, Players, History, as today.
- When dawai is first opened the browser is open and Agents is shut. In a window narrower than 1200 px both are shut, except the browser in a song with one track or none. Opening one there shuts the other. After that the window remembers, in the Mac app's own browser storage and never in the song: one small file for that, which F3 and F4 use too.
- "Master" and "About" stay as tabs beside Agents until F7 and part 2 take them.
- While Master is clipped, a red "Clipped" stands in the top bar before these buttons, whatever is open. Pressing it opens the Master tab.
- **Notices** float at the bottom right of the view, above the editor's panel, so they never cover its knobs. With Agents open they're at its foot, as today.

**Replaces:** the panel at the right with its four tabs always there; the tab "Sounds".
**In the drawing:** the two buttons at the right of the top bar.
**Builds on:** the icons, as a new shared control in app/look: a button with an icon, a name read aloud, a hint, and room for a number. At least 24 px to press.

## F2. The top bar: icons, and what stood in the left column

**Done when**
- After Play and its three small buttons: the position, then "Record automation" and "Capture" (each an icon with its word; only the icon under 1200 px), the song's name, the tempo, then Song, Clips, Sound.
- At the right: Volume (a small level lying down), the names of who's here, then the icons "Connect an agent", "Re-enable automation" and "Stop agents".
- "Re-enable automation" is bright with a number while something is off, and dim when there's nothing to turn on. Its hint says what's off.
- "Stop agents" is dim while agents have nothing waiting or running. `Cmd .` works as before.
- Volume does all it does now: starts quiet each time, "Muted", "No sound", what's heard behind the handle. "Starts quiet each time" goes in its hint.
- The signature and key go in the tempo's panel. The bar shows only the tempo.
- "Loop 17–20", "Back to Song", "Solo: Bass" with "Clear solo", "Not saved" and "Restart to hear" (today "Not heard yet") stand after the tempo when they apply, as today.
- The bar never runs over, down to 1080 px, with all of those at once. What gives way, in this order: names (then "2 more"), the words beside icons, the button to the next section, the song's name. Never: Play, the position, "Not saved", "Clear solo", the loop, a moved tempo.

**Replaces:** Volume, "Record moves" and "Turn automation back on" in the left column; the buttons "Stop agents", "Keep what I'm hearing" and "+".
**In the drawing:** the top bar, and "Looping, solo" and "Not saved" in the strip above it.

## F3. The left column goes, and macros stand in a row you open

**Done when**
- A button "Pinned" in the top bar, before Browser, with an icon and how many there are (only icon and number under 1200 px). It opens a row under the top bar, over the whole width, with a knob for each of the song's macros: name and value beside the knob. `K` opens it and goes there. It stays open until it's pressed again, in all three views, also after a restart.
- A knob there does all that a macro's big knob does today: the mark of who or what moves it, "Automation off", "To come", its menu, Rename, Remove. What it moves opens by pressing its name.
- "+ Macro" at the row's end. With no macros: "Nothing pinned." and "+ Macro".
- Picking what a macro moves works as before, and so do the cables in Sound: they start at the row while it's open, and aren't drawn while it's shut.
- More knobs than fit take a second row, and then the row scrolls.
- "Ramp…" is now **"Fade to…"** in the menu of the same knobs, levels and pans. It opens a small panel beside the knob: "To", "Over … bars" and "Start on next bar". Refused, it says why there. One that runs is in Upcoming changes with "Stop".

**Replaces:** the whole left column: big knobs, "Moves 4 things", the Ramp box.
**In the drawing:** press "Pinned"; right-click a knob for "Fade to…".
**Leave room for:** pinned knobs of racks, in part 4.

## F4. The panel below opens from a track's name, in all three views

**Done when**
- A bar at the foot of the window, always there: the chosen track's name in its colour as a button, and "Show" or "Hide" at the right end. In Sound it comes with the mixer in part 2, so until then today's editor stays as it is there.
- Pressing a track's name opens the panel with that track. The same name again, "Hide" or Escape shuts it. Then the keyboard is back on the name.
- While it's open, its bar has the tabs Notes (or Steps), Sound, Automation, Stutter, then "+ Add" in Sound. The tools of a tab stay with the tab.
- Each view remembers whether it's open. At first: open in Clips, shut in Song. In a window under 1200 px, shut in both.
- What's chosen stays in sight above the panel. The panel's top edge can be dragged, as today.
- In a low window with the panel open in Clips, the clips and the row of Stop buttons stay above it, whole, and the rest of the mixer gives way. "Mixer" in the panel's bar brings it back by shutting the panel.

**Replaces:** the editor that's always open in Clips, and "Close" in Song.
**In the drawing:** Clips and Song, press "Bass", then press it again.

**→ After F4 the owner gets a copy.**

## F4b. The window's code in smaller files; nothing visible changes

Asked for by chief-architect-1, so that parts 2, 3 and 4 can be built side by side.
**Done when**
- `frame.tsx` has a file each for the top bar, the pinned row, upcoming changes and the Agents panel. `window.tsx`: its one long function is split the same way.
- `views.css` is a file per part, and `model.ts` has its types by part.
- The mixer, the graph, racks and the browser each have a folder of their own under `app/views`, and what they ask of dawai a file of its own under `app/link`.
- Every picture is the same as before, and no test changes except where a file is imported from.

**Yes:** chief-architect-1.

## F5. Upcoming changes only take room while something waits

**Done when**
- The strip with the next 8 bars stands above the song and the clips while something waits to land, a loop goes round or a launch waits. Otherwise it isn't there. In Sound it isn't there at all: the Agents button has the number.
- It comes and goes without anything jumping under the pointer: not while the mouse is pressed, and not within a second of a click.
- "Paused. These land once you press Play." is as before. The sentence for an empty strip goes.
- The messages that stand in its place ("The sound has stopped", "Can't reach dawai", "Opening your song…") still stand there, in all three views.

**Replaces:** the strip that's always there.

## F6. Quiet: what isn't in use steps back

**Done when,** in Song's rows and under the clips
- Mute and Solo that are off, the button that unfolds a track, and "+ Add" are dim words with no ground until the track is pointed at, chosen, or has the keyboard. Then they're as bright as now.
- Stop is dim under a track where nothing plays.
- Of a track's numbered clip buttons in Song only the one that plays or waits shows, until then.
- Empty slots are only a little darker than the window. The names of scenes are plain dim words.
- Nothing moves when it appears: its room is always kept. No fading for people who asked their Mac for less motion.
- Contrast still passes for what's dim, and what's out of sight is still read aloud and reached by Tab, which shows it.

**In the drawing:** compare a track you point at with the one beside it.
**Rule for plan/look.md:** "a dim word on its own can't be pressed" now has this one exception. The hint says what it does.

## F7. The song's own panel: songs, export, about

**Done when**
- The song's name opens "Songs": the open one, the others, New song, Make a copy, and then "Export…" and "About this song…".
- "About this song…" shows today's About text in the panel at the right, with a button to shut it. Saving, "Keep mine", characters left and the notices are as they were, and "Show it" on a notice leads there.
- The tab "About" is gone.

**Replaces:** the tab "About". "Export…" opens the Master tab at Export until part 2 moves it.

## F8. The small window and the rare states

**Done when** each of these has a picture at 1080 × 600 and 1440 × 900, and nothing overlaps, runs over or is cut off without "…": looping with a solo and a launched clip; not saved, and failing to save; the sound stopped; can't reach dawai; two versions; a song opening; no song; a tempo that's moved; recording; five agents; picking what a macro moves; three notices at once. All with the pinned row and both panels open and shut.
Mend what's small in this ticket. What isn't small goes to chief-designer-1 with its picture.
**Comes after** F1 to F7.

## F9. The new words, everywhere else

The list of names is in plan/look.md (designer-6's pull request). Takes the place of #1708.
**Done when**
- Every name on the list is the same in menus, notices, hints, the page with the keys, the Mac's menus, History and what's read aloud.
- Labels have one to three words. An explanation is in the hint, or gone. Warnings about loudness, lost work and what gets replaced stay whole.
- Song files and the names in agents' tools stay. What agents are told a person sees has the new names.
- Two pull requests: first the words the window writes itself, then those that dawai writes (in `crates`), which needs chief-architect-1's yes.

**Not here:** the top bar, the panels and the macros. F1 to F4 bring their own new words, so nobody waits for the other.

# Part 2: the mixer, sends and Master

M1, M2 and M5 can start beside the frame, M2 and M5 only in the gallery. M8 puts them into the window after F4, and M3, M4, M6 and M7 come after that.

## M1. Master is a track like the others, and its limiter an effect like any other

The window's half. The core's half is #1733 and goes first. The window's half of #1436, #1707 and #1546 is written, but was never run, on `aaw/builder-280-3234`.
**Done when**
- Master has "+ Add". An instrument is refused there, for agents too, in the same words everywhere.
- The limiter is turned, switched off, removed and put back in Master's Sound tab. Added again, it lands last, only as a starting place.
- **Any order (the owner, 27 December):** effects on Master can stand in any order, also after the limiter and after Master's level, by the menu and by dragging. The limiter can be replaced like any other effect. Nothing refuses it or warns. By the menu: #1816.
- The last cable into the end of Master can't be removed by hand: Master would be silent, and that isn't an order.
- The Master tab has no Limiter section. "Match −14 LUFS" stays there, with the hint "Turns Push on the Limiter." Without a limiter the button isn't there and nothing is said about it (the owner, 27 December: "We don't need the warning text").

**Must stay true:** new songs start with a limiter, and what dawai does after Master to protect the Mac's output doesn't change.

## M2. Sends are small round knobs

**Until M8, it's only in the gallery,** in its own folder (app/views/mixer) with its own CSS file and a screen test, so nobody sees anything half done. It doesn't touch the frame's files (`frame.tsx`, `window.tsx`, `views.css`) while F3 and F4 are open.

**Done when**
- A shared control in app/look: a round knob of 24 px, in the colour of the track it sends to, that does all a knob does: drag, arrows, typing a value, its menu, "To come", what moves it. An unused one is a faint ring.
- Every track that receives a send has a letter, A, B, C…, in the order of the tracks. The letter stands before its name everywhere.
- Under each track in Clips: its sends as knobs with their letters. An unused one is out of sight until the track is pointed at, chosen or has the keyboard. Its place is kept, so a send is always at the same spot.
- Four fit. With more tracks that receive sends, the first three stand there and "+2" opens the track's output panel, where all of them are.
- Pointing at a knob brings out the track it goes to, and pressing a letter opens that track.
- The first touch of an unused send makes it and turns it: silent at first, and one undo.
- One that would make a feedback loop is a dot, and says so on pointing.
- "→ Drum bus" stands under the track instead of "To Drum bus +1". It opens today's panel with where it goes, where a send is taken, and "Add a send".

**Replaces:** "To Master +3" in Clips. "Listens to Kick" becomes "Sidechain: Kick" and moves to its device and to the output panel.
**In the drawing:** Clips.

## M3. Clips: Master stands at the right, always in sight

**Done when**
- Master has the last place at the right and never scrolls away: its name, a tall level, and its devices as a list with "+ Add". Pressing the name or a device opens Master in the panel below. An effect can be dropped on it (with the browser's B2).
- The tracks scroll beside it. Names of scenes stay at the left.
- With too many devices for the height: "+3 more", which scrolls the list, in red if one of those isn't working.
- It's the same column as in the mixer (M5), not a second one.

**Replaces:** Master at the left foot of Clips.

## M4. Song: sends in each row, and Master at the foot

**Done when**
- Each track's row has its sends as knobs, in columns under their letters.
- Master is the last row and never scrolls away: level, loudness, its devices in a line, "+ Add".

## M5. The mixer for the panel below, under Song and Sound

**Until M8, it's only in the gallery,** in its own folder (app/views/mixer) with its own CSS file and a screen test, so nobody sees anything half done. It doesn't touch the frame's files (`frame.tsx`, `window.tsx`, `views.css`) while F3 and F4 are open.

**Done when**
- "Mixer" stands beside the track's name in the panel's bar in Song and in Sound. It, or `X`, opens and shuts the mixer. In Song a track's name goes back to the track.
- A column for each track: name, output, a row for each send with its amount in dB, pan, level, Mute, Solo. The rows have the names of the sends at the left. Unused sends are faint rings here, not hidden.
- Master at the right, as in Clips. Once M4 is in, its row at the foot of Song goes while the mixer is open, so it's never there twice.
- Pressing a track in the mixer under Sound shows its graph above.
- In a small window the mixer is 292 px high and still has all of it.

**In the drawing:** Song and Sound, press "Mixer".

## M6. Loudness, export and measuring open from the LUFS reading

**Done when**
- A button with the loudness stands with Master in all its places: "−9.4 LUFS": the last 3 seconds, moving while the song plays (#1385), and "– LUFS" while paused, in the first 3 seconds and in silence. It comes as `loud` in `place`.
- It opens a panel: the whole song's loudness, with when and for which bars it was measured, and "Measure again" once the song has changed since; the aim, "Match −14 LUFS", Export WAV and stems, and Measurements, all as in the Master tab today. Without a limiter on Master "Match −14 LUFS" isn't there and nothing is said about it.
- "Clipped" stands on Master's level until it's pressed. In Sound, where only Master's name shows, the name says "Master clipped". This panel says what it means and has "Clear", which takes both away. The red "Clipped" in the top bar (F1) goes, once Master is in sight in all three views.
- The tab "Master" is gone, and the panel at the right is only Agents (and About while it's open).

**Replaces:** the tab "Master".

## M7. One key to Master

**Done when** `Shift M` opens Master's devices in the panel below, in Song and Clips, and Master's graph in Sound, with the keyboard on its first device. Again, or Escape, goes back to where the keyboard was. It's on the page with the keys and in the Mac's menu.
**Why:** by Tab alone it's hundreds of presses.

## M8. The sends and the mixer go into the window

**Done when** M2's knobs, letters and output stand under each track in Clips, in place of "To Master +3", and "Mixer" and `X` open M5's mixer in the panel below in Song and in Sound. All that today's output panel does still works. If the graph (G7) is in already, the editor below Sound goes now.

# Part 3: the graph

## G0. Today's graph moves into its own folder; nothing visible changes

**Done when** the Sound tab's graph is in app/views/graph, with its CSS in a file of its own there. Every picture is the same as before, and no test changes except where a file is imported from. #1736 then has this part done already.

## G1. The large graph, with the list of tracks

**Until G7, it's only in the gallery,** in its own folder (app/views/graph) with its own CSS file and a screen test, so nobody sees anything half done. It doesn't touch the frame's files (`frame.tsx`, `window.tsx`, `views.css`) while F3 and F4 are open.

**Done when**
- At the left a list of all tracks, Master at its foot, "+ Track" before it. Choosing one shows its graph in all the room beside it. Today's Sound tab is that graph, only larger.
- "Track" and "Whole song" above it. (Song's button that zooms out is now "Show all", so "Whole song" means one thing.) "Whole song" shows **today's rows with their cables**, unchanged, until G4 redraws them. So nothing is lost meanwhile.
- The Level at the graph's end has the track's level, pan, Mute, Solo, sends and output.
- Its sends are today's list until M2's knobs are there.

**Replaces:** Sound with its rows and the editor below them.

## G2. The same graph, low, for the panel below

**Until G7, it's only in the gallery,** in its own folder (app/views/graph) with its own CSS file and a screen test, so nobody sees anything half done. It doesn't touch the frame's files (`frame.tsx`, `window.tsx`, `views.css`) while F3 and F4 are open.

**Done when**
- The graph can be shown low, with each device's knobs in one row, the ones that move them under it, and no pictures, so that an ordinary track fits a panel of 356 px without scrolling down.
- Everything that works in the large one works here.

## G3. A small picture on each device

**Done when** at full size each device shows what its knobs do, drawn from their values as they're heard: a filter's curve, a waveform, an envelope, how a compressor bends, an EQ's curve. The shapes that exist in app/look are used. A device with nothing to show has no empty frame.
**Can wait** for the rest of part 3.

## G4. "Whole song": every track and where it goes

**Done when**
- Each track is one card with its name and devices, in order from instruments through groups and sends to Master. Thick cables are outputs, thin ones sends, each in its track's colour.
- Pointing at a track brings out its own cables and fades the rest. Pressing it opens its graph.
- What today's rows show is here too: silent is dim, failed is red, what waits is dashed, what a macro moves lights up when the macro is pointed at.
- 200 tracks stay quick, by `npm run speed`.

**Replaces:** the rows from G1.

## G5. Zoom, and moving devices by hand

From #1634. **Done when**
- Zoom with "−" and "+", a pinch, and Cmd with the wheel. At 60 % a device is its name; letters never shrink.
- A device is dragged by its name to another place in the order, in and out of the Notes box. A line shows where it goes, and beside the pointer it says so. Ask dawai at the drop and say its reason if it refuses; while dragging, say only what's certain, such as "Stays on Bass". `Option` with the arrows does the same.
- **On Master a device can be dropped anywhere,** also after the limiter and on either side of Level. The line stands there as in any other place, without a warning.
- **To another track, once #1755 is in main** (the move itself is #1742). Beside the pointer: "To Bass". Afterwards a notice with "Undo" says only what the person couldn't have expected, in this order:
  - turned down: "Clap is on Bass now, 6 dB quieter so it isn't suddenly loud."
  - a new name, because the old one was taken: "Filter is on Bass now, as Filter 2."
  - both: "Clap is on Bass now, as Clap 2, 6 dB quieter so it isn't suddenly loud."
  - neither: no notice. The device is chosen where it landed.
  The number is the one dawai gives, in whole dB; under 1 dB it isn't mentioned. How the window learns the number and the new name is written on #1755. The outcome has `turned_down: [{id, by}]`, missing when nothing was.
  Expect large numbers: beside effects, sends or another pan, an instrument comes in 15 to 20 dB quieter. Show that case in a picture and try it by ear. If it bothers people, chief-architect-1 makes it a ticket.
- "Tidy" shows once something has been put somewhere by hand.

## G7. The new graph goes into the window

**Done when**
- Sound shows G1's large graph, and the panel's Sound tab in Song and Clips shows G2's low one. Today's is gone from both, and all it could do still works: by mouse, by keyboard, and for what agents just did.
- The notes of a track are reached in Song and Clips. The editor below Sound goes once the mixer is there (M8), whichever of the two comes last.

## G6. Cables by hand

From #1634. **Done when** a cable can be pulled from an LFO, an envelope or a sound to a knob or a device, and cut, as plan/look.md has "Connecting by mouse". Pulled to a knob it already moves, it says "Already connected". By keyboard: "Map to…" for what an LFO or envelope moves, "Map to macro…" on a knob, and "Disconnect" in the menus. The last cable into the end of Master can't be cut: it would silence everything.

# Part 4: racks and macros

K1 is chief-architect-1's to shape. Nothing about racks shows in the window before K1 has undo, copying a track, and saving.

## K1. Racks in the core

On GitHub: #1763 to #1767.

A rack: neighbours on one track, with a name and knobs of its own that move only what's inside. An instrument, effects or both; a whole Notes box may be inside, but not a part of one; on Master, effects only, in any order and on either side of its level, with or without a limiter (its level itself isn't in a rack); no rack in a rack. Agents make, open and turn them too.

## K2. The window shows racks

**Done when** a rack is a frame in the graph with its name, its knobs and its devices, and folded it's one device with its knobs and the names of what's inside. The cable goes through it. A rack an agent made looks the same (agents get racks with #1765, once this is in). Whether it's folded isn't in the song: each window keeps it for itself, as it does with open panels, and folding is no undo step. Rename, Duplicate and Remove work. On Master a rack can stand on either side of its level.

## K3. Making one and taking it apart

**Done when** `Shift`-click picks devices next to each other, and "Group into rack" or `Cmd G` makes a rack of them. "Ungroup" takes the frame away and nothing you hear changes: a knob that moves something stays on the track as a small device, drawn like an LFO, and one that moves nothing goes. A device dropped between two in a rack joins it, and one dragged out leaves it, with a word about knobs that lose it. Everything is one undo.

## K4. A rack's knobs

**Done when** "+ Knob" makes a knob, and then clicking a knob inside the rack maps it. "Done" or Escape ends that. The first one mapped gives it its name. Cables show what each moves. "Map to…", "Disconnect", Rename, "Fade to…" and Remove are in its menu. By keyboard too, also from the rack's menu: the menu shuts when mapping begins.

## K5. Pinning

**Done when** "Pin" in the menu of a rack's knob puts it in the row behind "Pinned" (F3), with its track's colour, and "Unpin" takes it out. It's the same knob in both places. A pin is saved with the song, can be undone, and agents see it. A copied track or rack has none of its knobs pinned. A rack moved to another track keeps its pins, and they take the new track's colour. "Show its rack" goes there.

## K6. The whole rack off and on

New work in the core, last, and only for a rack that the sound goes straight through. **Done when** a rack has one switch, and what's inside keeps its own. Until then the window shows no switch on a rack.

# Part 5: the browser, in steps

## B1. Listening before using

**Done when** pressing a sound or a recording in the browser plays it, at a safe loudness, without putting it in the song. Pressing again, or another, stops it. It isn't in History. "Add" stands on the chosen row.
Nothing new in the core: `try_sound` plays dawai's own sounds and the song's samples. An effect can't be listened to, so pressing one only chooses it. A sound ends by itself after 30 seconds. While an agent plays with the sound off, the row says "Unmute first".
By keyboard: the arrows only move from row to row, Enter plays and stops, and → goes to "Add" on that row, as in every list. Space stays the song's Play. It's heard over the song while that plays, and the row that plays shows it. What a press on a row does today, it does with "Add".

## B6. The preview at the browser's foot

**On GitHub: #1893, and the core's part #1892. Those hold, not this draft.**

**Comes after** B1, and a small one in the core for the shape of dawai's own sounds. A sample's shape is there already.
**Done when** the foot shows what was last listened to: play or stop, its name and its waveform, with a line that moves while it plays, as drawn. Before that it says "Click to preview. Drag to a track." (the second half once B2 is in), with "Import…" beside it. It keeps one height, so the list above never jumps.

## B2. Dragging out of the browser

**On GitHub: #1890 and #1891. Those hold, not this draft.**

**Done when** a sound, an effect or a recording is dragged onto a track (in Song, Clips, Sound and the mixer), between two devices, onto Master, to an empty slot, or to "+ Track". The place lights up, and beside the pointer it says what will happen: "Bass: between Filter and Drive". Where it can't go, it says why. The notice has Undo.
- **On Master an effect goes exactly where it's let go,** also after the limiter: "Master: after Limiter". Dropped on Master itself, it goes where "+ Add" puts it with nothing chosen.
- **An instrument on a track that has one** takes its place, and says so before it's dropped: "Bass: replaces Saw". Never silently. Beside it, "+ Track" lights up too.
- **A sample on an empty slot** of a track with no sound yet gives the track that sound and makes a clip that plays it once: "New clip: Harbour rain". On a track that has an instrument it's the same as dropping it on the track.
- By keyboard: "Add to…" in the row's menu.

## B3. Categories

**Done when** All, Instruments, Effects, This song (and later Racks and Folders) stand under the search, each row with its icon and a word about what it is. Replaces the menu in Sounds.
- Racks and Folders aren't shown before they exist (B4, B5).
- The search looks in the chosen category. With nothing found there, but something elsewhere: "Nothing in Effects." and "Search all". This song without samples: "No samples in this song yet." and "Import…".
- In the narrow browser they stand on two lines, as drawn. The one that's chosen is remembered as long as dawai is open.

## B4. Your own folders

**Done when** "+ Folder" adds a folder, dawai looks through it for sounds, and they're found by the search, heard and dragged like the others. A folder that's gone says so. dawai never changes what's in it: said once, when one is added. What's used is copied into the song.
**Core first.** One ticket for looking through folders and one for the window.

## B5. Saving racks

**Done when** "Save to browser" on a rack puts it under Racks, for every song. One dragged out is a copy. A rack with recordings brings them along.
**Core first.** Core and window go in as one, recordings too.

**On GitHub: #1915 (saving, the list, adding, removing) and #1916 (rename, replace, listening), and the core's part #1909 to #1914. Those hold, not this draft.**

**The window's part** (28 December, asked for by epic-lead-1). The core's part is chief-architect-1's. The core's tickets are #1909 to #1914. Nothing of it shows until all of it works: no "Racks" in the browser, and no "Save to browser" in a menu.

**1. Saving**
- "Save to browser" in a rack's menu saves at once, under the rack's name. "Saved Growl to the browser.", with "Show it", which opens the browser at Racks with that row chosen.
- **The name is there already:** it's saved beside it. "Saved as Growl 2. Growl was there already.", with "Replace" and "Show it". "Replace" puts the new one in Growl's place, and Growl 2 is gone: "Replaced Growl in the browser.", with Undo. A name differs only if it reads differently: "growl" is Growl.
- **What's saved** is what's in the rack: its devices, knobs, what they move, and its recordings. Its pins stay with the song. A rack that's off is saved on, so a copy is never silent for no reason.
- **What joins it to the rest of the song** can't come along, and that's said in the same notice: a sidechain from another track, or a macro or an LFO where one end is in the rack and the other isn't. "Saved Growl to the browser, without its sidechain from Kick." and "…, without its connection to Energy.", whichever way round it goes. Two are both named: "without its sidechain from Kick and its connection to Energy". More are counted: "without 3 connections to the rest of the song".
- The song isn't changed, so it's no edit, and Cmd Z passes it by.

**2. In the list**
- A category "Racks", between Effects and This song. Under it two headings, "Instruments" and "Effects", each by name. An instrument rack is one with something in it that makes sound by itself. Any other is under Effects, also one with only controls in it, such as an LFO and a knob. If two of one name are ever there, both are listed.
- A row: the rack's icon, its name, and what's inside in the order of the sound: "Saw, Filter, Echo". It ends in "…" where there's no room. A search finds a rack by its name and by what's inside, and its row there says "Instrument rack" or "Effect rack", as other rows say what they are.
- One an agent saved ends in "by Moss", which is never cut: "Saw, Filt… by Moss". No shape, because a shape is somebody who's here now. The person's own say nothing.
- **Needs a newer dawai:** the row is dim and says so in place of what's inside. **Can't be read:** "Can't be read", in red. Neither can be dragged, added, played, renamed or replaced, only removed. dawai never removes one by itself.
- Those two have no sort, so they stand last, under a heading of their own: "Can't be used".
- None yet: "Right-click a rack to save it here."

**3. Listening**
- **An instrument rack** plays one note, as every sound here does: middle C, or the note it's made for, at the loudness it has once it's added, for 30 seconds at most.
- **A rack of effects** isn't heard, as a single effect isn't. A press only chooses it. Playing the chosen track through it would be better, but that's another feature, for effects too.

**4. Renaming and removing,** in the row's menu, as for a sample under This song
- **Rename:** typed where it stands. A name that's taken is refused under the row: "There's a Growl already."
- **Remove** acts at once: "Removed Growl from the browser.", with Undo. Songs keep their copies.
- **Undo** is only in the notice, for Remove and Replace. After a Replace it gives back Growl as it was, and the new one is Growl 2 again. dawai keeps what was taken out until it is next started, so that Undo always works while the notice stands. Neither is in History, and Cmd Z doesn't reach them.

**5. Dropping it, or Add and Use.** The same drag as #1890, with the same words and one Undo. It comes in folded, unpinned and with its own copy of everything.

| What | Let go on | What happens | Words |
|---|---|---|---|
| Rack of effects | a track, between two devices, Master | as one effect: at the end, or exactly there | To Bass, To Master |
| Rack of effects | "+ Track" | not possible | Effects need a track |
| Rack of effects | inside a Notes box or an open rack | no place is offered there: the line stands before or after it | To Bass |
| Instrument rack | a track with no sound, "+ Track" | as an instrument | To Bass, New track |
| Instrument rack | a track with a sound | takes the place of the sound. Clips, and effects after it, stay | Replaces the sound on Bass |
| Rack with only controls | wherever a rack of effects can go | on the track, but with no place in the sound, so no line is shown | To Bass |
| Instrument rack | a track whose sound is in a rack | takes the place of that whole rack, with its effects, and says which. With more sounds on the track, all go | Replaces Growl on Bass, Replaces Growl and 1 more on Bass |
| A single instrument | a track whose sound is in a rack | goes inside that rack, as today | Replaces the sound on Bass |
| Instrument rack | Master, or a send or bus | not possible | Only effects can go on Master |

By keyboard: Add and Use, as for the other rows.

**6. When an agent saves one**
- Agents may save new ones. They never rename, replace or remove one, whoever saved it: what's in the browser is for every song, and the person who has it isn't always there. A name that's taken gets a number, and the agent is told the name it got.
- The person sees "by Moss" on the row. No notice, and no line in History: an older copy of dawai couldn't read a song with such a line.
- This is the first thing agents may write outside the song. plan/agents.md doesn't have it, and that file is the owner's.

**7. What the window needs from dawai**
- **The list,** sent whole when a window comes and again when anything in it changes, by anyone, whatever song is open. For each: `saved` (a number that stays the same while dawai runs, also when it's renamed), `name`, `holds` (the devices' names in the order of the sound), `sort` ("instrument" if something in it makes sound by itself, "effect", or "control" if it has only controls), `by` if an agent saved it, and `wrong` (`newer` or `unreadable`) in place of `holds` and `sort`.
- **Save:** the rack's id. The answer has `saved`, `name`, `beside` if the name was taken (the `saved` of the one that has it), and `without`, what stayed behind, each with a kind and a name: `{"is": "sidechain", "name": "Kick"}` or `{"is": "control", "name": "Energy"}`, where the name is of what's outside the rack.
- **Replace:** `saved` and `beside` from that answer. **Rename:** `saved` and the name. **Remove:** `saved`. Replace and Remove answer with something that **Bring back** takes.
- **`add_sound`** takes `saved` as it takes `sound`, with `to` and `instead`, and in the same edit the new rack can be put in an exact place, as an effect is. Its answer has the new rack's id. While dragging, the window has to know that a track's sound is in a rack: it does already.
- **`try_sound`** takes `saved`.
- **`takes`** says that dawai has all this, so a window with an older one shows none of it.
- **Refusals** come with what's wrong and what to do, as elsewhere: the disk is full, the song's rack is gone, the saved one is gone or can't be read. They stand under the row, or in a notice for "Save to browser".

**Not in this:** "Save to browser" for a single device, which plan/look.md also has. It stays out of the device's menu until it works. A device can be grouped into a rack first.

**Clashes with:** #1890 (app/views/browser/carry.ts and sounds.tsx), #1893 (the browser's foot), #1839 and #1840 (a rack's menu and knobs). After all of them.
**Yes:** chief-designer-1, on pictures: Racks with some of each kind, one by an agent, one too new and one that can't be read; the notices of 1 and 4; one over each kind of place in 5. 1440 × 900 and 1080 × 600.
