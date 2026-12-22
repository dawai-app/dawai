# Live playing: the screens

For epic #5. The pictures are in [index.html](index.html): open it in Chrome. Each part below is written to go into its ticket. Delete a part, and its picture, when its screen is built.

**True everywhere**
- A person and an agent doing the same thing look the same, except for the shape and name of who asked.
- Dashes mean it hasn't happened yet, and always come with words. Full track colour means it's sounding.
- "Next bar" is said when it lands at the next bar line, otherwise "in 3 bars".
- Everything can be reached with Tab, and focus is always visible. Text has a contrast of at least 4.5 to 1, and marks and outlines 3 to 1.
- A refusal says what happened and what to do. Nothing fails silently.

## Grid (L5)

**On screen.** One column per track: name, clips, Stop, then mixing's strip (102 high, full column width). First column: Row buttons, Stop all, and mixing's Master level.

**Clip states.** Resting, focused, open in the editor (bar along the bottom), waiting ("Next bar", or "Moss, 2 bars"), playing (filled, with a moving line), playing and waiting to restart ("Restarts"), varied by a player ("Player: Pico"). An agent's clip waiting while paused says "Moss, on Play".
**Track states,** beside the name: nothing when a clip is launched, "song" when it follows the timeline, "stopped" when silent. A waiting stop reads "Stops next bar".

**What each action does**
- Click a clip: it launches at the next bar and opens in the editor. Clicking the playing clip restarts it. Option-click only opens it.
- Another clip on the same track replaces the one waiting. A person's launch beats an agent's for the same bar.
- Row: launches that row's clips. Tracks with an empty slot there carry on. Stop and Stop all: silent from the next bar, until a launch or "Back to the song".
- While paused, a person's launch starts the music at once, from the next bar line. An agent's waits for Play.
- "Back to the song" is in the top bar only while something is launched, stopped or held. It lands on the next bar and reads "Back to the song, next bar" until then. It also releases held ramps.

**Empty and very full.** No clips: "No clips yet. Make one in an empty slot, or copy one from Song." No tracks: "No tracks yet. Add a sound from Sounds, or ask an agent." Columns shrink to 96 wide, then the grid scrolls sideways. Clips shrink to 72 high, then the rows scroll. Names, Stop, strips and the first column stay in view. Long names are cut with "…" and shown in full on pointing.

**Keys.** Arrows move and open the clip in the editor without launching. Enter launches. Option-Enter launches the row. Backspace is arranging's (delete), so it never stops anything. Space is always play or pause.

**Check.** Pictures of: a busy grid, every clip state on every track colour, empty, and 30 tracks by 12 rows. Moving with arrows never launches. After a click on a clip, Space pauses and doesn't launch.

## Launching from Song (L6)

**On screen.** Up to three launch buttons, 24 x 24, in each track's header, with the same marks as the grid. With more than three clips there are two buttons and "…", which lists every clip by name and "Stop Bass". The clip playing or waiting always has a button.
**While launched.** From the playhead on, the arrangement dims but stays readable and editable, under a line in the track's colour that says "Launched: Rolling", "Launched by Moss: Late night" or "Stopped".
**Keys.** Tab reaches the header, left and right move between buttons, Enter launches. In the menu: up, down, Enter, Esc.
**Check.** Pictures of following, waiting, launched, stopped, 12 clips and the open menu. Launching here marks the same clip in Clips.

## About to land (L7)

**On screen.** Everyone's waiting changes, soonest first: who, what, when, Cancel. A person's launches, jumps, stops and waiting ramps are here too. Launching a row is one entry.
**States.** Empty: "Nothing is waiting to land." More than five: "Show all 12". Paused: "on Play". Landed while the pointer or focus is in the list: the row stays, grey, "landed", and goes when they leave. Replaced: "replaced by yours". Cancelled too late: "Too late to cancel: “Swap to Rolling” has landed." with Undo if it was an edit, and no button if it was a launch.
**Keys.** Tab to the list, up and down between rows, Enter cancels. Focus then moves to the next row.
**Check.** Pictures of usual, empty, 12 waiting, landed and replaced. No row moves under the pointer.

## Next 8 bars (L8)

**On screen.** Bar numbers, and a label where each change lands, in the colour of the track it changes. A change to no track is grey. A running ramp is a solid block up to where it ends.
**Very full.** Two lines per bar. With more than two on a bar: the first, then "+19 more". The person's own come first. A label is cut at the next one. Past the eighth bar: "5 later".
**States.** Nothing waiting: only bar numbers. Paused: "Paused. These land once you press Play." With a different time signature the bars are as wide as they are long.
**Actions.** Clicking a label opens the Agents tab and focuses its row. "+19 more" and "5 later" show the whole list. Cancelling happens there, not here.
**Keys.** One Tab stop. Left and right move between labels, Enter does what a click does.
**Check.** Pictures of usual, a ramp, 20 on one bar, empty, paused.

