# How dawai looks

The code is in [app/look](../app/look/index.ts). To see every control and view moving, run `npm run gallery` in `app/`. To change anything here, ask the chief designer.

## Four rules

They hold on every screen, so a person learns them once.

| | Says | So |
|---|---|---|
| **Colour** | which track | Nothing else has one: not buttons, macros, agents or the playhead |
| **Brightness** | it's sounding | A playing clip is filled with its track's full colour. At rest it's deep and dim. The rest of the app stays quiet. Paused, nothing is lit |
| **Shape** | who | You are a circle. Each agent gets the next shape: triangle, square, diamond. The name is always beside it |
| **Dashes** | it hasn't happened yet | Waiting changes, queued clips, the rest of a fade, a cable being drawn |

**What will go** and is still heard stays in its place, filled, with a dashed edge and "Goes at bar 20". For now that's a track, in all three views, a clip, in Song and in the grid, and a device, in the Sound tab and in Sound. Stop, Solo, Clear solo and "Back to Song" work as ever, its level and pan turn where they show (not one that automation or a fade had), and "Cancel, so it stays" keeps it. Nothing else changes it. A clip has its words in it or, where they don’t fit, on pointing. In the grid it’s “Goes at 80”. Its menu has only "Cancel, so it stays". A device keeps its place, without its knobs, with its cables as they were, and goes for good only when its bar comes. It can only be cancelled, and no cable can be drawn to it. It isn’t shown where something else has taken its place, such as cables someone has rewired since. A window opened meanwhile doesn't have it.

