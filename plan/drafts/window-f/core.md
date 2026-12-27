# Design F: the core's tickets

**DRAFT,** 27 December 2026, by the chief architect. From reading main at 13c488c1 and `design-f.html` at 5a4f7e7a. Nothing was run. The plan files win where this differs, and a ticket goes away with its last line here once it's on GitHub.

Names here start with "C-"; those without it are the window's, in window.md.

**Now:** C-M1 and C-M2, beside the frame. **Racks (C-R1 to C-R6)** wait for the owner's word on the lines in plan/product.md. **The rest** starts with its part of the window.

## What's decided

- **A person or an agent makes a macro in the song or in a rack,** nowhere else. The song's macros stay as they are, and can move anything. A rack's macros move only what's in that rack. Only the song's can move the tempo.
- **A rack is for looking and handling.** Its devices stay on their track with their own cables and names. The engine never hears of racks. So grouping changes nothing that's heard.
- **A rack holds devices that are next to each other on one track,** a Notes box only as a whole, and no other rack. On Master it holds effects and macros.
- **Agents' words stay:** node, `connect`, `swap`. Only what a person reads is new.

## What changes in a saved song

Only racks do. All of it is an addition: a song without a rack is saved as today, and an older copy opens it. No old song is changed when it's opened.

| Step | What's new in the file | What the 21st copy does with a song that has it |
|---|---|---|
| **1. C-R1** | A kind `rack` with `in` (a track) and `name`. A field `rack` on a node. A field `pinned` on a macro that's in a rack | Doesn't open it, says it's from a newer dawai, and changes nothing in it |
| **2. C-R5** | A field `on` on a rack, there only while it's off | The same. So does a copy between the two steps, but only while a rack is off |

- **Going back:** once every rack is ungrouped and the song is saved, the 21st copy opens it again, but it can't undo what was done before that. The same as for the text about the song.
- **A rack saved in the browser is a file of its own,** and no song names it. Its form is fixed from the first one the owner saves (C-R6).
- **Each step wants** `checks/deep/song-saving` with four parts and the 19 quick songs before the next owner's copy.
- Best is that the owner's first copy with racks has both steps. If C-R5 takes longer, it doesn't hold up the rest.

## Now, beside the frame

### C-M1. Master in the core: no instruments, and a limiter goes last
On GitHub: #1733. From #1436, #1707 and #1546. **Opus. Yes: chief architect.** Small: it's written, on `aaw/builder-280-3234` (6240062c), and joins cleanly with main.

**Take from that branch** only `crates/`, plan/tools.md and the tests. Leave out everything in `app/` and the line in plan/core.md on "Match −9 LUFS": those belong to the window's part 2.

**Done when**
- A source or a Notes box can't be put on Master by any edit, from the window or an agent, in one place (`takes_sources`) and in the same words. A song that has one already opens, and it can be turned and taken out.
- A limiter added to Master with no place given goes after all that reaches Master's `out`. A new song, less its limiter and with one added again, has the same order as before, and "Set Push" finds it.

**Try it:** `edit` with `{"add": "node", "is": "saw", "to": "main"}` is refused. Remove Master's limiter and `{"add": "node", "is": "limiter", "to": "main"}`: the reply gives it last.
**Tools' words:** the branch has made the room already. Count them again after joining with main.
**Saved songs:** nothing changes.
**#1546** needs nothing here: the window offers no cut on the last way into Master's end. An agent still can, and Undo brings it back.

### C-M2. How loud the mix is right now (#1385, its first pull request)
On GitHub: #1385, my comment of 27 December. **Opus. Yes: chief architect,** and the Tester measures it once on the Mac. Medium. As the ticket has it, and:
- **Taken** from the mix after everything on Master and before Volume and the slow rise on a new device. So it's the song's own number, also with the sound off.
- **On the sound's own thread** only a copy into a queue of fixed size: no lock, no memory asked for, no waiting. If there's no room the piece is dropped, and there's no number until 3 whole seconds have come again.
- **In `place`,** beside `levels`: `"loud": -9.4`, a few times a second. Without 3 whole seconds of playing it isn't there. An empty bar gives none, not a very low one.
- **Agents don't get it:** they have `hear`.