## Flags on Song's tracks (L8b)

A dashed line where the change lands, with the shape of who asked. Several on one track and bar are one flag with a number. A change to no track has a flag on the ruler. Pointing at or focusing a flag says who, what and when. Clicking it does what a label in the next 8 bars does. **Check.** Pictures of one, several and zoomed right out, on a bright and a dim clip.

## Ramp (L11)

**On screen.** What, "to", target, "over", bars, Ramp. "What" lists the macros, then the setting last touched. Any other setting gets there with "Ramp…" in its knob's menu, or R on a focused knob. It uses the setting's own units.
**States.** Ready. Already there: "Energy is already at 35%." Not usable: "Use 0 to 100." Waiting: "to 90%, next bar" on the knob, and Cancel in About to land. Running: a mark at the target, "to 90%, 2 bars left", and a row under the ramp control with Stop. More than two running: "2 more". Finished or stopped: the knob stays there, "Held", with "Back to 35%".
**Grabbing the knob.** The ramp ends for good, with no jump. The knob's new place is an ordinary edit, and undoing it gives the song's old value. The message, once: "You took over Energy. The ramp has ended."
**A second ramp on the same setting** replaces the first, from where it had got to.
**Keys.** Tab through the fields, Enter in any of them starts it. Arrow keys on a ramping knob count as grabbing it.
**Check.** Pictures of ready, refused, waiting, running, three running, held. A grab halfway leaves no jump in the value.

## Players (L16, and "Keep as" in L19)

**On screen.** Who, what it is, what it's on, what it does, and its buttons on a second line. "Add player" is under the list and in a clip's own menu. It offers Vary and Repeat, and says which clip it's for.
**States.** Empty: "No players running." Waiting to start: "next bar" and Cancel. Running: Stop. Stopped: "stopped", with Remove and Start. Switched off: "Switched off: it used too much of the computer." or "Switched off: it stopped working.", with Remove and Start. No clip selected: "Pick a clip first, then add a player to it."
**Keeping.** On a clip: "Keep as notes". On a setting: "Keep as automation". Both keep the last full loop and stop the player, as one undo: "Kept as notes in “Offbeat”. Hat variations has stopped." On the whole song neither is offered: Keep what I'm hearing covers it. Too early: "Hat variations hasn’t finished a loop yet. Try again in 2 bars."
**Keys.** As About to land. Left and right move between a row's buttons.
**Check.** Pictures of each state, each kind, empty and the open menu.

## Keep what I'm hearing (L14)

**One press** keeps the last 8 full bars where they were heard. What's launched keeps playing.
**Messages**
- "Kept the last 8 bars as bars 15–22." With Undo and Change. If clips were there: "They replaced 3 clips there."
- "Kept the 5 bars played so far, as bars 1–5."
- "Nothing to keep yet. Play at least one full bar."
- "That was the song as written, so there’s nothing new to keep."
- "Couldn’t keep those bars. The song hasn’t changed." With Try again.

These stay until dismissed or 10 seconds pass, and don't go while pointed at or focused.
**Change** opens a box under the button: how many bars, and where. It works on the bars that were kept, however long it's open, and one Undo returns to before either. It says what will be replaced before you press Keep. Too many bars: "Only the last 10 minutes are remembered: 305 bars."
**If the song jumped** during those bars, the press opens the same box, "Where should these 8 bars go?", with the end of the song filled in.
**If someone has edited the kept bars since:** "Can’t change it: Moss has edited those bars since. You can keep them somewhere else."
**Keys.** Tab, Enter keeps, Esc closes the box and focus returns to the button.
**Check.** Pictures of each message and each box.

## Stop agents (L9)

**One press,** at once: cancels every waiting agent change, and stops the players and ramps agents started. Stopped ramps are held where they got to. A person's own things and all launched clips carry on.
**Never switched off,** so there's no need to check first.
**Says.** "Stopped 2 players and 1 ramp, and cancelled 3 changes. Clips keep playing. Agents can still make new changes." It leaves out what there was none of. Nothing: "Agents had nothing running." Failed: "Couldn’t stop the agents. Press again, or press Pause to stop the music."
**Keys.** Cmd+. anywhere, even in a text field.
**Check.** Pictures of the messages. A person's own player is still running afterwards.