**What's new** and can't be heard yet has a dashed edge until its bar (a note or a drum step in the editor too, pale in the track's colour; one narrower than 8 pixels is only pale): a track, in all three views, with its clips, a clip, in Song and in the grid, and a device, which also says who adds it and "bar 25". A track or a clip has no words for it: "Goes at" is only on what goes, and Upcoming changes says the rest. One that's removed again before its bar was never heard, so it's just gone.

One colour stands outside them: **red**, for recording, clipping and failure. A word always says which, or "!" where there's no room for it.

## The window

What stands where. [The design](design/index.html) shows it: open it in Chrome.

- **Top bar,** left to right: Play; to the song's start, the section before and the next one; the position; Record automation; Capture; the song's name; the tempo; what's on or wrong (Loop, Back to Song, Clear solo, Not saved); the views Song, Clips and Sound; your volume; who is here; Connect an agent; Re-enable automation; Stop agents; then Pinned, Browser and Agents, which each open something.
- **Pinned** is a row under the top bar: the macros, the rack knobs pinned there, and "+ Macro". With none: "Nothing pinned. Right-click a rack’s knob to pin it."
- **Browser** is at the left: "Search sounds", then All, Instruments, Effects, Racks, This song and Folders. A click previews, and a sound or an effect is dragged to a track, between two devices or to Master. The chosen one has "Add", and there's "Import…". It's open in a large window, and in a small one only for a new song.
- **Agents** is at the right, closed until its button is pressed: Upcoming changes, Players and History. The button shows how many changes wait.
- **The panel below** has a button with the chosen track's name, and "Mixer", with "Show" or "Hide" at its right. The name shows the track: Notes, Sound, Automation and Stutter (only Sound and Automation for Master, a send or a bus). "Mixer" shows every track's output, sends, pan, level, Mute and Solo, with Master at the right, and a row for each send with its letter and name. A track's name, pressed, opens it below, and the same name, "Hide" or Escape shuts it. In a large window it starts open under Clips and shut under Song and Sound, and in a small one shut everywhere.
- **Master** is a row under the tracks in Song, a column at the right in Clips and in the mixer, and the last name at the left of Sound. While the mixer is open in Song, the row goes away.
- **Notices** float at the bottom right of the view, just above the panel below, so they never cover its knobs. With Agents open they're at its foot.
- **Keys:** 1, 2 and 3 are the views. Shift M opens Master's devices from anywhere. X shows or hides the mixer. / opens the browser with the search ready. K shows the pinned knobs. Escape shuts the panel below, after anything open over it. Cmd G groups devices into a rack.

## Everything else

- **Who just changed a track:** their shape shows right after its name in Song, Clips and Sound, once the change is heard, and goes when 4 bars have been played since. Paused, it stays. It's filled, in the plain text colour, or dark on a filled name. It never moves the name, and a long name gives way to it. The latest change shows, never your own, and an undone one goes at once. Pointed at, it says what was done: "Moss: made the filter darker, bar 21". Read aloud, the name is "Bass, just changed by Moss".
- **Who just changed a knob:** by the same rule, the shape stands at the top right of the knob whose setting they set, and of no other. A new sound, a cable and drawn automation mark none. Once you've set it yourself, the shape is gone, and undoing that within their 4 bars brings it back. While something moves the knob, or a hand is on it, that mark or wave stays and this one isn’t shown, and "To come" goes before it too. The automation-off mark gives way for those 4 bars: pointing at the knob still says it. Pointed at, the shape says what was done, and the knob is read aloud as "Cutoff, just changed by Moss". Nothing moves or interrupts. Level and pan have none: the track’s mark is beside them.
- **Ground:** dark bottle green, with clips like printed labels: flat, square, no shine or shadow. Only things that float have a shadow.
- **Tracks** get 12 colours. A new track or a copy takes the first colour no other track has, and when all are used they repeat in turn. The first eight are the easiest to tell apart.
- **Lettering:** Archivo, which comes with the app. 13 for most things, 12 for values and notes, 14 and wide for track names, 22 for the song's position. Nothing is smaller than 12.
- **One bright button** in each area. Selected is only a little lighter than the rest.
- **Off, stopped, undone, missing and failed are said in words.** Never by colour or striking through alone.
- **Undo** is only on edits to the song. What someone performed is one dim line.
- **Selected things that are drawn** have a solid pale edge. The keyboard's place is four corners.
- **Text in a panel that's only there to be read** has no frame when the keyboard comes to it, or it would look like a field.
- **Cables** in Sound go round things, never behind them, so each can be followed from end to end. A sound's cable is thick, in its track's colour, and dim when silent. Controls are thin and pale. A sidechain is thin, in the colour of the track it follows, and dims with it.
- **Filled or hollow shape:** in the top bar, filled is working now, and hollow is here: heard from in the last ten minutes, or with something waiting or running. With neither, it's hollow and says "quiet", and an hour after its last call an agent's name leaves the bar. Its lines stay. A call shows for at least a second, because most take a few milliseconds. A "look" that waits isn't work. It never says that an agent is connected or gone, because dawai can't know. In lists they're all filled.
- **Back and on,** three small buttons beside Play: "Song start", "Previous section" and "Next section", in thin lines, because a filled triangle is an agent. Their keys are Shift comma, comma and full stop. They jump at once, never start or stop the music, and Back never leaves bars that go round.
- **The top bar never runs over,** and gives nothing up unless it would. Names give way first. Then, a step at a time and each only if there's still no room: the words beside icons (Pinned, Browser, Record automation, Capture), which pointing still says; the loop's bars, an agent's name beside a solo and some of the song's name; things move closer; the button for the next section, then the button to the start; the song's name; and last of all the tempo, unless it's moved. While dawai can't be reached it keeps every part, and what can't be used is off.
- **The song's name** is a quiet button between the position and the tempo, at most 160 px wide, and 110 when there's no room. It opens “Songs”: the open one first, then the rest by name, then “New song”, “Export…” and “About this song…”. It says: "Opening another song stops playback. Launched clips aren’t in Song: capture them first." Cmd O opens that too, also from a field. The open song's row has “Make a copy”: it asks for a name, says that the copy opens and the song stays as it is, and the notice afterwards says which song it’s a copy of. It’s off while the song can’t be saved. When there's no room, the name isn't there, but Cmd O still works. When another song can't be opened, the one that's open stays, and the panel says why where it was pressed.
- **Tempo, signature and key** are one button in the top bar. It shows the tempo, and its panel has all three.
- **A number you drag:** up or down anywhere on the tempo, signature and key button moves the tempo that's heard, never the song's: 1 bpm, with Shift 0.1. A press that hardly moves is a click and opens the panel, where "Now" is what's heard (↑ and ↓ move it) and "In the song" is what the song has. While it's moved, the button says what's heard, with the shape of whoever moved it (none for yourself, the wave for a macro), ", to 96" while it fades, and beside it "Back to 126", or "Song’s tempo" in a song with tempo changes. The number and that button never give way. While somebody picks what a macro should move, the number has the outline of a knob that can be picked, and a press on the button connects the tempo instead of opening the panel; for an LFO or envelope it's faded. In the panel, "Map to…" and "Mappings" are under "Now". The macro counts it among the things it moves, with a row "Tempo", "up to -20 bpm", last in its list: the slider goes to 60 either way, and typing to 380. A line under the row says so if the macro has automation or a player, which don't move the tempo.
- **"Not saved"** stands after the tempo, in bright letters, for as long as dawai can't save. Its panel says what that means. It never gives way. When saving fails it's red, because something is wrong, and the panel gives the reason and what to do. While saving works there's nothing.
- **"Unmute"** is what the Play button says while an agent plays with the sound off. It's as bright, and the button keeps its width with all three words. Pressing it, or the space bar, turns the sound on from where the song is. Until then the position and the playhead are dim, no clip or note lights up, and the levels show nothing, because bright means heard. A notice says it once each time it starts: "Moss pressed Play. You won't hear it until you press “Unmute”."
- **Volume** is in the top bar, in all three views: a speaker and a short level. Pointing says "Your listening volume. Not exported." It's only what's heard here, never the song, so it isn't in History and Undo passes it by. It goes from "Off" to "Full", and reads whole dB in between. Each time dawai starts it's at −24 dB, and until somebody moves it pointing also says "Starts quiet each time". The handle is where it was put, and the bar behind it is what's heard, which rises slowly and falls at once. Two windows show the same one. When dawai was started muted, or has no sound at all, there's only the empty bar and "Muted" or "No sound", so it never looks as if it were turned down. Pointing at it says what it is, or why it can't be moved.
- **When an agent stops music you were hearing,** a notice says that an agent can start it again and you'll hear it, with "Stay quiet". It stays until the music plays or you've answered it.
- **Something that rings on after a pause,** or after the last key is let go while the song is stopped, gets a notice if it's still loud after 2 seconds: "Chords is still ringing.", with "Silence it". Shift Space does the same at any time, and pauses first if the song plays.
- **"Restart to hear"** stands before the names when something was changed while the song played and the player couldn't take it, so it's only heard after the next Play. That should hardly ever happen: every other change is heard at once. The first such change after each Play also gets a notice, which says whose it is when it's an agent's.
- **Off and quiet are two things.** What's off is a plain dim word with no outline and no ground. It keeps its place and size, can't be pressed, and says why on pointing. What's only sometimes needed is quiet until its track is pointed at, chosen or reached by the keyboard, and can always be pressed: a send with nothing in it isn't seen in Song and Clips until then, and is a faint ring in the mixer; Mute, Solo, "+ Add" and a "Stop" with nothing to stop are dim until then. Otherwise a word that can be pressed is bright, or has a ground behind it. A row of choices has a ground, so its words may be dim.
- **A key for something dawai can't do yet** says so in a notice, by its name.
- **What dawai can't do yet** is off, and stays as it is when pointed at. Pointing at it says "dawai can't do this yet.", and VoiceOver reads that out when the keyboard reaches it. "Record automation" isn't shown at all until it works, and nor is "Fade to…" while dawai can't fade. A clip in Clips isn't off, since pressing it opens it, but pointing at it says "dawai can't launch clips yet. This opens it below."
- **Names in the top bar** open a panel about that person. You're first, and the others stay in the order they came, whoever works. With more than four, someone who works takes the place of someone who doesn't. When there's little room they give way before any button does, into "2 more".
- **Notices** say what happened with one or two buttons, which go under the words when they don't fit beside. In Agents they take their room from its foot, so what it shows can always be scrolled into sight. A new one takes the place of the old. One about something undone goes as soon as that's redone, by anyone. What its “Change” opens stands where the notice was. They go after ten seconds, but not while pointed at or reached by keyboard, and never take the keyboard's place. Pressing one that goes by itself, or Escape when nothing else uses it, takes it away at once, so it's never in the way for long. When something failed, the notice stays until it's closed, and the next one goes under it.
- **Cmd Z and Shift Cmd Z** say what they did in the words of History: “Undone: changed Bass Cutoff from 400 Hz to 900 Hz.”, or “Redone: …”. Going back over your own undo of somebody else's change says “Brought back: Juniper added a clip to Bass.” With nothing left: “There's nothing of yours to undo.” Refused, it says “Not undone: …” and why, with a button to what's in the way, and the next Cmd Z tries the change before that one. These all go by themselves, also a refused one, unlike anything else that failed, so a few in a row don't pile up.
- **Another song was opened:** the window begins afresh in Song, paused, and a notice says who opened it and that the song before it, by name, is saved: “You opened “Rain 2”. “First song” is saved.” If somebody else opened it, it has a button that opens the one before again. What was wrong with the opened song comes right after its name in the same notice, before the other one, and the notice then stays until it's closed. It isn't red. When dawai starts with such a song, it says “Rain 2” is open, and what was wrong. Notices about the song before go.
- **A refusal** is said where the person did it, and stays until it's closed. What they did shows at once, and goes back without a flash. For something turned, dragged or drawn it's a notice: first what didn't happen, then why. A refused name stays in its field, with the reason under it. With several causes it shows three, each with "Show it", then "and 3 more". Something that had started and broke says so first, in red: “Export failed.”
- **Lists that change by themselves** hold still while they're used. A row that's gone stays, dim, and says "No longer waiting". New ones wait behind "3 new" in the heading. Leaving the list, or ten seconds without a move, lets them in.
- **History** goes back to before dawai was started. A quiet heading says the day where it isn't today.
- **Each row in History and Upcoming changes names its track,** before what was done, in the track's colour: "Bass: swap to “Rolling”". Several tracks are "3 tracks". The name gives way first: who, the time and the button never do. A line in History opens to show what the change did, in dawai's words, and "Show in the song".
- **Automation off:** once a hand, a fade or a player has moved a setting, its written automation stays off until someone asks for it back. A knob with room says "Automation off", with "Re-enable" under it; while a fade or a player still runs, it says how far or who. A setting without automation says "Overridden", with "Back to 35 %". The menu has the same, as "Re-enable automation". In a strip in Clips the button is "Overridden, go back". It isn't red or dashed: nothing has failed or is waiting. Once something is recorded into it, it comes back by itself: a knob with room and the lane then say "Automation back at bar 17", or "Automation back at the next Play", with "Re-enable" beside it, and "Re-enable automation" in the top bar doesn't count it.
- **The automation-off mark,** a crossed-out curve, stands for "Automation off" where there's no room for words: 16 px, on a bright ground. At the top right of a small knob, beside the quiet end of a level lying down and of a pan, which get 20 px shorter, and at the foot of an upright level. Pointing at it says it in full: "1.6 kHz, automation off since Moss's fade". On the level or pan it comes when the hand lets go or the fade ends. A send and Mute get none.
- **"Re-enable automation"** is in the top bar, bright with a count while something is off and at rest otherwise. When it ended somebody's fade or stopped a player, a notice says so. History has a line for it, whoever did it, that names each of them: “Moss re-enabled automation. Your fade on Energy ended.” It can't be undone.
- **"Stop agents"**, or Cmd ., also while typing, ends everything agents have waiting or running, and leaves what a person has, every launched clip, any solo and the loop. A notice says what ended and leaves out what there was none of: "Stopped 2 players and 1 fade, and cancelled 3 changes. Clips keep playing." With nothing to stop: "Agents had nothing running." An agent's tempo fade counts as a fade, and the tempo stays where it got to. If an agent turned the loop on: "Clips keep playing, and bars 17–20 keep looping." A song that was playing with the sound off stops too: "Stopped the song too. It was playing with the sound off.", or with nothing else "Stopped the song. It was playing with the sound off.", and with an agent's loop on "Bars 17–20 still loop." Each change that couldn't be cancelled is named with its moment, and then the notice stays until it's closed: "1 change stays, because something of yours needs it: “add Rain” at bar 20." There's no Undo in the notice; Cmd Z brings back all the cancelled changes at once.
- **A setting that isn't a number,** such as which sample plays, is no knob: its name and what's in it stand there as dim words, or "Nothing". Until a sample can be chosen there, that's all.
- **All the keys** are on one page, "Keyboard shortcuts", over the window: "?" (not while typing) or Help in the Mac's menu bar opens it, and "?", Escape or "Close" shuts it. What's open comes first after "Anywhere". While it's there, Space still plays and pauses, Shift Space and Cmd . still stop sound and agents, and no other key of dawai's does anything.
- **A hint** shows when the mouse points at something, and also once the keyboard has rested on it.
- **Menus** open with a right-click or Cmd Enter. While the thing has the keyboard, the keys its menu shows work without opening it. A menu keeps room for a tick before its lines only when one of them can have one.
- **The same words everywhere:** what takes something away says “Remove”, never “Delete”, and the key is ⌫. A minus a person reads is “−”, and typing takes either. A person reads “device”, never “box”, “node” or “module”, and “sample” for a sound file.
- **What’s read aloud for a button** begins with the words on it. A switch keeps one name, such as “Mute Bass” or “Loop bars 5 to 8”, and “pressed” says it’s on.
- **In Clips and Sound** the first track is the chosen one until the person selects one, and agents aren't told of that. When the selected track is removed, the next one is shown. In a small window, while the panel below is open under Clips, the strips give up their lower half to it, and "Mixer" brings it back. An empty track in Song says “No clips yet. Double-click to add one.”
- **Shapes,** such as an envelope, a filter or an EQ: bright is what's heard now, and a faint line is where you left it. There's a point for each thing to move, and what it says is under it. The points are the sound's own, so none can be added. Every setting is also a knob below, so nothing depends on dragging. Automation is drawn the same way, and there points can be added (#167).
- **Cuts in a sample** are quiet lines, and the one in use is bright. However close together they are, the nearest to the pointer is taken. Only a handle's name lies over them.
- **The editor's top edge** can be dragged, or moved by keyboard. The view above it always keeps some room. Double-click puts it back.
- **A device** has an On switch at its top, and its menu: Rename, Replace…, Duplicate, Group into rack, Save to browser, Sidechain…, Bounce to sample, Remove. The graph in the panel below works as in Sound, only lower: no small pictures, and knobs in one row.
- **A rack** is devices next to each other, grouped under a name, with knobs of its own. Pick them with Shift and click, then Cmd G or "Group into rack". Folded, it shows its name, its knobs and what's inside. Open, it's a frame with its knobs on top, "+ Knob" ("Add a knob to this rack. Then click what it should move.") and its devices. Its menu has Fold or Open, Add a knob, Rename, Duplicate, Save to browser, Ungroup and Remove, and a knob's has Pin or Unpin, Map to…, Rename, Fade to…, Type a value…, Automation… and Remove. A rack's knob moves only what's inside. A rack can't go inside a rack. "Ungroup" leaves the rack's knobs on the track as small devices, so nothing heard changes. A saved rack is in the browser under Racks.
- **Lines with controls,** such as a drum's rows, have each control at the same place on every line, with its name once at the top. A switch on such a line has a button’s ground when it’s off and is bright when it’s on.
- **A number in a narrow line,** such as where a slice starts, is 24 px high and looks like a field. Up or down drags it, as the tempo, with Shift finely, and the arrows move it. A click, Return or a typed digit opens it for typing in the unit it says; Return keeps and Escape puts it back, also in the middle of a drag. One drag is one undo. A screen reader gets a slider with its name, “Slice 3”, and the number as its value.
- **Typing a value:** Return on a knob, a level or a pan, or “Type a value…” in its menu, opens a field with the value that’s heard. A bare number is in the unit that stands there, on a pan it stays on its side, and one out of reach is refused.
- **What can't be chosen in a menu** says why: "Chords (would make a loop)".
- **Sizes:** at least 24 px to press, except notes, points and cuts in a drawing. There the nearest to the pointer is taken, and the keyboard reaches them too.
- **Between controls:** 4, 8, 12, 16 or 24 px.

A check fails when text is hard to read or under 12 px, when something is too small to press, when the keyboard can't reach it, or when focus doesn't show. It runs on all three views when they're ordinary, launched from Clips, very full, empty, with things missing, loading or failed, and with the sound stopped.

## The three views

Made with those controls in [app/views](../app/views/window.tsx), with made-up songs until the core is there.

- **Song:** a row for each track, under a bar of section names and numbers. A row has the track's name, numbers that launch its clips, its level, Mute, Solo, its sends and its lane. The arrow before it opens its automation and stutter under it.
- **A clip launched from Clips** covers its track's lane in Song with a label saying so, and the song's own clips fade until "Back to Song". The one in the top bar is for every track. A track's menu has its own "Back to Song", for that track alone, while it plays from Clips or is stopped.
- **Bars that go round** have a band over their numbers above the song: a little lighter, with thick ends and a bright line at its foot. Off, it's dim and thin. Waiting to start, it's dashed, beside the one that still goes round. Nothing outside it is dimmed, because dim means silent.
- **The loop's button** in the top bar is there for as long as there's a band, and says "Looping 17–20" or "Loop 17–20". With little room it's only the first word, and it never goes.
- **The next 8 bars** stand over Song and Clips while something waits, but not in a small window while the panel below is open. Upcoming changes always has them. They're shown as they'll be heard. Where the song goes back, it says "Back to 17", and the line is dashed while that's still waiting to happen. Where a waiting loop takes it forward it says "On to 33".
- **The selected track** has a pale bar beside it, as in Sound.
- **Something wrong on a track's lane,** such as a missing sample, is dark words on red, never faded. Where the words don't fit, "!" on red stands for them, and in a very narrow clip plain red. Pointing at the clip, or hearing it read, gives the words. A sample can be "Sample missing", "Sample can’t be read" or "Not enough memory", and its device says the same. When some of what a track plays is still heard, such as most of a drum kit, it's "1 sample missing", "2 samples missing", or for another reason "2 samples not heard", and the clips keep their notes. When none is, they show none. Pointing gives each sample's name and reason, the first three and then how many more. One that's only loading says "Loading", never in red.
- **A track's editors** are in the panel below. It opens when a track's name is pressed or a clip is opened. The view above gets lower, but doesn't zoom or jump. Notes shows the clip that was last selected on that track, or else the one that's heard, or else the one nearest the playhead. Automation and Stutter keep to the bars of the timeline above, and line up with it.
- **Notes** are named by the song's key everywhere in the window, with ♭ and ♯: the G♯ above C1 is A♭1 in F minor. With no key, or one with neither, they're sharps. Agents and files keep b and #.
- **The note editor** has its keys or drum names left of the first beat, so they never cover a note. What's outside the clip is dimmed, and a line shows where it repeats. Under Song, so is what of its loop a shorter clip never plays. It can still be edited, and pointing at it says “Not played: the clip is shorter than its loop.” A note is cut where its loop ends, in the lanes too, as it's heard. Long drum names take two lines. Up to nine drums show whole in the panel, and with more, half a row shows there's more.
- **The note editor zooms** as Song does, only sideways. Each clip opens whole and keeps its own zoom and place, also when it gets longer or shorter. Its bar numbers are always there above the notes, small and dim, and can't be pressed. "Show all" shows only while there's more to see. It doesn't follow the playhead until `F` is pressed, because a short loop would turn the page all the time. `F` again stops it. When what's playing changes in Sound, the new clip waits for the end of a drag or a pinch.
- **Song is zoomed and scrolled** under its names and ruler, which stay put. The Grid is beside the ruler and never moves, and "Show all" shows after it while there's more to see. While the playhead is out of view, "‹ Bar 17" or "Bar 17 ›" at the ruler's edge leads back to it. There are always 8 empty bars after the end, and the playhead turns the page. A clip that runs past the edge has no corners there, and a small mark at its foot is where it repeats. One that's waiting to land has a dashed edge.
- **Clips:** a column for each track, with its clips, Stop, Output, sends, pan, level, Mute and Solo, and "+ Track" after the last. The scenes are named at the left, with "+ Scene" and "Stop all", and read aloud as "Launch scene 2". Master is a column at the right. Names stay at the top, scenes at the left, and stops and levels at the bottom, however far it scrolls.
- **Sound:** the tracks' names at the left, with "+ Track" and Master at the foot, and the chosen track's graph. It ends in "Level": level, pan, Mute, Solo, sends and Output; Master's ends in "Output", with its level and loudness. A send is a knob there and in the mixer, not a device. Above the graph: "Track" or "Whole song", the name, "+ Add", "Group into rack" and the zoom.
  - **Whole song** is every track's devices in a row, on the way to its bus, its sends and Master. A thick cable is the output, a thin one a send.
  - **Under a device** that follows another track stands "Sidechain: Kick".
  - **Pointing at a pinned knob,** or reaching it by keyboard, brings out everything it moves, also through other macros, and fades the rest.
  - **Devices side by side** that no sound goes between have no cable and a gap. One that isn't joined up says "Not connected" and comes last, with a gap and no cable, or inside the Notes frame after what's joined up there. When no sound gets to a track's level, no thick cable goes there.
  - **With more devices than fit,** the graph scrolls, with a shade at the edge that has more. Master's short list, in Clips and the mixer, says "+3 more", in red if something in it isn't working.
- **A sound that goes back** through a Delay is a cable above the devices, with "Return from Filter" and "Remove" on it, where it goes into the Delay. It's dim, in the track's colour, while that Delay is off. Nothing warns about it, because it may howl on purpose.
- **Bars can differ in length.** The lines, numbers and position follow the song's own bars. Every fourth bar since the last change of signature has the strongest line. The next 8 bars are drawn equally wide, whatever their length.
- **The next 8 bars say what they're for** until something has waited there since the window opened: "What's about to change shows up here, in the bar where it lands." It's dim and stands still, and the bars move on behind it.
- **Fade:** "Fade to…" in the menu of any knob, level or pan that has something between two values opens a small panel: "Fade Energy", "To", "Over 4 bars" and "Start on next bar", with the keyboard in "To". A bare number is in the unit that stands there, as when a value is typed on the control itself. "To" begins at 90 % for a macro, and where it is now for anything else. Refused, it says why under the field. A fade under way is in Upcoming changes with its bars left, "Energy to 90 %", and its button is "Stop": the setting stays where it got to.
- **A fade in the next 8 bars** is as long as it takes. When it goes on past them, its end is open.
- **A waiting change in a track's lane** is a dashed line with who asked for it, or how many when several land together.
- **A waiting change that's undone** stays in Upcoming changes until its moment, dim, with "undone by Moss" in place of the bar and without Cancel. Neither it nor its undo has a mark in a lane or in the next 8 bars while both wait.
- **Stop** under a track says "Stops next bar" with a dashed edge until it does, then "Stopped".
- **Opening a clip without launching it:** Option-click, Option Enter, or its menu.
- **"Capture"** puts the last bars you heard into Song. Its panel asks how many, 4, 8 or 16, says which bars of Song they replace, and its "Capture" does it. The notice says which bars, with "Hear it", Undo and Change. So does the one after "Add to Song", which is one press. "Hear it" gives every launched or stopped track back to the song, goes to the first of those bars, plays if nothing is heard, and shows Song with them in sight.
- **The graph** runs left to right, from what makes the sound to the track's level, with what controls a device under it. A device nobody has placed is laid out by itself, and "Tidy" lines them up again.
  - **The "Notes" frame** holds the devices that run once for each note: in a sentence, a Notes box. It's just big enough for them, and doesn't fold. While a device is dragged over it, its edge is dashed. A device that can't go in goes back, and says why beside it.
  - **Sound keeps to its own line** until just before the device it goes to. Pressing a cable anywhere selects it.
  - **Connecting by mouse:** a small ring shows where a cable leaves: at the right of a device for sound, and for a control on top of an LFO or envelope and under a rack's knob. Drag it to a knob or a device. What it can go to is outlined, and the rest fades. Where it can't go, it's red and says why. A control let go on a device asks which setting. By keyboard it's "Map to…" for a control and "Connect…" for sound, and the graph says "Click a knob for Envelope to move", with "Done". A second drag to the same knob says "Already connected".
  - **Under 100 %** devices come closer and are only names, but letters never shrink. A failed one still says so.
  - **A device an agent will add** is all dashed. One that will go keeps its fill, with a dashed edge and "Goes at bar 25".
  - **It opens at the selected device,** not shrunk to fit. An agent's change never moves your zoom, scroll, selection or devices.
- **A track with no device that others play through** says so where it would say "No sound yet.", in Song and in its Notes tab: "Drums plays through this track.", "Drums and Hats play through this track.", or "Drums and 3 more play through this track."
- **A track whose sound reaches nothing** is dim in all three views as a muted one is, and its name stays readable. A launched clip on it says "Not heard".
- **A sample under "This song"** in the browser has a "⋯" menu (also a right click or Cmd Enter on its row) with "Rename" and "Remove". The name is typed where it stands. Remove acts at once, and a notice has Undo. While something plays it, it stays and its row says what: "“Chop” can’t be removed while Sampler on Bass plays it."
- **Drums** are edited as steps, everything else as notes.
- **Soloing** makes the other tracks look silent, their levels as when muted. The top bar says "Solo: Kick", with "Clear solo", which clears everyone's and can be pressed by anyone, like S.
  - **An agent soloed:** then its shape and name. **You soloed:** no shape and no name. **Two of them soloed different tracks:** only their shapes, and pointing at them says who did what.
  - **With no room for the whole of it** it says "Solo: 2 tracks", and only a track's own long name ends in "…". With no room an agent is only its shape. "Clear solo" never gives way. It's announced once, when it appears, with who did it.
  - **Someone else removes a soloed track:** a notice says so, "Moss removed “Bass”. It was soloed, so the other tracks are heard again." or "… Kick is still soloed.", with "Undo theirs".
- **A launched clip that can't be heard** isn't lit. Its line still moves, and it says "Muted" or "Not soloed".
- **When it's very full:** long names end in "…", waiting changes that don't fit are counted, such as "5 more", and lists scroll.

**When something's wrong with the whole window:**

- **The sound has stopped:** a message stands where the next 8 bars do. It says the song is saved, with one bright button, "Restart". When dawai said itself that it was stopping, nothing went wrong, so it says "dawai has stopped" and isn't in the failed look. After 10 seconds without a connection the window can't tell, and says "Can't reach dawai", that it keeps trying, and to leave dawai open if there's still music. Each of these messages is read aloud when it appears. When dawai went without saying how saving ended, after a fault or with the connection, it says "Your song is saved, except perhaps your last changes." If saving had failed it says that the last changes are gone, and if this dawai can't save, that everything is. Until the window can start dawai it says "Open dawai again to start it." instead of the button. Everything looks at rest. Buttons become plain words, handles go grey, and the views and tabs still switch.
- **The window has lost touch with the sound:** the same, but it says the music may still be playing, and comes back by itself. It shows only after half a second.
- **The connection broke during a change:** if nobody can tell whether it was made, a notice says what to check. If it wasn't made, it says that. A change is never made later by itself.
- **dawai's song has stopped because of a fault in dawai:** a red message in the same place, with dawai's own words: what's wrong as its title, and what to do under it. This one and the next may grow taller, since there's nothing below them. Wherever a message says to quit dawai, and in the "Not saved" panel, it says how: closing the window doesn't. There's no song to show, so the rest is blank. While music may still go on, it has the button "Silence it", and Space does the same as Shift Space there. After that it says that it's quiet.
- **Before there's a song:** nothing for half a second, then "Opening your song…". After ten seconds, "dawai is taking longer than usual" if it answers, and otherwise "Can't reach dawai". All are read aloud. If dawai couldn't start, a red message says why and how to try again. If only the last song couldn't be opened, it has one bright button, "Open First song". Another song never opens without a word.
- **On a knob, level or pan that something else moves,** the bright mark is what's heard: a knob's hand, or a line on a level and a pan. Where you left it stays: the knob's solid arc, or a hollow handle. The number is what's heard too, bright, with a small wave at a knob's top right. Pointing at it says where it was left. It names what moves it only when dawai says so: a macro has a line for it (“Moss: to 2 kHz, 3 bars left”, “Automation”), a smaller knob says it on pointing, and a level or pan in its bubble. Each pinned knob keeps room below it for a line of two rows, so nothing moves when one comes or goes. A smaller knob that says “Mapped: Energy” says instead, while something else has it, “moved by Moss”, “moved by you”, “moved by a fade” or “moved by automation”, also in room for two rows. A longer line ends in “…”, and pointing says it whole. “Re-enable” and “Back to 35 %” still take room of their own. In "Output" the number beside a place is what's heard, and the line under the amount says where it was left. For an agent's fade the agent's shape stands in place of the wave. A fade that has ended says “Overridden”, or “Automation off” with its mark when it has left automation off. A screen reader hears who and where to, but never the bars left, because they change.
- **On a knob, level, pan or amount that a change will set later,** everything stays at what's heard until the change lands. A thin dashed line in the dim colour goes from there to the waiting value, with a short plain tick at its end: outside a knob's ring, and beside a level's or a pan's line. If the two are close, only the tick shows. With a macro the tick stands where it will be heard, with the macro's part. With automation or a fade there's no mark, because the solid arc or the hollow handle is at the waiting value already. Pointing says "-30 dB, Moss: 0 dB at bar 20", or "once you press Play" while paused, and a macro's knob has it as its line. Of several that wait only the next shows. A person's first move takes the mark away, because that value won't come any more, and after Undo it's back. Mute, and a choice or a switch drawn as a knob, do the same: they show what's heard. Such a knob has its hand there and its tick at what waits: "Saw, Moss: Square at bar 20". Mute says "Mute" or "Muted" as it's heard, with a dashed edge, and pointing at it says "Moss mutes it at bar 20" or "Moss unmutes it at bar 20"; its clips are dim and its level empty only once it's silent. A first press works on what's shown and is heard at once. A tempo of the song, and how far a macro moves the tempo, show what's heard too, without a mark. A device's "Off", "Sidechain" and where a send is taken still show what the song has, and nothing says that it isn't heard yet.
- **A track's level** shows how loud it is, on the same scale as its handle: the louder of left and right, until the last of it has rung out. It goes up at once and falls slowly, so short hits don't flicker, and a muted track's is empty at once. An empty, dark well means silent. It shows the song, so it also moves while dawai is muted on this Mac. While dawai can't say how loud a track is, it's a thin line with the handle on it.
- **Over 0 dB:** only Master is marked, with "Clipped" in red on its level until that's pressed. It never misses one: it comes back with the next clip, and a window that opens later shows it too. It goes with another song. In Sound, where only Master's name shows, the name says "Master clipped", the second word on red. Master's loudness panel says what that means and what to do, and has "Clear", which takes both marks away as pressing "Clipped" does. A track over 0 dB has no red: its level's words add "peaks at +2.1 dB", the highest since the song last started.
- **Loudness:** the button on Master shows a number in LUFS that moves while the song plays, and "– LUFS" while it's paused. Its panel, "Loudness", has the whole song's measured number, "Target" (Not set, −14 or −9), "Match −14 LUFS" (it turns Push on the Limiter) or "No limiter on Master, so loud moments can clip.", "Export WAV…", "Export stems…" and "Measure".
- **"About this song…",** in the song's own panel, opens the [text about the song](song-format.md#the-text-about-the-song): one box of plain text. It saves by itself after 3 seconds without a key, and when the keyboard leaves it, so there's no Save button. One visit to the box is one thing to undo. While the keyboard is in it, no key does anything else, but Cmd . still stops agents. When someone else changes the text and nothing typed is unsaved, the box shows theirs. If something is, yours stays, theirs is shown above it, and you choose "Keep mine" or "Drop mine". From 1,800 characters it says how many are left. Over 2,000 nothing is cut off, and it isn't saved until it's shorter. What's typed and not saved is never dropped without a word: a notice says so when you've shut it, or another song was opened. It's saved too when the window closes or the Mac app quits. If it can't be, the Mac app asks "What you typed in About isn't saved.", with "Go back" and "Close without it" or "Quit without it"; a browser asks in its own words.
- **Cmd S:** dawai saves by itself, so there's no Save button. But people press the keys, so a notice says "Saved. dawai also saves by itself as you go.", only once everything asked for before it is really on the disk. If the disk is slow it says "Not saved yet." and why, in dawai's words, and that goes by itself: dawai still tries. If that fails, the "Not saved" panel opens. If the connection breaks first, the notice says the window can't tell.
- **Saving starts to fail:** a notice that stays says that the last changes couldn't be saved, and why. It's read aloud, and goes when the "Not saved" panel opens, which says the same, or when saving works again. It comes back only if saving fails anew.
- **A part of the song was lost, and it's open all the same:** a notice that stays until it's closed says first what's missing, and then that the rest is here. There's one for each thing, the most serious first and at most two at a time, and the next comes when one is closed: the last changes, the whole history, only the oldest part of it, a disk that can't tell whether a song is open somewhere else, one that's nearly full although the song is still saved, and that dawai couldn't note down which song was open. Nothing is dimmed or red, and no change numbers or file names are shown. If dawai knows it, the first gives the time of the last change that's there. Closed, it comes back only when dawai says it anew. The one about a nearly full disk goes by itself once that's over (#441).
- **A device fails while the song plays,** and dawai switches it off: it says “Failed, switched off” in red, and so does the Notes frame, a rack or “+3 more” with it inside. The person may be looking elsewhere, so a notice comes too, and it begins in red: “**Phaser on Bass failed.** It's switched off, and the rest plays on.” One that makes the sound goes silent, so there it says “It's switched off and makes no sound until it's started again.” Several share one notice: “**Phaser on Bass and 2 more failed.**” “Show it” goes to the first in Sound. The notice stays until it's closed or nothing is failed any more, and comes back when a device fails anew.
  - **“Restart”** is in the device's menu and in the notice. While the song is stopped, it says “Phaser starts again with the next Play.”
- **The window's title** is the song's name, and "dawai" while there's no song.
- **The window and dawai are different versions,** because dawai was updated while it ran: a message in the same place says to quit and open it again. It isn't red, since nothing has failed. There's no song to show, so the rest is blank. It says nothing about whether the song is saved, and "Not saved" isn't there, since that dawai hasn't told it.
- **A song is opening:** its name. Its samples load after it, and so may those an agent adds later: from half a second on, a notice says "Loading samples: 12 of 40" with a bar. A missing one counts as done. It goes by itself, nothing is dimmed, and it's read aloud once, when it comes.
- **A song can't be opened:** why, that it hasn't been changed, and a way to another song.

**When the Mac is nearly full:**

- **It can hardly keep up:** before the sound breaks up, a notice says so: “Your Mac can hardly keep up. “Pads”, “Bass” and “Drums” use the most. It helps to switch off an effect, or to close other apps.” It names three tracks at most, the largest first. “Show Pads” chooses the first and opens its Sound tab, in the view that's there. It isn't red. It goes by itself once it's over. Closed, it only comes back if it gets worse or happens again.
- **The sound breaks up:** the same notice, read aloud at once: “The sound is breaking up, because your Mac can't keep up.” These words stay until it's over, or until the sound hasn't broken up for 20 seconds: if the Mac can still hardly keep up, the notice then says that instead. A closed one doesn't come back for that. If the song hardly uses the Mac, no track is named and there's no button: “The sound is breaking up, but this song isn't too much for your Mac. It can help to close other apps, or to try other headphones or speakers.”
- **No room in memory:** a file that doesn't fit doesn't come in. Its row in the browser says what it needs, how much room there is and to use a shorter file, until it's closed. An agent is told in its reply, and the person isn't bothered. In a song that's opened where not everything fits, the clips say “Not enough memory”.
- **Otherwise nothing shows how much is used.** Most songs never get near it.

![Song](design/song.png)
![Song with a track open below](design/song-open.png)
![Song with the mixer](design/song-mixer.png)
![Clips, played live](design/clips.png)
![Sound](design/sound.png)

## Words

**The rule:** a name is a plain term that says what the thing is, the one musicians know from other music programs where there is one. A label is one to three words. An explanation goes in the hint on pointing, in one short sentence. Nothing that isn't needed is said. Warnings about loudness, lost work and what gets replaced stay whole. A thing has one name everywhere: button, notice, hint, menu, the page with the keys, what a screen reader reads, and what agents are told a person sees. Names in song files and in the agents' tools don't change.

The names, where they differ from what the app said before this design, or are new with it. `{…}` is filled in by dawai. † marks a name that dawai itself says, not only the window: a title in History, a refusal, or a device's or knob's name.

| Today | New |
|---|---|
| Keep what I’m hearing, Keep | **Capture** |
| Record moves | **Record automation** (while on: **Recording**) |
| Turn automation back on † | **Re-enable automation** |
| Back to the song † | **Back to Song** |
| Hear it (the Play button while an agent plays with the sound off) | **Unmute** |
| Only {tracks} are heard | **Solo: {tracks}** |
| Not heard yet | **Restart to hear** |
| the big knobs at the left | **Pinned** (the macros, and rack knobs pinned there) |
| + Macro | **+ Macro** (read as “Add a macro”) |
| Moves {n} things, Moves nothing yet | **{n} mappings**, **Not mapped** |
| moved by {macro} | **Mapped: {macro}** |
| What it moves, What moves this | **Mappings** |
| Move this with… | **Map to…** |
| Ramp, Ramp… † | **Fade**, **Fade to…** |
| Show its automation | **Automation…** |
| Held (a hand or a ramp has a setting) | **Overridden** |
| the Sounds tab | **Browser** |
| Find a sound | **Search sounds** |
| Recordings † | **Samples** |
| In this song | **This song** |
| the Master tab | **Loudness** (the button with the LUFS) |
| Aim for | **Target** |
| Set Push to reach {n} | **Match {n} LUFS** |
| the About tab | **About this song…** (in the song’s menu) |
| About to land | **Upcoming changes** |
| What’s happened | **History** |
| Keep as notes † | **Convert to notes** |
| Start again, Start it again | **Restart** |
| Add a row, Row {n}, Launch row {n} † | **+ Scene**, **Scene {n}**, **Launch scene {n}** |
| Put in the song | **Add to Song** |
| Add a track after | **Add track below** |
| Fills | **Stutter** |
| Snap to grid † | **Quantize** |
| Turn into a sample | **Bounce to sample** |
| box, node, module † | **device** |
| Find a box, Change to… | **Find a device**, **Replace…** |
| (new) a group of devices with its own knobs | **Rack**: **Group into rack**, **Ungroup**, **+ Knob**, **Fold**, **Open**, **Save to browser** |
| (new) keeping a rack’s knob in Pinned | **Pin**, **Unpin** |
| Listens to {track} | **Sidechain: {track}** |
| To {track}, Where a track goes, Send it to… | **Output**, **Add send…** |
| After its level, Before its level, Even when muted † | **Post-fader**, **Pre-fader**, **Ignore mute** |
| Back from | **Return from** |
| Connect to… | **Connect…** |
| (new) the panel under the view | the chosen track’s name, and **Mixer** |
| (new) the two graphs in Sound | **Track**, **Whole song** |
| Your songs | **Songs** |
| Whole song, Whole clip (the button that zooms out) | **Show all** |
| Close (the panel below) | **Hide** |

Knobs a musician would look for under another name, all † :

| Device | Today | New |
|---|---|---|
| Filter | Reso | Resonance |
| Room | Wait | Pre-delay |
| Saw | Copies, Spread | Voices, Detune spread |
| LFO, Free LFO | Cycle, Speed | Rate |
| Random | Every, Pace | Sync, Rate |
| Grains | Place, Scatter | Position, Spray |
| Phaser | Dips | Stages |
| FM pair | Bite, Bite decay | FM amount, FM decay |
| Echo | Sides, Motion | Ping-pong, Time change |
| Drums | Group, Cuts off | Choke group, Chokes |

## The controls

![Colour, lettering, buttons and fields](look/colour-and-buttons.png)
![Knobs, levels, amounts and readings](look/knobs-and-levels.png)
![Clips, nodes, cables and samples](look/clips-and-nodes.png)
![Shapes, slices, and lines with controls](look/shapes-and-lines.png)
![Who, lists, messages, empty and failed](look/lists-and-messages.png)

## What else was tried

Two other looks were drawn on the same three screens. A neutral mid grey was clear, but looked like every other music app. A plum one with outlined clips was lively, but the outlines competed with the notes. The clickable design's amber was both "selected" and an agent, and close to a track.