**Done when** a steady tone gives what `measure` gives, within 0.1, and a full queue gives nothing. `stays_fast` keeps its number. The Tester sees no more than 2 % added to a playing song's processor time.
**Files:** a new file in crates/mac and one in crates/measure, crates/dawai/src/open_song.rs, `place_now` in crates/link/src/messages.rs, `PlaceNow` in app/link/messages.ts, plan/core.md.
**Saved songs:** nothing changes. **Tools:** nothing.

**C-M1 and C-M2 share no file.** Either may go first.

## With part 2, the mixer

Nothing more. "A send appears at its first touch" is the window's: `send` at −60 dB and the turn, in one group, so one undo. Test that the first touch is never louder than the hand asks for.

## With part 3, the graph

### C-G1. A device goes to another track
On GitHub: #1742. **Opus. Yes: chief architect.** Medium. Today `move_node` refuses that: "a node stays on its track".
**Done when** an effect, or a Notes box with all that's in it, can be put on another track at a place, as one edit and one undo, by `move_node` and an agent's `move`. It keeps its id, settings, lists and automation in the arrangement. What can't come is told as `cleared`: cables from controls and triggers that stay behind, and curves in clips of the old track. On Master C-M1's rule counts.
**Must stay true:** nothing gets louder where it was or where it goes than the devices there make it. A source comes in at the level that `add_node` would give it.
**Files:** crates/song/src/actions/joining.rs, crates/tools/src/edit/node.rs, crates/link/src/actions.rs.

### C-G2. Pick what a trigger listens to, and hear it at once (#1711)
**Opus for crates/stage and sonnet for the rest, in one pull request. Yes: chief architect.** Small. As on the ticket: `from` is set on the cable that's there, by the window and by an agent's edit that takes one off and puts one on. It counts as a value only for a trigger. The graph's sidechain cable then uses it.

Dragging a device along its track, a cable onto a knob, disconnecting, zoom and "Whole song" need nothing in the core: `move_node`, `connect`'s steps and `x` and `y` are there. Dragging several at once is one edit with several steps.

A box's Off, and where a send is taken, are told in `waits` already (#1717). Showing them is only the window's.

## With part 4, racks

One after the other. C-R3 and C-R4 can go side by side.

### C-R1. The rack itself
**Opus. Yes: chief architect.** Medium. **The only ticket that brings step 1 into the file.**
**Done when**
- The kind and the two fields are there as in the table. A node's `rack` is one on the node's own track. It's never on a track's own nodes, a `feed`, or anything in a Notes box. `pinned` is only on a macro in a rack.
- Actions: `group` (these nodes, a name) and `ungroup`. `group` takes only neighbours: no sound goes out of the rack and back in through a device that isn't in it. Otherwise it's refused, and says which one is between. Controls that move only what's in there come along.
- `ungroup` leaves the devices, their cables and what's heard as they were. A macro that moves something stays on the track as a device of its own, one for each. One that moves nothing goes. Undo brings the rack back whole.
- A macro in a rack can be added, and connected only to what's in there. That's a rule for edits, not for the file.
- Removing a rack takes its devices out as `take_out` does: the sound is joined up.
- What's in History: "grouped 3 devices into Growl", "ungrouped Growl".

**Must stay true:** rendered before and after `group` and `ungroup`, the sound is the same, sample by sample. An older song opens and is saved as before.
**Files:** crates/song/src/kinds.rs, rules, a new actions/racks.rs, sentence, random; plan/song-format.md and core.md.

