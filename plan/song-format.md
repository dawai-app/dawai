# The song format

What a song is made of, how it changes, and how it's saved. The chief architect settled this on 22 December 2026. The parts of the core and how changes reach the sound are in [core.md](core.md).

## A song is a list of records

Each record is one thing, such as a track or a note. It has an id, a kind and some fields. That's all a song is, so undo, saving, copying and checking are each written once.

```
{"id":"t3","kind":"track","name":"Bass","colour":4,"order":3.0}
{"id":"n12","kind":"node","in":"t3","is":"filter","name":"Filter","on":true,"set":{"cutoff":800.0,"resonance":20.0}}
{"id":"w20","kind":"cable","from":"n40","to":"n12","into":"cutoff","amount":7.0}
{"id":"c31","kind":"clip","in":"t3","name":"Answer","loop":16,"from":0,"row":"r1"}
{"id":"x204","kind":"note","in":"c31","at":2.5,"pitch":44,"len":0.5,"vel":96}
```

**Each kind is described in one table in the code:** its fields, what each may hold, and whether it's needed. The checks, the random test edits and the window's types are all made from that table. A new kind or field is one new entry, plus any rule of its own.

**Ids** are a letter for the kind and a number. Numbers are never reused in a song, even after an undo, and a private try takes its numbers from the same count. A name can change and can repeat. An id can't.

## The kinds

"In" is what a record belongs to. **Removing something removes what's in it and what names it,** in one change that undo brings back whole. So a node takes its cables, curves and entries with it, a track takes everything of its own and other tracks' cables to it, and a row takes its clips. The one exception is a sample, which can't be removed while it's used.

**A send goes with where it went.** When a removal takes the last cable out of a node that only sends sound on, such as a `feed`, that node goes too, in the same change. This is looked at once, when the whole change is put together, so a send that's disconnected and connected again keeps its level and curves. A `feed` with no cable out is valid and silent: undo and landing never remove one by this rule. Removing a `feed` itself joins nothing up. The list of nodes `song` is handed says which those are. Whoever asked is told which tracks now go nowhere.

