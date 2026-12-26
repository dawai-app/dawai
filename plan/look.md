# How dawai looks

The code is in [app/look](../app/look/index.ts). To see every control and view moving, run `npm run gallery` in `app/`. To change anything here, ask the chief designer.

## Four rules

They hold on every screen, so a person learns them once.

| | Says | So |
|---|---|---|
| **Colour** | which track | Nothing else has one: not buttons, macros, agents or the playhead |
| **Brightness** | it's sounding | A playing clip is filled with its track's full colour. At rest it's deep and dim. The rest of the app stays quiet. Paused, nothing is lit |
| **Shape** | who | You are a circle. Each agent gets the next shape: triangle, square, diamond. The name is always beside it |
| **Dashes** | it hasn't happened yet | Waiting changes, queued clips, the rest of a ramp, a cable being drawn |

**What will go** and is still heard stays in its place, filled, with a dashed edge and "Goes at bar 20". For now that's a track, in all three views, a clip, in Song and in the grid, and a box, in the Sound tab and in Sound. Stop, Solo, Clear solo and "Back to the song" work as ever, its level and pan turn where they show (not one that automation or a ramp had), and "Cancel, so it stays" keeps it. Nothing else changes it. A clip has its words in it or, where they don’t fit, on pointing. In the grid it’s “Goes at 80”. Its menu has only "Cancel, so it stays". A box keeps its place, without its knobs, with its cables as they were, and goes for good only when its bar comes. It can only be cancelled, and no cable can be drawn to it. It isn’t shown where something else has taken its place, such as cables someone has rewired since. A window opened meanwhile doesn't have it.

One colour stands outside them: **red**, for recording, clipping and failure. A word always says which, or "!" where there's no room for it.

## Everything else