### C-R2. Everything there is works with a rack
**Opus. Yes: chief architect.** Medium.
**Done when** copying or moving a rack takes all of it, also to another track (after C-G1), and copying a track copies its racks. A device put between two of a rack's own joins it, and one can be put `in` a rack, also an empty one, whose first device goes last on the track. One that's moved out loses the rack's macros' cables, and that's told. `swap` keeps the place. `swap_instrument` leaves no rack that was emptied by it.
**Files:** crates/song/src/actions (joining, copy, swap).

### C-R3. Agents and racks
**Sonnet. Yes: chief architect** on the words. Small to medium. **After C-R2.**
**Done when** an agent can group, ungroup, copy, move and remove a rack, add a macro to it, and see it in `look`. Names: `bass/Growl` is the rack and `bass/Dirt` its knob. `bass/filter` stays that, in a rack or not.
**Tools' words:** they stand at about 13,998 of 14,000. So `edit` gets one line, `{"group": ["bass/filter", "bass/drive"], "name": "Growl"}`, of 90 characters at most, and the rest is a page in `find`. That line's room comes from shortening others, and architect-5 looks at that. The limit stays.
**Try it:** a fresh agent, told only "put the filter and the drive in one rack with a knob for both", does it without help.
**Files:** crates/tools.

### C-R4. The window's actions for racks
**Sonnet. Yes: chief architect** on the messages. Small. **After C-R2.** `group`, `ungroup`, `add_macro` to a rack and `rack` as a place in `add_node`, `move_node` and `copy_node`.
**Files:** crates/link/src/actions.rs, app/link/messages.ts.

### C-R5. A whole rack off
**Opus. Yes: chief architect.** Medium. Step 2 in the file.
**Done when** a rack that's off lets the sound through as if each of its devices were off, and each one's own switch is as it was once it's on again. It goes over without a click. **If the sound splits in a rack and comes together again, or a way goes round it, switching it off is refused,** because it would come through twice, so louder. A cable that would make such a split is refused while the rack is off.
**Files:** crates/song/src/kinds.rs and rules, crates/translator, crates/stage/src/landing.rs (`on` counts as a value, as a node's).

### C-R6. Saving a rack to use anywhere
**Opus. Yes: chief architect.** Medium to large. It's the browser's last step.
**Done when** a rack is saved as a file with dawai's own files, and put on any track as a copy, with its macros, settings, lists and recordings. What its macros or triggers had outside is left out, and told. One that a newer dawai saved is refused, and says so. It comes in no louder than the rule for a new sound allows. An agent finds and adds it through `find` and `add`.
**Way first:** its form is fixed with the first one the owner saves, so the way comes to me before it's built.

## With part 5, the browser (#1508)

**Step 1, what dawai has now, needs nothing.** `find`, `add_sound`, `add_node` and `try_sound` are there. An effect can't be previewed.

### C-B1. Folders of your own
**Opus. Yes: chief architect, and the Tester on the Mac's questions.** Medium. The way comes to me first.
**Done when** a person picks a folder in the Mac's own dialog, and the window gets names and lengths from it, with a number for each and never a path. It's read on a thread of its own, only names at first. It never writes there, never makes iCloud fetch a file, and a disk that hangs holds up nothing. The list is with dawai's own files, and no song names a folder.
**What the owner will see:** the Mac may ask once before a program reads Documents, Downloads or iCloud. coordinator-1 tells them first.

### C-B2. Hearing a file before it's used
**Opus. Yes: chief architect, and the Tester.** Medium. After C-B1.
**Done when** a file is heard after its first piece is read, by a small player of its own, added after the song and before Volume. It isn't in the song's loudness, nor does it count as the song clipping. It's never above full scale. Pause and the next press stop it. Agents can't start it.

### C-B3. Using a file from a folder
**Sonnet for link, opus for the rest. Yes: chief architect.** Small. After C-B1. By its number, through the same `bring_in` as a dropped file, then one ordinary edit.