| Kind | Letter | Fields |
|---|---|---|
| **song** | `song` | name, key (a note and one of seven modes, such as "F minor" or "D dorian", or nothing), aim (loudness target, in LUFS), about (a [short text about the song](#the-text-about-the-song), or nothing), end ([where the song ends](#the-songs-end), or nothing) |
| **tempo** | b | at, bpm, then (`hold` or `line` to the next). A `line` is straight against beats, not time: halfway there in beats, the tempo is halfway too |
| **signature** | g | at, top, bottom. It always starts a new bar, so the bar before may be short |
| **section** | s | at, name. It lasts until the next |
| **track** | t | name, colour, order. The final mix is a track with the id `main` |
| **rack** | k | in (track, the final mix too), name, on (only there while the whole rack is off, and then it's `false`). A name round some of the track's nodes: [racks](#racks) |
| **row** | r | name, order. A row of the Clips grid |
| **clip** | c | in (track), name, loop (how long before it repeats), from (how far into the loop it starts), and one place: **row**, or **at** and **for** on the timeline. A grid clip can also have top and bottom, a signature for display only |
| **note** | x | in (clip), at, pitch (0–127), len, vel (1–127) |
| **node** | n | in (song, track or a Notes box), is (which node), own (only on a track's own four), name, on, x, y, tempo (only on a macro in the song itself: how many bpm it adds to the tempo when it's all the way up), rack (the one it's in), pinned (only on a macro in a rack, and only there while it's on), and its settings under `set` |
| **entry** | i | in (node or sample), list, order, and its values under `set`. One line of a setting that's a list, such as a drum row or a sampler's sample. A sample has one list, `slices`. A slice has no `order`: its `at` decides |
| **cable** | w | from (node or track), tap, to (node or track), into (an input or a setting), amount |
| **curve** | v | in (a clip, or nothing for the arrangement), node, setting |
| **point** | p | in (curve), at, value, then (`hold` or `line`) |
| **sample** | a | name, file, source, rate, frames, channels, root, beats, and loop points if it has them |
| **player** | y | name, on (the clip, node or song it plays), setting (needed with a node: the one it plays), code, seed, by |

### The text about the song

`about` says what the song itself can't show, such as what it's going for and what was tried and dropped. It's plain text on several lines, 2,000 characters at most, because every agent reads it.

- **It's one field, so a change replaces all of it.** Undo, the log, who changed it last, copies of the song and saving work as for any other field. A change to it is told without the old or the new text.
- **Empty means the field isn't there.** The tools and the window take it away when the text is empty or only spaces, and turn other line ends into `\n`.
- **An older copy of dawai refuses a song that has one,** with the message that it's from a newer dawai, and changes nothing in it. A song that never had one opens there as before. Once the text is taken away and `song.jsonl` is saved without it, the song opens there again, but that copy can't undo those changes or anything before them.
- **dawai never writes one by itself.** New songs and First song begin without one.

### The song's end

`end` is a place on the timeline that a person or an agent sets (#2074). Without one, the song ends where its last clip on the timeline does. Playing stops there, and a file of the whole song is exactly that long ([core.md](core.md#the-engine)).

- **Nothing on the timeline is played after it.** A clip that goes on past it is cut there, as if it ended there. [core.md](core.md#the-engine) has what that means for notes, automation, launched clips and players. The clips themselves aren't changed, so they're whole again once it's taken away.
- **It's after the start of the song,** by at least one tick. It can be before the last clip ends, exactly there or later. A later one makes the song longer, with silence. An end alone doesn't make a song: with nothing on the timeline there's still nothing to export.
- **It's one field, not there until somebody sets it,** and dawai never sets or moves it by itself. Undo, the log and saving work as for any other field. Its undo gives back what was heard, as for a tempo.
- **It moves along with bars that are put in or taken out,** as what's written there does. If its own bar is taken out it's at the join, and if that's the start of the song it's gone.
- **One function says where the song ends,** for exporting, measuring, `look` and whoever else asks: `Records::ends_at` in `song`. `Records::plays_at` says from where to where a clip is played. Where the last clip ends is a question of its own, `Records::last_clip_ends`.
- **An older copy of dawai refuses a song that has one,** as it does one with [a text about it](#the-text-about-the-song), and changes nothing in it. Once it's taken away and the song is saved, it opens there again, without the history from before that. A song without one is saved byte for byte as it was before there were any.

### Racks

A rack is a name round nodes that are next to each other on one track. It's only for looking and handling. Its nodes stay on the track, with their cables, names and ids, and the engine never hears of racks, so putting some in one or taking the rack away changes nothing that's heard. The window and people say "device" where this page says "node".

- **A node in a rack is directly on the rack's own track.** Never one of the track's own four, a `feed`, or something inside a Notes box: the whole box is in the rack. No rack is in a rack.
- **`pinned`** is only on a macro in a rack. Whether a rack is folded isn't in the song.
- **An edit connects a rack's macro only to what's in the same rack,** a box there with all it holds. That's asked once, at the end of the edit, whichever end of the cable the edit changed. Undo, opened files and the copy that's sounding aren't asked. Another control in a rack, such as an LFO, may move what's outside.
- **A rack that's off** has `on: false`. One that's on doesn't say so. It then sounds as if each node in it were off: an instrument is silent, and an effect lets the sound through. Each node's own `on` stays as it is, and counts again once the rack is on.
- **A rack can't be off where the sound that comes into it would come out twice,** because it would be too loud: where it splits and joins again, or where there's a way past a node of the rack. The refusal says from where, through what and by which other way. A cable that would make such a way is refused while the rack is off. Taking something away never is. On a track where nothing sounds yet, it's reckoned as if sound came in from another track, so that the first thing that sounds there isn't what's refused. Sound that goes round through a Delay is no such way: on a circle, a cable that goes back to what the sound gets to earlier doesn't count.
  - Only the rack's own track counts. So a rack can be off on a track that others send to, although they're also heard without it. That's as with a single device there.
  - Sound that goes round through a Delay isn't such a way. A loop may get as loud as it likes.
  - It's asked of edits, undo and what lands. An opened file isn't asked, nor is anything else that was done before, so a song always opens. If a rack is off like that already, other edits go on as usual.
- **An older copy of dawai refuses a song that has a rack,** as it does one with [a text about it](#the-text-about-the-song). Once every rack is gone and the song is saved, it opens there again, without the history from before that. A song without a rack is saved byte for byte as it was before there were any.

**What `song` does with them,** each one change and one undo. A window asks for each as an action, and no agent's tool can yet. Besides, a window's plain steps set only a rack's name and a macro's `pinned`:

- **Group** makes a rack of some nodes, and takes only neighbours: if sound goes out of them and comes back through another node, it's refused and says which. Controls on the track that move something, and only what's in the rack, come along by themselves. A control that's named goes in and keeps its cables, but a macro that also moves something outside is refused.
- **Ungroup** takes only the rack away. A macro of it that moves something stays, as a macro on the track. One that moves nothing goes, and that's the only time ungrouping asks the engine for a new plan, unless the rack is off. The sound is the same then too. **If the rack is off, each node in it is switched off by itself,** so it stays as it was heard. Undo gives back each node's own switch.
- **Switch** turns the whole rack off, or on again.
- **Take a rack out** takes out all that's in it, each as one node by itself, so the sound on either side is joined up. Just removing the rack's record would take its nodes along and join nothing.
- **Undoing a group never takes away what someone has put in since:** it's refused, and says who did.
- **A node put right between two of a rack's own joins it,** new, copied or moved: what it comes after is in the rack, and so is something its sound goes into. After the last one it's outside. That's also how the last one is moved out in place.
- **`in` a rack is last of what's there.** An effect takes all sound that leaves the rack. If that goes to different places from several nodes, it's after the last of them only, because all of it together would be louder. A source goes into the first node that all sources of the rack go through, or without any into its first effect. A control can go in and out too. In a rack that no sound leaves, such as an empty one, a node goes last on the track.
- **A node that's moved anywhere else leaves its rack,** and the cables that the rack's macros have into it, or into what it holds, are taken away and told. A Notes box in the same rack isn't anywhere else.
- **What leaves a rack that's off stays silent:** the node is switched off by itself in the same change, and so is a copy of one that lands outside. An effect goes on letting the sound through. If it goes to another rack that's off, its own switch stays as it is, as for anything that's put into one.
- **A copy of a rack that's off is off too,** also when its track is copied. A moved one stays off.
- **Copying a rack** copies its nodes with what they hold, and the cables between them. All else stays with the first, as when one node is copied. [Saving one](#a-saved-rack) takes the same along. It goes on a track, after a node, or after a rack: right after the first one is after that rack.
- **No copy is pinned,** of a rack, a track or one macro: two of the same knobs in a row help nobody. A rack that's moved keeps its pins. A copied track has copies of its racks.
- **Moving a rack** takes all of it to such a place, and joins the ends where it was. To another track, what can't come is what couldn't with one node.
- **A rack with a source in it is joined as a source, and one with only effects as an effect.** One that takes different sounds at several places is refused, unless they all pass its first effect: anywhere else each place would get all of the sound, and together they'd be louder. A rack can't be put between two of another rack's own.
- **If sound also leaves a rack halfway, to somewhere else than from its end,** a moved or copied one has only the end. Joined to the same place, that way would go straight past the rest of the rack, and could be much louder.
- **`stage` looks after names and levels,** as it does for a moved node. What's in a rack that comes to a track with a source is turned down together, by the rule for one Notes box below. How loud it was heard counts only if nothing in the rack gives sound but one Notes box. A copy on another track always comes in as a new one would.
- **A swapped node stays in its rack.** If it gets a Notes box round it, the box is in the rack instead. A new instrument for a track goes in the rack that all of the old one's sources were in.
- **A rack goes when the last node in it is removed.** One that still has a macro stays, and so does one whose last node was moved out.

## Numbers

- **Times are in quarter notes in the file,** such as `2.5`. In memory they're whole ticks, 960 to a quarter note. Three decimals always read back as the same tick.
- **Settings are in their real unit:** 800 Hz is 800. A cable's amount is in the unit its target is moved by, so 7 on a cutoff is 7 semitones. [node-files.md](node-files.md) lists the units.
- **In a file, `800.0` is a number and `800` is a count.** So a line of the history says what it holds even if the node it's about is gone. A field that holds something else than usual says what, such as `{"id":"a3"}` for the recording in a setting. When a song is read, a whole number is also taken where only a number fits.
- Settings, amounts and curve values are rounded to six significant digits as they come in, so what's shown is what's stored. Times, counts and seeds are whole numbers and never rounded.
- **Every song has a tempo and a signature at the start,** which can be changed but not removed. There's at most one of each at any time.
- A curve holds its first value before its first point, and its last value after its last. [The song's end](#the-songs-end) is where somebody set it, or where its last timeline clip ends.

## Tracks and patches

- **Every track has four nodes of its own,** made with it and only removed with it: `in` (sound arriving from other tracks), `mute`, `level` (with pan) and `out`. Instruments and effects go between `in` and `mute`. Something that has to come last, such as the final limiter, goes between `level` and `out`. They have `own` set, because a track can have a second `level` or `mute`. That never changes, and they can't go to another track, be switched off or be made into another node. There's only ever one `in` and one `out`. `main` can't be removed. A new song names it "Master", and gives it a limiter after its level, with a push of 0 and a ceiling of -1 dB. That makes everything 3 ms later, live playing too. Anyone can take the limiter out. Only a new song is given one: an added track isn't, and a song that's opened keeps what it has. So it isn't one of the things a song must have.
- **Sound cables have no amount.** Loudness is always a node, so it can always be automated. A control's cable has a fixed amount: to change how far it moves things while playing, move the control's own `depth`. That changes everything it's connected to. To change just one, give that one a control of its own: two LFOs with the same settings stay together, because both follow the beat. If `cycle` was changed while playing, they line up again the next time playback starts or jumps. A send is a small `feed` node with a level, cabled to another track.
- **A cable from a track says where it leaves:** `raw` (before mute), `before` (after mute, before level) or `after` (at `out`). A trigger uses `raw` unless told otherwise, so a muted kick still ducks the bass. Everything else uses `after`.
- A new track is cabled to `main`. One that goes nowhere is allowed: it's silent, and can still be a trigger.
- **A Notes box is a node that holds nodes.** What's inside runs once for each note. What's outside runs once. Everything inside knows its note without a cable. An inside node cabled to the box itself, into `out`, is where voices are added together and leave. A drum kit, a split and a layer are one or more Notes boxes. A box can have a list of rows (name, note, choke group), which is what gives a track a step grid. Values inside a list can be set, but not automated or moved: to move one drum's level, give it its own box.
- **Macros** are nodes in the song itself, or in a track.
- A fill is two curves on a stutter: one for its `hold`, and one for its `slice`. It isn't a kind of its own. [One kind of change](#one-kind-of-change) says how one is made.

## What's valid

The same rules check edits, undo, opened files and the copy that's sounding:

- **A slice is a place in a sample:** `at`, in whole frames from 0 to less than the sample's length, and no two at one place. It lasts until the next one, or the end.
- **Where a recording is chosen, a slice can be too,** by its id. It's then a shorter recording: from that slice to the next, with no loop points. So that it doesn't click, it runs on for 1 ms past its end, fading out in a straight line. The last one has nothing after it, and fades within its own last 1 ms. Its beats are still counted from cut to cut. Taking a cut away takes the entries that play that slice with it. A node that has the slice in a plain setting, such as grains, stays: the setting is emptied in the same change, and the node is silent until something else is chosen. A whole recording still can't be removed while anything uses it or a slice of it, a plain setting included.
- **Setting all of a sample's slices again** keeps the id of each one that's still at the same place, so what plays it stays. The others are cuts taken away.
- **When a sample gets a different recording,** its slices and loop points keep their time, even at another sample rate. Slices past the new end are cuts taken away, and loop points that no longer fit go. Whoever asked is told which.
- A point on a switch or a choice can only `hold`.
- Every field is known and in range, and everything named exists. An unknown field is refused, never ignored.
- Clips on one track's timeline don't overlap. A row has one clip for each track.
- A clip has no two notes with the same start and pitch. A curve has no two points at one time. So a note or a point can be named by where it is.
- **No two cables go from the same place into the same place:** the same `from`, `tap`, `to` and `into`. Two alike would double the sound. An `amount` makes no difference: to move a setting further, change the one that's there.
- One curve for each setting in each clip, and one in the arrangement. A clip's curves only move settings on its own track.
- No loops, through sound, triggers and controls together. The message gives the path: `Energy > Dirt > Energy`. **Sound may go round through a Delay, though,** if one of the cables on the way goes into its sound input. A control into its `time` doesn't open the way. A Delay that's off still counts, so switching one off is never refused: nothing goes round while it is. A box giving its notes to what's inside doesn't count.
- **In a loop, a Notes box counts as one thing.** Whatever comes from outside to the box, its settings or anything inside arrives at the box, and whatever leaves from inside leaves from the box. So a control inside can't move its own box's settings, or go out through a macro and back in. Cables between two nodes inside are followed as usual. **A way round through a Delay stays inside one Notes box, or outside all of them:** each voice has a line of its own, and what goes out of the box is all of them together.
- **Sound goes into a sound input, a trigger, a track or a box's `out`, and a control doesn't.** A control moves a setting. A sound or a track can only move a setting marked `fast`. Only what's directly in a box can go into its `out`.
- A key's mode is major, minor, dorian, phrygian, lydian, mixolydian or locrian. Its note keeps its spelling, so `Bb` stays `Bb`.
- A sample's loop ends after it starts, and by the end of the sample.
- A cable from inside a Notes box can move something outside: it follows the newest note. Sound leaves only through the box. Nodes marked "once" can't go inside.
- A sample can't be removed while something uses it. The message says what.
- What may be in a rack, what may be pinned, and when a rack can be off: [racks](#racks). That last one isn't asked of opened files.

Some things are allowed but reported: notes beyond the end of a clip's loop, points beyond it on a clip's curve, and a track that goes nowhere. A line towards a point beyond the loop's end goes on towards it, and is cut off where the loop ends.

## One kind of change

A change is a list of small facts: this field was X and is now Y, this record was made, this one was removed. It's all or nothing. Each has:

- a number that's never reused, and who made it, by a permanent id. If a player made it, which player, and "who" is whoever started that player
- the date, the bar, its words, which are a title and a line for each thing changed, and the agent's own title if it gave one
- the group it belongs to and its place in it, if any, and the change it undoes, if it's an undo
- the bars it put into the song or took out, if any

**Larger actions are built from these in `song`,** so the window and agents share them: put a node between two others, take one out and join the ends, swap one and keep what still fits, put a clip here and trim what's in the way, replace a stretch of notes or of a curve, copy things with everything in them, move a drum row to another note with its hits in every clip, swap a track's instrument and keep its effects.

**An edit that uses them is put together in a draft:** plain steps and actions, done in turn, each on the song as the ones before left it. What comes out is one list of plain steps, so it's one change and one undo, and landing and saving know nothing of actions. Whether the song is valid is looked at once, at the end, so on the way a draft may be what no song can be. It's put back when it's done or given up, and nothing has changed until the steps are carried out. Ids it gave out are used up.

- **`song` only knows ids.** Names for new things come from whoever asks. `song` finds a free one: the name itself, or with the next free number among everything on that track. A name that ends in a space and a whole number under 1,000 is counted on from there, so after `Bass 2` comes `Bass 3`, and after `TR-808` comes `TR-808 2`. Agents and the window get the same name.
- **What the edit did comes back as data,** the song before all of it against the song after: what's new and what's gone, which box was put round which node, new tracks that nothing comes out of, nodes whose sound goes nowhere, tracks that go nowhere now, nodes that lost their trigger, and controls that move nothing now.
- **There so far:** add a track, send a track to another, add a node, take one out and join its ends, swap a node, swap a track's instrument, copy a track or a node, move a node, a track or a row, and all that's below for clips, notes, curves, fills and what stands along the song. [tools.md](tools.md#how-nodes-are-joined) says where a new node goes. Taking one out joins whatever came into it to wherever it went, and never makes a cable that's there already.
- A new track gets the first colour no other track has. When there's no number left between two tracks for another one, they all get new ones in the same change.

**Swapping a node** changes what it `is`, and nothing else: it keeps its id, its name, its place and its history. The old one fades out and the new one starts from silence.

- **A setting stays** if the new node has one of the same name, in the same unit, that may be that value. Otherwise it's cleared. A value is never squeezed into range. For this `song` is told each setting's unit, as one plain word that it only compares.
- **Its curves, players, list entries and the cables that move it stay** by the same rule. A curve with one point that doesn't fit goes whole. Sound goes into the new one's sound input, and a trigger into its trigger, if it has one.
- **Whatever didn't fit is told,** each thing.
- **Only like for like:** a source for a source, an effect for an effect, a control for a control. A box can't take the place of what isn't one, or the other way round. A track's own nodes and a `feed` can't be swapped. In a Notes box, only one that may be in a box can come.
- A source that plays notes, put where there's no Notes box, gets one round it. What it was connected to is then connected to the box.
- **A source's level is set too,** by hand and by an agent that gives none, and its curves move by as much, so that it's no louder than the old one was and never above its own level. If the level is off and only an envelope lifts it, say, the lift gets smaller instead (#1593). So does one that goes past the top of the range. A number that a curve in the arrangement covers doesn't count, but goes down far enough to be no louder once the curve is removed. Of a macro that's half up, only half counts (#2226). When a track's whole instrument is replaced, what's in a rack that's off doesn't count as heard. Only if all of it was in that rack does it count, because the new one goes in there too and is heard once the rack is on. A Level or a Drive in the old Notes box that was turned down counts too, but not what a Filter there took away. The curves move also when the agent gives a level. By hand, a name that dawai gave becomes the new one's.

**Swapping a track's instrument** takes away every source on the track, with what's in it, and puts a new sound there: one source, or whatever else the one who asks adds, such as a sound with a file. It goes into whatever got sound from the old ones, so the track's effects stay, and a sound that went two ways still does.

- **An effect that only some of the sources went through goes with them,** unless sound from another track comes through it too. It was part of that sound. With one source, all effects stay.
- A control on the track that moved only things that went goes too.
- **What stays and was triggered by something that went is triggered by the new sound instead,** on any track (#2224). A Follow or a compressor that held a pad down with the old kick goes on doing that. One that heard only some of the old sound, such as the Kick of a kit, hears what has the same name in the new one. If that isn't there, it hears all of the new sound, and the agent is told: too much held down is better than suddenly too little. What would feed back into itself isn't joined, and one that hears nothing of the new sound then has lost its trigger, which is told too.
- **The new one is about as loud as the old one was heard,** with the track's own notes, and never more than 1 dB louder (#2292). Of one swap after another, that counts from the sound before the first. [core.md](core.md) says how it's measured.
- **If a saved rack comes instead, every rack with one of the old sources in it goes whole,** with its effects. Only what sound from another track goes through stays there, and the controls there that move anything on the track that it goes through, also outside the rack: without a limiter, that sound could suddenly be louder (#1948). So do its controls that move anything on another track, such as an LFO that holds a pad down (#2214). The new sound doesn't go through what stays, but to where the old rack led. The new rack stands by itself, and in no other.
- The clips stay. The answer names each source, effect and control that went, what stayed of an old rack, and which other tracks lost a trigger.

**Copying a track** makes everything on it again with new ids: its nodes with what's in them, clips, notes and curves. What named one of them names the copy. The copy comes right after the first, with a name and a colour of its own.

- **It goes where the first goes,** with its own sends. What triggers and moves its nodes from other tracks does the same to the copy. What other tracks send to the first isn't sent to the copy.
- **What stays with the first is told:** its players, and cables by which its controls or its sound move or trigger something on another track, such as a kick that ducks the bass. That would only happen twice.
- The final mix can't be copied.

**Copying a node** takes its settings, its lists, and what's in it if it's a box. Its connections, curves and players stay with the first. The copy is joined to what's there as a new node is, on any track.

**Moving a node** puts it after another one, or last, on its track, also into a Notes box or out of one, or on another track. The ends are joined where it was. Its settings, curves and players stay, and so does what moves and triggers it where that's allowed; a cable that isn't is taken away, and whoever asked is told. What runs once and a box stay out of a box, and what plays or follows notes stays in one. A control has no place in the order of the sound, so it only moves across a box's edge. A track or a row goes first, last, or after another.

- **Only an effect or a whole Notes box goes to another track.** It keeps its id, its settings, its lists, its players and its curves in the arrangement. Taken away and told: its curves in the old track's clips, what moves or triggers it from the old track, and any sound between it and the rest but the one joined up. What macros and third tracks do to it stays, and so does what it triggers and moves.
- **A Notes box that comes to a track with a source is turned down as a whole,** until no source in it is above where one added by hand begins. Its curves on those levels go down as much. A window and an agent are both told by how many dB.
- **Between two plain tracks it's never turned down by more than how far the new track's level is above the old one's,** and not at all if it isn't. So at its loudest it's no louder than it was heard. A source that's off and is lifted loses its cut from the lift, so its quieter moments go down by less. The highest here counts against the lowest there, with curves and with all that moves them. A track is plain if the box goes straight into its own mute and level, and from there one way on, without a send. It's never muted, its pan stands still, and no player and no sound moves its level. Both have to go on to the same track with the same pan.
- **Whenever it could be louder than it was heard, the first rule stays.** So also when something couldn't come along that may have held the box back, when the same edit has changed the box or its old track's level first, and when it has to go down but an effect in it doesn't get quieter by as much, such as a Drive.

**Clips:** put, move, copy, make longer or shorter, split, clear some bars, and copy some bars to another place. **Whatever is in the way makes way:** a clip that's covered goes, one that's covered in part is trimmed, and one that's covered in its middle becomes two. Clips that move or are copied together are never in each other's way.

- **Notes stay where they are in the song when a clip is trimmed,** at either end: `from` moves along, going round the loop. Nothing in the clip is removed, so it's all there again when the clip is made longer.
- **When a clip becomes two,** both have the notes and curves, and play on as if nothing was cut. A note held across the cut goes on too. The first is the clip itself, with its players. The second has none, and whoever asked is told.
- **A clip's loop can be doubled:** it's twice as long then, and its second half is a copy of the first, so it plays what it did. What's in the first half keeps its ids. A note or a line that goes past the loop's end is cut there, in both halves. Notes and points past the end make way, and whoever asked is told how many. The clip keeps its place, its length and its players. One doubling makes 5,000 new notes and points at most.
- **On another track a clip takes the curves along that fit.** One for the track's own level, pan or mute goes to that track's own. Any other goes to the node of the same type and name there, if there's exactly one. The rest are left out, and whoever asked is told which. A moved clip keeps its players, a copy has none.
- **Clearing bars only looks at clips.** Copying bars does too, unless whoever asks wants the automation along: then each of those lines is in the new place as it was in the old one, fills with it, and nothing outside changes. Tempos, signatures and sections are never copied. A clip that goes past an edge is copied only for the part inside, and where there was no clip to copy, what's there stays.
- **Whoever copies bars says which automation:** none, what's on these tracks, or all of the song's, also Master's and the macros'. A line that goes past their end stops at their last tick. Where a copied fill would run on from another, or into the next, the switch is let go for one tick between them. As for empty bars, whoever asks says which switches are fills.
- **To the Clips grid** a clip goes into a row that's named, into the first where its track has none, or into a new one at the end. The clip that was in that row goes. If the signature it comes from isn't the song's first, it gets that as its own. A clip from the grid plays its loop once in the song, unless whoever asks says how long.
- **A clip can be given in full,** with its notes and curves, so what was cut can be put back somewhere.

**Notes:** replace a stretch of a clip's notes or all of them, add some, and move some. A note with the same start and pitch is the same note and keeps its id. What's in the way of one that's added or moved makes way, and notes that move together never take each other's place.

**Moving a drum to another note** moves its hits in every clip on its track, also in the Clips grid. Whoever asks says which settings hold the drum's note, such as its row's and the range of its Notes box, because `song` doesn't know. It's refused if another drum on the track is on that note, or on the same one now: a hit doesn't say which drum it's for, so each would take the other's along. Whoever asks can name both, and they move together. Another drum is another row of such a list, or another node of the same type, so it can also be in a box of its own. One that plays both notes anyway, such as a layer over the whole kit, doesn't count.

**A tempo, signature or section** that's put or moved where another of its kind is takes its place. The tempo and signature at the start are never replaced or moved: that's refused, and whoever asked is told to set that one instead.

**Bars can be put into the whole song, or taken out of it.** Everything after them moves along, in one change and one undo: clips on every track, the song's automation and fills, sections, tempos and signatures. The Clips grid stays. Only whole bars, at bar lines. The loop and the playhead aren't in the song, so `song` doesn't move them: `stage` does, by [core.md](core.md#looping-some-bars).

- **What stands exactly at the place goes along.** So empty bars belong to what came before: its section, its tempo and its signature, and `long` is whole bars of that one. At bar 1 the first tempo and signature stay, and count for the empty bars too. A bar that a new signature had cut short stays short: its own signature is put at the place again.
- **Empty bars hold the value from just before the place.** A line that goes across stops there, holds, and goes on after them. One that arrives exactly there gets a point there too. That's so for the tempo as well. A line between whole numbers is cut into its steps, so that each one still comes at its own moment.
- **A fill is never held in empty bars,** also not one that ends exactly at the place. One that goes across ends there, and the rest of it goes. `song` doesn't know which switch is a fill, so whoever asks says it. Any other switch, such as a mute, holds as every line does.
- **A clip across the place** is split, with its players on the first part, and that's told.
- **When bars are taken out, what was in force where they end is in force at the join:** tempo, signature and section. So a section that begins in them and goes on keeps its name, and one that ends with them goes. A section also ends where the last clip does, or at an end that's set for the song if that's later. If the first bars go, the first tempo and signature get those values.
- **Automation at the join is a jump,** and so is the tempo: a `hold` one tick before. No point goes in where the value is the same.
- **A fill that goes across all of the bars** goes on, shorter. One that began in them goes as a whole: it would catch another moment than it was made for. If one ends at the join and another begins there, it's pressed again.
- **A clip whose beginning goes** is trimmed, and stays the same clip with its players. One that's cut in its middle becomes two.
- **The change says which bars moved,** in `moved_bars`: a list, in the order it was done, empty for nearly every change. Each has the place and how far, in ticks (`at`, `by`) and in bars as they were counted right then (`bar`, `bars`). If bars went out, `by` and `bars` are below zero. An undo has the list of what it undoes the other way round, last first. An edit that starts its group again has what the group had moved the other way round, then what it moves itself. Of these, two next to each other that are exact opposites at one place are left out.

**Replacing a stretch of a curve changes nothing outside it.** A curve keeps its first and last values for ever, so a point goes in one tick before the stretch and one at its end, with the value that was there. A line that's cut follows the unit's scale. That's so even if there was no curve before.

- The point before the stretch is a `hold`, so the value stays there until the first new point. At the very start there's no tick before, so no point goes in.
- The last new point holds until the end of the stretch. A new point exactly at the end goes one tick before it, so a line can cross the whole stretch.
- With no new points, the value from before the stretch holds through it. If there was no curve, nothing happens.
- A point that would change nothing isn't put in: before the stretch if the value is held there already, and at its end if it's the last new value anyway.
- **Only recording can let the last value go on.** Whoever asks for that gets it if the setting had no curve there before this group of edits, only the group has changed it since, no point comes after the stretch, and the history still goes back to the group's first edit. If not, the value from before comes back at the end, as always, and the answer says so. It's never refused: a recording mustn't be lost over this.
- It can also take many values, and makes few points of them.
- **With no curve before, the value outside is the stored one,** and the new curve now holds it there, so turning the knob later is hidden. In a clip, a new curve also covers the arrangement's for the whole clip: there, the value outside can change. Whoever asked is told.

**A jump in a curve** is a `hold` point one tick before the new value, because two points can't share a time.

- **A point put or moved onto another takes its place.** If whoever asks wants a jump, the one that was there goes one tick earlier and holds, and the new one goes on as that did. If there's a jump there already, it takes the place of the end it's nearer to along the setting's scale. At the very start there's no tick before, so it always takes its place.
- **Both ends move along together** when one goes to another time. A new value is only for the one that's moved. If a jump comes to the very start, its earlier end goes.
- If its later end is removed, the earlier one goes on as that did.
- **A curve goes with its last point.** Whoever asked is told which settings got a curve or lost one, and what each follows now: the arrangement's curve, or the stored value.

**Fills,** such as a stutter for half a bar, are made by holding a switch for a stretch: put, move, make longer or shorter, cut and let go. `song` knows no stutter, so whoever asks says the node's type, which setting is the switch, and which others are set while it's held, such as `slice`. All of it is replacing a stretch of the song's curves for those, never a clip's.

- **Ones that touch are one catch:** the switch stays held where one ends and the next begins. A cut lets it go for the one tick before, so it's pressed again exactly there.
- What else is there makes way. After a fill, and where one is taken away, each setting has the value it had before.
- **If the track has none of that type, one is added last in its sound,** in the same change, and whoever asked is told. With several, they say which.
- **When the switch isn't held anywhere any more, all of those curves go,** and the node stays. If the node's own switch is on, they stay, or it would be held all the time.

**A few points from many values,** for recording a knob and for Keep, is made here too. The list of nodes says each setting's scale: evenly, by times, or never, for what can only be set.

- The points are never further from the values than whoever asks allows, at any tick. That's a share of the setting's range along its scale, so they need no units. It's measured on values rounded to six digits, as they're stored.
- The first and the last value are always points, exactly as they were.
- Each value says whether it holds or goes in a line to the next. So a jump is only ever where the values say so.
- A switch, a choice and a whole number are always exact, and only get `hold` points.

**Each change has its own words,** made in `song` when the change is: a title, and a line for each thing changed. One maker does it from before and after and the names in the list of nodes, never one for each feature. The window and agents show the same words. That list also says how a value is written and read, such as `400 Hz`, so that's in one place too. If an edit was one larger action, such as moving a clip, the maker is told which, and uses it only for the title and only if what changed agrees. Only the words are kept.

**Writing notes back as text keeps ids.** A note with the same start and pitch is the same note.

**Undo makes a new change.** Any change can be undone by number, and undoing an undo is a redo. It's refused, with the reason, if someone has changed the same thing since or the result wouldn't be valid. A later change that has itself been undone doesn't count as changing it, nor does its undo, so going back one change at a time works.

**A group undoes as one, and so does any change in it.**

- It belongs to one person: two agents using the same group name have two groups.
- **Undoing a group ends it.** The next edit with that name starts a new one. So a group is known by the number of its first edit, not by its name. Each edit also says which one of its group it is: first, second and so on.
- **Cancelling is the exception:** it takes back one change that's still waiting, and leaves the rest of the group as it is. Undoing the group later skips what's already undone. If that undo has itself been undone, the change isn't undone any more.
- An undo is never in a group.
- **An edit can start its group again.** It takes back everything the group did, does its own steps from there, and keeps only the difference from the song as it was just before, as one ordinary change in the group. It's refused when undoing the group would be.

**"The same thing" is one field of one record.** The song can say at once who last changed any field, and when.

## Saving

A song is a folder, `Name.dawai`. **A song's name is its folder's name** ([below](#a-songs-name-and-its-folder)). What's in it:

| File | What's in it |
|---|---|
| `history.jsonl` | Every edit, one line each, added at the end. **This is written first.** Its first line gives the format's version and the edit it starts after |
| `people.json` | Everyone who has changed the song, and every agent that has looked at it: permanent id, name, the names an agent had before, and whether they're a person or an agent. For an agent, also the oldest change it hasn't seen, or the next number if it has seen them all. 0 if that isn't known. A second number says up to which change it isn't known what the agent has seen, 0 as a rule |
| `song.jsonl` | The song, one record a line. Its first line gives the format's version, the last edit it includes and how many records follow, so a file that lost its end is noticed |
| `numbers.json` | How far the counts are taken, for changes and for ids |
| `name.json` | What the folder was called when that was last the song's own name too: `{"folder":"Rain"}`. An older dawai doesn't look at it, and a song from before it has none |
| `in-use` | Nothing. Whoever holds the system's lock on it has the song open. The other files are swapped for new ones, so a lock on those would protect nothing |
| `beside.jsonl` | Lines for History that are no change to the song, such as that an agent saved a rack to the browser, or which change opened which version: after which change, when, who, and what the agent was called then. The newest 200. It's only there once there has been one |
| `samples/` | Audio, named by a fingerprint of its contents, so the same sound is stored once. The ending says what's in the file, such as `.wav` or `.flac`, so other programs can open it |

- Each edit is on disk within a second. `song.jsonl` is written beside the old one, then swapped in. That's once a minute at most, and when the song is closed: the history keeps the edits safe, and `song.jsonl` only makes opening quick.
- **Saving has a thread and a copy of the song of its own,** so editing never waits for it. If the disk is full or can't be written to, the person is told for as long as that lasts. It's tried again every second, and nothing is lost while the song stays open. If only `song.jsonl` doesn't fit, its half-written copy goes, so that the history has the room, and it's tried again after a minute. A folder that can't be written to still opens. If the folder is moved while the song is open, nothing is ever written to what's there instead: see "A song's name and its folder".
- **One dawai has a song open at a time.** A second one is refused. On a disk that can't lock, it opens and says that it isn't protected.
- **The other app's folders are refused** before anything is made or written, however they're spelled or linked to. It's one check, in `song`, for songs and for dawai's own files.
- **A new song is made under another name,** and gets its own once it's all there. One that's already made, such as First song, starts with an empty history, so nobody can undo a part of it. Its counts go on from what making it used.
- Opening reads the song, then any later edits. A half-written last line is cut off the file, so the next one doesn't run on from it. So a crash loses at most the last second, and never leaves the two out of step.
- **Tidying the history isn't built yet** ([#89](https://github.com/dawai-app/dawai/issues/89)). Until then all of it is kept, and it only grows. These are its rules. **It's done now and then, never while adding to it.** A group's edits become one entry, and only the newest 20,000 entries are kept. **`song.jsonl` is saved first,** up to the last edit, so nothing that's dropped is needed to open the song. The new history is written beside the old one, then swapped in, so a crash leaves one or the other whole.
- **The one entry goes where the group's last edit was,** keeps its number, and lists the numbers it stands for, so undoing any of them still finds it. It counts as one of the 20,000.
- **Only edits that landed more than ten minutes of playing ago are joined,** even if their group is still going. Nothing that's waiting, or landed since then, is joined or dropped. Keeping what was just heard needs to know when each one landed. `song` can't tell what has landed, so `stage` gives it one number: the oldest edit that's waiting or landed in the last ten minutes of playing. Everything before that number can be tidied, and nothing from it on. Just after opening, everything can.
- **Joining never changes what undo does.** If any edit from outside the group came in between, whoever made it, and touched the same records or ones that name them, the group is joined only up to there and again after it. An undo counts as outside. A change that was cancelled is never joined, and the group isn't joined across it, even if the cancelling was itself undone. The group may then stay as several entries, which still undo together.
- **A group with a part dropped can't be undone,** and neither can any change in it. The message says it's too old. A gap in the group's own count shows that a part is missing.
- **Who changed a field before the oldest edit kept isn't known.** It's shown as "earlier". To an agent that last looked before then, it counts as changed since.
- **Numbers are set aside before they're used.** Cues and landings take numbers from the same count as changes, and private tries take ids, but neither is saved. So `numbers.json` says how far each count is taken, at least a thousand ahead, and is on disk before any of those are given out. It's swapped in whole. Opening starts after it. Only a private try that waited while its song was closed can still make what it has ids for ([#2366](https://github.com/dawai-app/dawai/issues/2366)): that's in memory. Ids are taken 100,000 ahead and the next lot is asked for when half are left, so a big paste doesn't wait. If they still run out it waits for the disk, a second at most. It goes on without if the disk is failing, as nothing is being saved then. Closing writes how far they really got, so they only jump after a crash. Tidying never touches it, and it's still right if the history can't be read. If it's missing, opening starts a million after the largest number found anywhere. Otherwise `#415` could mean two things to an agent that was here before a crash.
- **A new agent is on disk before its first look is answered,** in dawai's own list. Otherwise a crash would make it new again, and everything it had missed would count as seen. The song gets it before the agent's first change. If a crash comes before that, what it has seen isn't known, and it has to look again.
- **Someone new and a new name are written before their change is.** How far an agent has seen is written once a minute at most, and when the song is closed. So after a crash it may be told something twice.
- **A person's id starts with `p` and an agent's with `a`.** Whoever is in the history and not in `people.json` is put back with their id for a name, and dawai's own list gives them theirs. If that hasn't got it either, the person is told. So a song from before there was a `people.json` opens like any other.
- **A person can change the name that goes with their songs,** and their earlier names don't stay ([#691](https://github.com/dawai-app/dawai/issues/691)): they may not want their real name passed on. Nobody is looked up by them, because a person is known by their id, which stays. So for a person, also one from another Mac, the names before are always empty. An older dawai may have put one there: it's dropped when the song is opened, and the file is written at once. An agent's stay, because they go on working.
- **The new name is in `person.json`, with dawai's own files, before it's in a song.** If it can't be written there, nothing changes and the person is told why. The song that's open gets it at once, and any other when it's next opened. What was already passed on, and backups, still have the old one.
- If `people.json` can't be read, the song opens and says so. The file as it was found stays beside the new one, as `people-unread-1.json`. **But not once the person at this Mac has changed their name,** which `person.json` says as `renamed`: their old one could be in it. Then opening a song keeps none, and removes those that are there.
- **A line in History that's no change** is never in the history's own file: an older dawai would refuse the song ([#1957](https://github.com/dawai-app/dawai/issues/1957)). It's in `beside.jsonl`, such as `{"after":412,"date":1798453200000,"who":"a7","name":"Moss","saved_rack":"Growl 2"}` after a first line `{"dawai":"beside","version":1}`. An older dawai doesn't look at that file and leaves it. The line takes no number and undo passes over it. "Save as" brings it along. A person's name is never in one.
- **Nothing in `beside.jsonl` keeps a song from opening.** If it's damaged, the person is told, and the file as it was found stays as `beside-unread-1.jsonl`. If a newer dawai wrote it, or the disk can't read it, nothing is shown from it and nothing is written to it: new lines last until the song is closed. A kind of line that this dawai doesn't know stays as it was written, and isn't shown.
- **It's written by the thread that saves the song,** at once, whole beside the old one and swapped in, after the changes that were handed over before. If that fails, no change waits for it, and it's tried again every second.
- **What a crash left isn't trusted to be on disk.** It can be read, and even be called synced, and still be gone after a power cut. So if the history has edits that `song.jsonl` hasn't got yet, opening writes the history anew and swaps it in, before anything counts as saved.
- **Each edit in the history gives the one before it,** so a missing piece is noticed. Opening also goes back through the history from the song as it was saved. What doesn't fit isn't this song's history. Tidying writes these anew.
- If the history can't be read, the song still opens, and says so. The newest part that fits is kept, and what's older is too old to undo. Edits that `song.jsonl` hasn't got yet are done first. The file as it was found stays beside the new one, as `history-unread-1.jsonl`, and is never written over.
- **Which bars a change moved is in its line, as `moved_bars`,** and only if it moved any. When a group becomes one entry, the lists of its edits are joined in order. An older dawai doesn't know it. It can't undo such a change or anything before it. A copy from before #1375 refuses the song if such a change was the last one saved, also after a proper stop. Any edit after it, and it opens.
- **Something new in an edit is a field of its own in its line,** which is only there when it's needed. A dawai that doesn't know it opens the song if `song.jsonl` has that edit already, and refuses it if not.
- **An undo's line says which group it ended,** because cancelling a group's only edit doesn't end it.
- A song from a newer dawai is refused with a message, never half-opened. So is one with a node, a kind or a setting that this dawai doesn't know, also if that's only in edits that `song.jsonl` hasn't got yet.
- **A missing recording that turns up again** goes back by itself if its contents are the same, with no edit. A different one in its place is an edit, after asking.
- **A recording's ending comes from what's in it, never from the name it had.** So the same recording always has one name. One is looked up by the fingerprint alone, and read through to see that it's the same as ever.
- **A recording is on disk before the edit that uses it.**
- A sample's file goes only when neither the song nor its history uses it. So far none ever goes ([#619](https://github.com/dawai-app/dawai/issues/619)).
- A new setting on an old node has to start at a value that keeps old songs sounding the same. [node-files.md](node-files.md) has the rule.

### A song's name and its folder

The song has its name in its own record, and so has its folder. They're one name ([#2159](https://github.com/dawai-app/dawai/issues/2159)), and differ only while a song that was renamed is open.

- **A rename in dawai is an ordinary edit,** for people and agents alike. dawai shows the new name at once. The folder gets it when the song is closed or dawai quits, and is never moved while the song is saved there.
- **When a song is opened and the two differ,** `name.json` tells who changed theirs. If the folder is still called that, or there's no such file, the song was renamed in dawai: its name wins, and the folder follows before the song is open. If the folder is called something else, somebody renamed it in Finder, and that wins: the song gets the name as a change by dawai itself (`d1`), which anyone can undo and which nobody's ⌘Z takes for their own.
- **If somebody moves or renames the folder in Finder while the song is open,** dawai asks the Mac where it is before it next writes, and saves there from then on. It believes the Mac only if the folder there is the very one it has open. If that has another name, the song gets it in the same way as at an opening: whoever renamed last wins. A name that dawai doesn't allow doesn't go to the song, and the folder keeps it. In the Bin, in another app's folder or on another disk the song isn't saved. It stays open and says so, and is saved by itself once its folder is back on its disk, anywhere else.
- **If the folder can't have the song's name,** because something beside it has that, no file can be called that, or a link in the songs folder leads to it, the song gets the folder's name when it's next opened, and the person is told. What was there isn't touched.
- **No folder is ever moved onto anything,** also not onto an empty folder. The Mac looks and renames in one step. On a disk that can't do that, and wherever dawai can't be sure, the folder keeps its name and the person is told. A wrong name is small, and a lost song isn't.
- **The order is:** the song is closed; `last-song.json` has both places, if it's the song that was open last; the folder is renamed, with the lock on `in-use` held; `name.json` has the new name; `last-song.json` has the new place alone. After a crash between any two the next opening finds the song and does the rest. If a step before the renaming fails, such as on a full disk, nothing is moved.
- **A closed song that's renamed in Files** (#2262) gets its new name as if in Finder: only the folder is renamed, in the same order. If there's no `name.json`, or it already has the new name, the folder's old name is written there first, and nothing is moved if that fails. So the song takes the new name when it's next opened.
- **Something that's wrong with a song comes first:** if it opens with a note, or can't be saved, neither name is touched.
- **With `--song` the folder keeps its name,** because whoever started dawai gave it.

**A name is the same agent in every song.** Its permanent id is looked up in the song's own people first, then in dawai's list.

**A person is the same one in every song too.** Their id is made once, at random as an agent's is, and kept with dawai's own files in `person.json`. If that file can't be read, dawai says so and doesn't start: with a new id, everything they had done would be someone else's. Someone who worked on the song in another dawai is shown by their name, and nobody else's undo takes back what they did. Before this, every person was `p1`. In an old song that counts as whoever has it open, in the log and for undo, and nothing in its files is changed for that.

The person's name starts as the Mac account's, and they can change it. It's one name for all of dawai, kept with dawai's own files and written into each song as it's opened.

**A saved sound is a piece of a song:** some nodes, cables, entries and samples in the same format. Adding one copies it in with new ids and no link back. Those that come with dawai are one file each in `sounds/`, and nothing else names them: a new file is a new sound.

- **It's only nodes, settings and cables that anyone could have put there.** Once it's on a track it's no different from one built by hand. Changing a file never changes a song.
- The first line says what it is: `{"dawai":"sound","version":1,"name":"Clap","sort":"drum","short":…,"about":…,"words":[…]}`. `sort` is `instrument` or `drum`, `short` a few words for a list, `about` one sentence, and `words` more to find it by. The file's name is its id, and never one that a node has.
- Then come its records, one a line. **`t1` stands for whichever track it goes on,** and isn't in the file, and nor are the track's own nodes. A cable to `t1` has no `into`: the sound goes where a new source would go, through the effects that are there.
- So far a file has nodes, entries and cables. Recordings beside it, each with a line saying where it came from, come when a sound needs one.
- **A file is right if a new song takes it.** If not, dawai says which line is wrong. It writes down every setting that matters to the sound, also one at its starting value.
- `crates/dawai/tests/sounds.rs` plays every file, and holds them all to how loud the first press may be.

### Versions

A version is the whole song as it was at one change ([#2259](https://github.com/dawai-app/dawai/issues/2259)). The owner: "a version is just a version", and none is lost or rewound.

```
versions/3/song.jsonl     the song, in the form of its own file
versions/3/version.json   {"dawai":"version","version":1,"change":412,"date":1798453200000,"who":"a7","called":"Moss","name":"Warmer bass","from":2,"bytes":51234,"sum":"9f86d0…"}
```

- **The small file** has the song's newest change in it, when it was made and by whom. `called` is what an agent was called then, and is never there for a person. `name` is missing until it has one: then it's called by its number. `from` is the version the song had grown from, which nobody is shown yet. `bytes` and `sum` are how long its song file is and that file's SHA-256, so damage is noticed.
- **Once it's made, nothing in a version changes but its name.** For that the small file is written beside and swapped in. dawai never removes a version, and a new one gets the number after the highest there is, also counting those it can't read.
- **A damaged one, or one from a newer dawai, is listed as that** and never touched. The list looks at the small file and how long the song file is. The fingerprint is compared whenever a version's song is read.
- **It has the song with what still waits to land,** but not what's only played, and no private try.
- **The thread that saves makes it,** so neither the song nor the sound waits. Whoever asked hears when it's on the disk, or why it couldn't be. Edits that come after the asking aren't in it. Closing the song finishes what was asked.
- **The order is:** every change up to then is in the history, on disk; both files are written in `versions/new` and synced, and so are their names; that folder gets its number; the names in `versions/` are synced. Only then is anyone told. After a crash it's there whole or not at all, and what's left in `versions/new` goes at the next opening. A failed step leaves the song and the other versions as they were.
- **It shares the song's recordings.** Each is on disk before the edit that uses it, and so before the version. **A recording that any version uses is never cleared away** ([#619](https://github.com/dawai-app/dawai/issues/619)).
- **Opening one is one ordinary change,** with one line in History and one Undo. It brings back everything but the song's name, with the ids it had. Work that's in no version yet is made one first. If that can't be written, nothing is opened. Undo never touches a version. An agent opens one in the same way ([#2365](https://github.com/dawai-app/dawai/issues/2365)), and the version made first has its name on it. That opening is heard at the next bar, as any change by an agent, and a person's at once.
- **Agents' edits that still wait are taken out first,** in a change of dawai's own, and the agents are told. They're in the version that was just made, and Undo doesn't bring them back. Agents' cues and running players stay.
- **Which version the song is on** is told by the newest change that made or opened one, of those the song has. Opening one leaves a line in `beside.jsonl`, such as `{"after":431,"date":1798453260000,"who":"p3","opened_version":2,"change":431}`, so an older dawai can still open the song. An opening that's undone doesn't count, and brought back it does again. Without that line it's the version that was made last. So it's the same after a restart.
- **Whether it has changed since** is told by comparing, record by record, with the song in that version. The thread that saves keeps that up as changes are saved, and looks only at the records they touch. So an edit and its undo is no change. The song's own name doesn't count. If that version can't be read, the song counts as changed.
- **With nothing changed, none is made,** and the answer says which version has it. That one is read and compared first. If it turns out to be damaged, a new one is made.
- **An older dawai** opens a song that has versions, and leaves them alone.
- If someone deletes the newest version's folder in Finder, its number can come again.

### Save as

"Save as" makes a song of its own and brings everything along: History, Undo, people, versions, and every recording that one of them or a private try needs. You go on in the new song, with all that waits and all you can undo, and the old one stays as it was at one change. For the sound nothing happens.

1. **The new song is made under a hidden name,** `.Name.dawai.<number>.new`, beside where it will be. Its recordings and versions are copied while everybody goes on, without taking room where the disk can do that. All the rest is written from memory, so it also works when the old song can't be saved. Each recording is read and held against its name, and only what's right is brought along.
2. **For the last of them no recording comes in.** One that's on its way waits until the song has gone over, and then it comes into the new one.
3. **The thread that saves does the step, between two changes.** It saves the old song up to there, as far as it can. The new folder gets everything it hasn't got yet, and the same change is its last. All of it is synced. Then it gets its name, in one step that refuses if anything has that, and the folder it's in is synced.
4. **From then on it's the open song:** for the thread that saves, for recordings, for the newest songs and the one that opens at the next start. It was locked from the beginning. What comes later goes there alone.
5. **The old song is closed** on another thread, which nobody waits for. Only then is its lock let go.

- **Until the new folder has its name, nothing is taken from the old song,** and after any error it goes on as if nothing had been. What there is of the new one goes. If the name can't be synced, the folder gets its hidden one back before it's removed. Only a disk that can never sync a folder is no reason to stop.
- **So after a crash** the old song has everything up to the step, and after the step the new one has all of that and what came later. Before the step there can be a hidden folder left over, which nobody removes yet.
- **The name** is a change by dawai itself, so nobody's Undo takes it. `name.json` in the new folder has the name from before until that's saved. So if dawai stops between, the song gets its folder's name when it's opened.
- **Numbers:** the new folder sets aside as many as the old one had, and then as far again as always. So no number is given out twice, whichever of them goes on.
- **What can't be read isn't brought along,** and whoever asked is told what it's called, also a version. An error in the new folder ends the whole thing. `beside.jsonl` from a newer dawai is copied as it is. Files that were set aside because nobody could read them stay with the old song.
- **1 GB of the disk stays free.** It can be stopped until the step. Opening another song and quitting stop it too. Only one goes on at a time.
- **Not solved:** a disk that hangs in the middle of the step. Nothing is saved until it goes on, as with any other save, and the window says so.

### A saved rack

A rack that's kept for every song is one more saved sound, in a file of its own. Where those files are is in [core.md](core.md). How one gets into a song is there too.

```
{"dawai":"rack","version":1,"name":"Growl","records":6}
{"id":"k1","kind":"rack","in":"t1"}
{"id":"n1","kind":"node","in":"t1","is":"filter","name":"Filter","on":true,"rack":"k1","set":{"cutoff":800.0}}
{"id":"n2","kind":"node","in":"t1","is":"drive","name":"Drive","on":true,"rack":"k1"}
{"id":"w1","kind":"cable","from":"n1","to":"n2","into":"sound"}
{"id":"w2","kind":"cable","from":"t1","to":"n1"}
{"id":"w3","kind":"cable","from":"n2","to":"t1"}
```

- **The first line** has the name, which is nowhere else in the file, and `by`, the agent's name, if an agent saved it. `records` is how many lines come after it, as in `song.jsonl`: without its last lines a file could still be right, only silent or without its knobs.
- **Then the rack, its samples, its nodes with all they hold, their entries and cables,** in the song's own words. Ids count from 1 in each file.
- **`t1` stands for whichever track it goes on.** A cable from `t1` says where sound comes in, and one to `t1` where it goes out. Both have only `from` and `to`: it's always the ordinary sound input. A rack with an instrument has none from `t1`.
- **What comes along is what a copy of a rack has,** by one function for both ([racks](#racks)): settings as they're written, macros with their cables, entries. Automation, players and all cables to or from outside stay behind. Besides, it takes each sample that it plays, with all its slices, its loop points and `source`. A rack that can't be copied can't be saved.
- **Never in it:** pins, places in the graph, and the rack's own `on`. A rack that's off is saved on, so nobody finds a silent one. What's off inside it stays off. A file that has one of these is refused, so **a later dawai that wants one raises `version`.** Otherwise this one would call its files damaged, and not newer.
- **Whoever saves it is told what stayed behind:** one for each thing outside, with that thing's name, whichever way the cable went. `sidechain` is a sound from outside that triggers or moves something in the rack, or that comes straight from another track. `control` is a macro or an LFO where one end is in the rack and the other isn't. Not told: a sound of the rack that triggers something outside, because the rack lacks nothing without it, and a way in or out halfway on its own track, which a copy leaves too.
- **Reading says which line is wrong,** and whether the file is from a newer dawai or damaged. As with any saved sound, it's right if a new song takes it.
- **Putting one in a song** joins it as a copy of a rack is, by the same function. A sample that's in the song already is used again if its file, root, beats, loop points and slices are the same, whatever it's called there. Otherwise the rack gets its own, and the song's stays as it is.
- `crates/translator/tests/saved_racks.rs` holds random racks to that: one that's saved and put in another song sounds like a copy in its own song, sample for sample.

## What was tried

[Throwaway code](evidence/experiments/song-format/) with eight of the kinds and made-up settings, in the sandbox:

- 5,000 random sessions by a person and two agents. Undo always brought back exactly what was there. Everything saved could be opened. Once every change had landed, the sound was always the same as the song.
- The person's changes never had to wait. About 94 in 100 landed alone. About 5 in 100 brought one waiting change forward, and the last 1 in 100 more than one.
- With 73,900 records (30 tracks, 50,000 notes): turning a knob takes 0.4 µs, moving a note 6 µs, saving 37 ms and opening 86 ms. With 8,500 records the first two take 0.4 and 4 µs. Those don't slow down as the song grows. Adding a cable looks at every cable: 47 µs with 300 nodes, as the reviewer measured.
- It found three faults in how changes land, one of them found by the reviewer, all now in [core.md](core.md#when-changes-land).

- The reviewer tried joining groups in a small model of their own: 60,000 random sessions with two people, notes and clips. An earlier wording made 2,486 undos fail that should have worked, and 87 give a different song. With the rules above for edits in between and for cancelling, there were none of either.

**Not tried there:** the ten minutes, dropping old entries, when a group ends, rounding, samples, entries, players, and the rules about Notes boxes and clip curves.