- **Who just changed a track:** their shape shows right after its name in Song, Clips and Sound, once the change is heard, and goes when 4 bars have been played since. Paused, it stays. It's filled, in the plain text colour, or dark on a playing track in Sound. It never moves the name, and a long name gives way to it. The latest change shows, never your own, and an undone one goes at once. Pointed at, it says what was done: "Moss: made the filter darker, bar 21". Read aloud, the name is "Bass, just changed by Moss".
- **Ground:** dark bottle green, with clips like printed labels: flat, square, no shine or shadow. Only things that float have a shadow.
- **Tracks** get 12 colours. A new track or a copy takes the first colour no other track has, and when all are used they repeat in turn. The first eight are the easiest to tell apart.
- **Lettering:** Archivo, which comes with the app. 13 for most things, 12 for values and notes, 14 and wide for track names, 22 for the song's position. Nothing is smaller than 12.
- **One bright button** in each area. Selected is only a little lighter than the rest.
- **Off, stopped, undone, missing and failed are said in words.** Never by colour or striking through alone.
- **Undo** is only on edits to the song. What someone performed is one dim line.
- **Selected things that are drawn** have a solid pale edge. The keyboard's place is four corners.
- **Text in a panel that's only there to be read** has no frame when the keyboard comes to it, or it would look like a field.
- **Cables** in Sound go round things, never behind them, so each can be followed from end to end. A sound's cable is thick, in its track's colour, and dim when silent. Controls are thin and pale. A trigger is thin, in the colour of the track it listens to, and dims with it.
- **Filled or hollow shape:** in the top bar, filled is working now, and hollow is here: heard from in the last ten minutes, or with something waiting or running. With neither, it's hollow and says "quiet", and an hour after its last call an agent's name leaves the bar. Its lines stay. A call shows for at least a second, because most take a few milliseconds. A "look" that waits isn't work. It never says that an agent is connected or gone, because dawai can't know. In lists they're all filled.
- **The top bar never runs over.** Names give way first. Then, a step at a time and each only if there's still no room: the signature and key, the loop's bars, an agent's name beside a solo and some of the song's name; things move closer, the views lose their numbers and the song's name goes while there's a loop or a solo; "Keep"; "Clear". A window of 1320 px or less always has the first step, and of 1200 px or less the second too.
- **The song's name** is a quiet button between the position and the tempo, at most 160 px wide, and 110 when there's no room. It opens “Your songs”: the open one first, then the rest by name, and “New song”. Cmd O opens that too, also from a field. With less room still, the name isn't there while there's a loop or a solo, but Cmd O still works. When another song can't be opened, the one that's open stays, and the panel says why where it was pressed.
- **Tempo, signature and key** are one button in the top bar. When there's no room it shows only the tempo, and its panel still has all three.
- **A number you drag:** up or down anywhere on the tempo, signature and key button moves the tempo that's heard, never the song's: 1 bpm, with Shift 0.1. A press that hardly moves is a click and opens the panel, where "Now" is what's heard (↑ and ↓ move it) and "In the song" is what the song has. While it's moved, the button says what's heard, with the shape of whoever moved it (none for yourself, the wave for a macro), ", to 96" while it ramps, and beside it "Back to 126", or "Song’s tempo" in a song with tempo changes. The number and that button never give way.
- **"Not saved"** stands after tempo, signature and key, in bright letters, for as long as dawai can't save. Its panel says what that means. It never gives way. When saving fails it's red, because something is wrong, and the panel gives the reason and what to do. While saving works there's nothing. With it, a moved tempo and a loop or a solo, "Keep what I’m hearing" says "Keep" if the bar would run over, then "Clear solo" says "Clear"; a screen reader and pointing at them still give the full words.
- **"Hear it"** is what the Play button says while an agent plays with the sound off. It's as bright, and the button keeps its width with all three words. Pressing it, or the space bar, turns the sound on from where the song is. Until then the position and the playhead are dim, no clip or note lights up, and the levels show nothing, because bright means heard. A notice says it once each time it starts: "Moss pressed Play. You won't hear it until you press “Hear it”."
- **When an agent stops music you were hearing,** a notice says that an agent can start it again and you'll hear it, with "Stay quiet". It stays until the music plays or you've answered it.
- **Something that rings on after a pause** gets a notice if it's still loud after 2 seconds: "Chords is still ringing.", with "Silence it". Shift Space does the same at any time, and pauses first if the song plays.
- **"Not heard yet"** stands before the names when something was changed while the song played and the player couldn't take it, so it's only heard after the next Play. That should hardly ever happen: every other change is heard at once. The first such change after each Play also gets a notice, which says whose it is when it's an agent's.
- **What's off** is a plain dim word with no outline, and keeps its place and size. An outline made people take it for a button that works. So a word that can be pressed is bright, or has a ground behind it, and a dim word on its own can't be pressed. A row of choices has a ground, so its words may be dim.
- **A key for something dawai can't do yet** says so in a notice, by its name. For Cmd . it's "dawai can't stop agents yet.", and while the song is heard also "To stop the sound, press Pause."
- **What dawai can't do yet** is off, and stays as it is when pointed at. Pointing at it says "dawai can't do this yet.", and VoiceOver reads that out when the keyboard reaches it. The Ramp box and "Record moves" aren't shown at all until they work, since most of the box would look alive. With no macros in the song, the left column says "No macros yet." A clip in Clips isn't off, since pressing it opens it, but pointing at it says "dawai can't launch clips yet. This opens it below."
- **Names in the top bar** open a panel about that person. You're first, and the others stay in the order they came, whoever works. With more than four, someone who works takes the place of someone who doesn't. When there's little room they give way before any button does, into "2 more".
- **Notices** are at the bottom, in the middle, and say what happened with one or two buttons. A new one takes the place of the old. They go after ten seconds, but not while pointed at or reached by keyboard, and never take the keyboard's place. Pressing one that goes by itself, or Escape when nothing else uses it, takes it away at once, so it's never in the way for long. When something failed, the notice stays until it's closed, and the next one goes under it.
- **Another song was opened:** the window begins afresh in Song, paused, and a notice says who opened it and that the song before it, by name, is saved: “You opened “Rain 2”. “First song” is saved.” If somebody else opened it, it has a button that opens the one before again. What was wrong with the opened song comes right after its name in the same notice, before the other one, and the notice then stays until it's closed. It isn't red. When dawai starts with such a song, it says “Rain 2” is open, and what was wrong. Notices about the song before go.
- **A refusal** is said where the person did it, and stays until it's closed. What they did shows at once, and goes back without a flash. For something turned, dragged or drawn it's a notice: first what didn't happen, then why. A refused name stays in its field, with the reason under it. With several causes it shows three, each with "Show it", then "and 3 more". Something that had started and broke says so first, in red: “Export failed.”
- **Lists that change by themselves** hold still while they're used. A row that's gone stays, dim, and says "No longer waiting". New ones wait behind "3 new" in the heading. Leaving the list, or ten seconds without a move, lets them in.
- **What's happened** goes back to before dawai was started. A quiet heading says the day where it isn't today.
- **Automation off:** once a hand, a ramp or a player has moved a setting, its written automation stays off until someone asks for it back. A knob with room says "Automation off", with "Turn back on" under it; while a ramp or a player still runs, it says how far or who. A setting without automation says "Held", with "Back to 35 %". The menu has the same, as "Turn automation back on". In a strip in Clips the button is "Held, go back". It isn't red or dashed: nothing has failed or is waiting.
- **The "A"** stands for "Automation off" where there's no room for words: 16 px, bright, in a thin dim outline. At the top right of a small knob, beside the quiet end of a level lying down and of a pan, which get 20 px shorter, and at the foot of Master's upright level. Pointing at it says it in full: "1.6 kHz, automation off since Moss's ramp". On the level or pan it comes when the hand lets go or the ramp ends. A send and Mute get no "A".
- **"Turn automation back on"** also stands under the big knobs in all three views, only while something is off. Only the knobs above it scroll. When it ended somebody's ramp or stopped a player, a notice says so. What's happened has a line for it, whoever did it, that names each of them: “Moss turned automation back on. Your ramp on Energy ended.” It can't be undone.
- **A setting that isn't a number,** such as which recording plays, is no knob: its name and what's in it stand there as dim words, or "Nothing". Until a recording can be chosen there, that's all.
- **Menus** open with a right-click or Cmd Enter. While the thing has the keyboard, the keys its menu shows work without opening it.
- **Shapes,** such as an envelope, a filter or an EQ: bright is what's heard now, and a faint line is where you left it. There's a point for each thing to move, and what it says is under it. The points are the sound's own, so none can be added. Every setting is also a knob below, so nothing depends on dragging. Automation is drawn the same way, and there points can be added (#167).
- **Cuts in a sample** are quiet lines, and the one in use is bright. However close together they are, the nearest to the pointer is taken. Only a handle's name lies over them.
- **The editor's top edge** can be dragged, or moved by keyboard. The view above it always keeps some room. Double-click puts it back.
- **A box in the Sound view** can be opened, renamed, switched off, duplicated and removed there. Connecting and moving it are for the patch, where there's room to see it.
- **Lines with controls,** such as a drum's rows, have each control at the same place on every line, with its name once at the top.
- **What can't be chosen in a menu** says why: "Chords (would make a loop)".
- **Sizes:** at least 24 px to press, except notes, points and cuts in a drawing. There the nearest to the pointer is taken, and the keyboard reaches them too.
- **Between controls:** 4, 8, 12, 16 or 24 px.

A check fails when text is hard to read or under 12 px, when something is too small to press, when the keyboard can't reach it, or when focus doesn't show. It runs on all three views when they're ordinary, launched from Clips, very full, empty, with things missing, loading or failed, and with the sound stopped.

## The three views

Made with those controls in [app/views](../app/views/window.tsx), with made-up songs until the core is there. What's where is [the owner's design](design/index.html).

- **Song:** a clip launched from Clips covers its track's lane with a label saying so, and the song's own clips fade until "Back to the song".
- **Bars that go round** have a band over their numbers above the song: a little lighter, with thick ends and a bright line at its foot. Off, it's dim and thin. Waiting to start, it's dashed, beside the one that still goes round. Nothing outside it is dimmed, because dim means silent.
- **The loop's button** in the top bar is there for as long as there's a band, and says "Looping 17–20" or "Loop 17–20". With little room it's only the first word, and the tempo gives way before it does.
- **The next 8 bars** are shown as they'll be heard. Where the song goes back, it says "Back to 17", and the line is dashed while that's still waiting to happen. Where a waiting loop takes it forward it says "On to 33".
- **The selected track** has a pale bar beside it, as in Sound.
- **Something wrong on a track's lane,** such as a missing sample, is dark words on red, never faded. Where the words don't fit, "!" on red stands for them, and in a very narrow clip plain red. Pointing at the clip, or hearing it read, gives the words.
- **A track's editors in Song** open in the same panel at the bottom as below Clips and Sound. It's closed until a track's name is pressed or a clip is opened, and "Close" or Escape closes it. The timeline above gets lower, but doesn't zoom or jump. Notes shows the clip that was last selected on that track, or else the one that's heard, or else the one nearest the playhead. Automation and Fills keep to the bars of the timeline above, and line up with it.
- **Notes** are named by the song's key everywhere in the window, with ♭ and ♯: the G♯ above C1 is A♭1 in F minor. With no key, or one with neither, they're sharps. Agents and files keep b and #.
- **The note editor** has its keys or drum names left of the first beat, so they never cover a note. What's outside the clip is dimmed, and a line shows where it repeats. Under Song, so is what of its loop a shorter clip never plays. It can still be edited, and pointing at it says “Not played: the clip is shorter than its loop.” A note is cut where its loop ends, in the lanes too, as it's heard. Long drum names take two lines. Up to nine drums show whole in the panel, and with more, half a row shows there's more.
- **The note editor zooms** as Song does, only sideways. Each clip opens whole and keeps its own zoom and place, also when it gets longer or shorter. Its bar numbers are always there above the notes, small and dim, and can't be pressed. "Whole clip" shows only while there's more to see. It doesn't follow the playhead until `F` is pressed, because a short loop would turn the page all the time. `F` again stops it. When what's playing changes in Sound, the new clip waits for the end of a drag or a pinch.
- **Song is zoomed and scrolled** under its names and ruler, which stay put. The Grid is beside the ruler and never moves, and "Whole song" shows after it while there's more to see. While the playhead is out of view, "‹ Bar 17" or "Bar 17 ›" at the ruler's edge leads back to it. There are always 8 empty bars after the end, and the playhead turns the page. A clip that runs past the edge has no corners there, and a small mark at its foot is where it repeats. One that's waiting to land has a dashed edge.
- **Clips:** names stay at the top, rows at the left, and stops and levels at the bottom, however far it scrolls.
- **Sound:** cables from the selected track's macros are bright, the others faint. Pointing at a macro, or reaching it by keyboard, brings out everything it moves, also through other macros, and fades the rest. Selected is a pale bar beside the track. A track with one Notes box shows it and what's inside it in one row. With several, Sound shows each once, by its name, and the tab shows what's inside each. A plain send has no box in its track's row, as "To …" has it, unless it's switched off, has failed or a macro moves it. The Sound tab still draws it. No cable is drawn where no sound goes from one box to the next, so boxes that play side by side have a gap between them. A Notes box there shows only the knobs that something moves, and the rest in its panel. A box that isn't joined up isn't in Sound's row, which shows only what's heard. In the tab it says "Not connected" and comes last: after the mixer, with a gap and no cable, or inside a Notes box after what's joined up there. When no sound gets to a track's level, no thick cable goes there from its name. Every track's level is equally wide and never shrinks. When a track's boxes don't fit, the gaps give way first, then the longest names, then the last boxes, into "3 more", which says in red if something in it isn't working. No row scrolls sideways, and a cable to a box in "3 more" ends there.
- **A sound that goes back** through a Delay is a cable above the boxes, with "Back from Filter" and "Remove" on it, where it goes into the Delay. It's dim, in the track's colour, while that Delay is off. Nothing warns about it, because it may howl on purpose.
- **Bars can differ in length.** The lines, numbers and position follow the song's own bars. Every fourth bar since the last change of signature has the strongest line. The next 8 bars are drawn equally wide, whatever their length.
- **The next 8 bars say what they're for** until something has waited there since the window opened: "What's about to change shows up here, in the bar where it lands." It's dim and stands still, and the bars move on behind it.
- **A ramp in the next 8 bars** is as long as it takes. When it goes on past them, its end is open.
- **A waiting change in a track's lane** is a dashed line with who asked for it, or how many when several land together.
- **A waiting change that's undone** stays in About to land until its moment, dim, with "undone by Moss" in place of the bar and without Cancel. Neither it nor its undo has a mark in a lane or in the next 8 bars while both wait.
- **Stop** under a track says "Stops next bar" with a dashed edge until it does, then "Stopped".
- **Opening a clip without launching it:** Option-click, Option Enter, or its menu.
- **"Keep what I'm hearing"** is one press. The notice says which bars, with Undo and Change.
- **A patch** runs left to right, with what controls a box under it. A box nobody has placed is laid out by itself.
  - **A frame** holds the boxes that run once for each note. It's just big enough for them, and doesn't fold. While a box is dragged over it, its edge is dashed. A box that can't go in goes back, and says why beside it.
  - **Sound keeps to its own line** until just before the box it goes to. Pressing a cable anywhere selects it.
  - **Connecting by mouse:** a small ring shows where a box's cable leaves it, at the right for sound and on top for a control. Drag it to a knob or a box. What it can go to is outlined, and the rest fades. Where it can't go, it's red and says why. A control let go on a box asks which setting. By keyboard it's "Connect to…" in the box's menu.
  - **Under 100 %** boxes come closer and are only names, but letters never shrink. A failed one still says so.
  - **A box an agent will add** is all dashed. One that will go keeps its fill, with a dashed edge and "Goes at bar 25".
  - **It opens at the selected box,** not shrunk to fit. An agent's change never moves your zoom, scroll, selection or boxes.
- **Drums** are edited as steps, everything else as notes.
- **Soloing** makes the other tracks look silent, their levels as when muted. The top bar says "Only Kick is heard", with "Clear solo", which clears everyone's and can be pressed by anyone, like S.
  - **An agent soloed:** then its shape and name. **You soloed:** no shape and no name. **Two of them soloed different tracks:** only their shapes, and pointing at them says who did what.
  - **With no room for the sentence** it says "Only Kick", or "Only 2 tracks", and only a track's own long name ends in "…". With no room an agent is only its shape. "Clear solo" never gives way. It's announced once, when it appears, with who did it.
  - **Someone else removes a soloed track:** the notice at the bottom says so, "Moss removed “Bass”. It was soloed, so the other tracks are heard again." or "… Kick is still soloed.", with "Undo theirs".
- **A launched clip that can't be heard** isn't lit. Its line still moves, and it says "Muted" or "Not soloed".
- **When it's very full:** long names end in "…", waiting changes that don't fit are counted, such as "5 more", and lists scroll.

**When something's wrong with the whole window:**

- **The sound has stopped:** a message takes the place of the next 8 bars, so nothing moves. It says the song is saved, with one bright button, "Start it again". When dawai said itself that it was stopping, nothing went wrong, so it says "dawai has stopped" and isn't in the failed look. After 10 seconds without a connection the window can't tell, and says "Can't reach dawai", that it keeps trying, and to leave dawai open if there's still music. Each of these messages is read aloud when it appears. When dawai went without saying how saving ended, after a fault or with the connection, it says "Your song is saved, except perhaps your last changes." If saving had failed it says that the last changes are gone, and if this dawai can't save, that everything is. Until the window can start dawai it says "Open dawai again to start it." instead of the button. Everything looks at rest. Buttons become plain words, handles go grey, and the views and tabs still switch.
- **The window has lost touch with the sound:** the same, but it says the music may still be playing, and comes back by itself. It shows only after half a second.
- **The connection broke during a change:** if nobody can tell whether it was made, a notice says what to check. If it wasn't made, it says that. A change is never made later by itself.
- **dawai's song has stopped because of a fault in dawai:** a red message in the same place, with dawai's own words: what's wrong as its title, and what to do under it. This one and the next may grow taller, since there's nothing below them. Wherever a message says to quit dawai, and in the "Not saved" panel, it says how: closing the window doesn't. There's no song to show, so the rest is blank. While music may still go on, it has the button "Silence it", and Space does the same as Shift Space there. After that it says that it's quiet.
- **Before there's a song:** nothing for half a second, then "Opening your song…". After ten seconds, "dawai is taking longer than usual" if it answers, and otherwise "Can't reach dawai". All are read aloud. If dawai couldn't start, a red message says why and how to try again. If only the last song couldn't be opened, it has one bright button, "Open First song". Another song never opens without a word.
- **On a knob, level or pan that something else moves,** the bright mark is what's heard: a knob's hand, or a line on a level and a pan. Where you left it stays: the knob's solid arc, or a hollow handle. The number is what's heard too, bright, with a small wave at a knob's top right. Pointing at it says where it was left. It names what moves it only when dawai says so: a macro has a line for it (“Moss: to 2 kHz, 3 bars left”, “Automation”), a smaller knob says it on pointing, and a level or pan in its bubble. In "Where a track goes" the number beside a place is what's heard, and the line under the amount says where it was left. For an agent's ramp the agent's shape stands in place of the wave. A ramp that has ended says “Held”, or “Automation off” with the “A” when it has left automation off. A screen reader hears who and where to, but never the bars left, because they change.
- **A track's level** shows how loud it is, on the same scale as its handle: the louder of left and right, until the last of it has rung out. It goes up at once and falls slowly, so short hits don't flicker, and a muted track's is empty at once. A dark box means silent. It shows the song, so it also moves while dawai is muted on this Mac. While dawai can't say how loud a track is, it's a thin line with the handle on it.
- **Over 0 dB:** only Master is marked, with "Clipped" in red on its level until that's pressed. It never misses one: it comes back with the next clip, and a window that opens later shows it too. It goes with another song. So that it's seen in Song and Sound too, the panel's tab "Master" says "Master clipped" while Master is marked, the second word on red, as "Clipped" is. The tab never opens by itself. In it are what that means, what to do, and "Clear", which takes both marks away as pressing "Clipped" does. A track over 0 dB has no red: its level's words add "peaks at +2.1 dB", the highest since the song last started.
- **Cmd S:** dawai saves by itself, so there's no Save button. But people press the keys, so a notice says "Saved. dawai also saves by itself as you go.", only once everything asked for before it is really on the disk. If the disk is slow it says "Not saved yet." and why, in dawai's words, and that goes by itself: dawai still tries. If that fails, the "Not saved" panel opens. If the connection breaks first, the notice says the window can't tell.
- **Saving starts to fail:** a notice that stays says that the last changes couldn't be saved, and why. It's read aloud, and goes when the "Not saved" panel opens, which says the same, or when saving works again. It comes back only if saving fails anew.
- **The window's title** is the song's name, and "dawai" while there's no song.
- **The window and dawai are different versions,** because dawai was updated while it ran: a message in the same place says to quit and open it again. It isn't red, since nothing has failed. There's no song to show, so the rest is blank. It says nothing about whether the song is saved, and "Not saved" isn't there, since that dawai hasn't told it.
- **A song is opening:** its name, and how many samples are loaded. Most songs open too fast to see it.
- **A song can't be opened:** why, that it hasn't been changed, and a way to another song.

**When the Mac is nearly full:**

- **Busy:** before the sound breaks up, a notice at the bottom says so, names the tracks that take the most, and goes to one of them. It stays while it's busy. Closed, it only comes back if it happens again.
- **No room in memory:** what was refused, what it needs and what's left, where the person did it. It stays until it's closed. An agent is told in its reply, and the person isn't bothered.
- **Otherwise nothing shows how much is used.** Most songs never get near it.

![Song](look/song.png)
![Song with a track's editors open](look/track-open.png)
![Clips, played live](look/clips.png)
![Sound](look/sound.png)
![The sound has stopped](look/sound-stopped.png)
![A patch, with changes on their way and a box that failed](look/patch.png)
![Connecting an LFO to a knob](look/connecting.png)

## The controls

![Colour, lettering, buttons and fields](look/colour-and-buttons.png)
![Knobs, levels, amounts and readings](look/knobs-and-levels.png)
![Clips, nodes, cables and samples](look/clips-and-nodes.png)
![Shapes, slices, and lines with controls](look/shapes-and-lines.png)
![Who, lists, messages, empty and failed](look/lists-and-messages.png)

## What else was tried

Two other looks were drawn on the same three screens. A neutral mid grey was clear, but looked like every other music app. A plum one with outlined clips was lively, but the outlines competed with the notes. The clickable design's amber was both "selected" and an agent, and close to a track.
