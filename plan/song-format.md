# The song format

What a song is made of, how it changes, and how it's saved. The chief architect settled this on 22 December 2026. The parts of the core and how changes reach the sound are in [core.md](core.md).

## A song is a list of records

Each record is one thing, such as a track or a note. It has an id, a kind and some fields. That's all a song is, so undo, saving, copying and checking are each written once.

```
{"id":"t3","kind":"track","name":"Bass","colour":4,"order":3}
{"id":"n12","kind":"node","in":"t3","is":"filter","name":"Filter","on":true,"set":{"cutoff":800,"resonance":20}}
{"id":"w20","kind":"cable","from":"n40","to":"n12","into":"cutoff","amount":7}
{"id":"c31","kind":"clip","in":"t3","name":"Answer","loop":16,"from":0,"row":"r1"}
{"id":"x204","kind":"note","in":"c31","at":2.5,"pitch":44,"len":0.5,"vel":96}
```

**Each kind is described in one table in the code:** its fields, what each may hold, and whether it's needed. The checks, the random test edits and the window's types are all made from that table. A new kind or field is one new entry, plus any rule of its own.

**Ids** are a letter for the kind and a number. Numbers are never reused in a song, even after an undo, and a private try takes its numbers from the same count. A name can change and can repeat. An id can't.

## The kinds

"In" is what a record belongs to. Removing something removes everything in it.

| Kind | Letter | Fields |
|---|---|---|
| **song** | `song` | name, key ("F minor"), aim (loudness target, in LUFS) |
| **tempo** | b | at, bpm, then (`hold` or `line` to the next) |
| **signature** | g | at, top, bottom. It always starts a new bar, so the bar before may be short |
| **section** | s | at, name. It lasts until the next |
| **track** | t | name, colour, order. The final mix is a track with the id `main` |
| **row** | r | name, order. A row of the Clips grid |
| **clip** | c | in (track), name, loop (how long before it repeats), from (how far into the loop it starts), and one place: **row**, or **at** and **for** on the timeline. A grid clip can hold a signature, for display only |
| **note** | x | in (clip), at, pitch (0–127), len, vel (1–127) |
| **node** | n | in (song, track or a Notes box), is (which node), name, on, x, y, and its settings under `set` |
| **entry** | i | in (node or sample), list, order, and its values under `set`. One line of a setting that's a list, such as a drum row or a sampler's sample |
| **cable** | w | from (node or track), tap, to (node or track), into (an input or a setting), amount |
| **curve** | v | in (a clip, or nothing for the arrangement), node, setting |
| **point** | p | in (curve), at, value, then (`hold` or `line`) |
| **sample** | a | name, file, source, rate, frames, channels, root, beats, and loop points if it has them |
| **player** | y | name, on (the clip, track, setting or song it plays), code, seed, by |

## Numbers

- **Times are in quarter notes in the file,** such as `2.5`. In memory they're whole ticks, 960 to a quarter note. Three decimals always read back as the same tick.
- **Settings are in their real unit:** 800 Hz is 800. A cable's amount is in the unit its target is moved by, so 7 on a cutoff is 7 semitones. [node-files.md](node-files.md) lists the units.
- A number is rounded to six significant digits as it comes in, so what's shown is what's stored.

## Tracks and patches

- **Every track has three nodes of its own,** made and removed with it: `in` (sound arriving from other tracks), `mute`, and `level` (with pan). Everything else goes between `in` and `mute`.
- **Sound cables have no amount.** Loudness is always a node, so it can always be automated. A send is a small `feed` node with a level, cabled to another track.
- **A cable from a track says where it leaves:** `raw` (before mute), `before` (after mute, before level) or `after`. A trigger uses `raw` unless told otherwise, so a muted kick still ducks the bass. Everything else uses `after`.
- A new track is cabled to `main`. One that goes nowhere is allowed: it's silent, and can still be a trigger.
- **A Notes box is a node that holds nodes.** What's inside runs once for each note. What's outside runs once. Voices are added together where sound leaves the box. A drum kit, a split and a layer are one or more Notes boxes. A box can have a list of rows (name, note, choke group), which is what gives a track a step grid.
- **Macros** are nodes in the song itself, or in a track.
- A fill is a pair of `hold` curves on a stutter node. It isn't a kind of its own.

## What's valid

The same rules check edits, undo, opened files and the copy that's sounding:

- Every field is known and in range, and everything named exists. An unknown field is refused, never ignored.
- Clips on one track's timeline don't overlap. A row has one clip for each track.
- A clip has no two notes with the same start and pitch. A curve has no two points at one time. So a note or a point can be named by where it is.
- One curve for each setting in each clip, and one in the arrangement. A clip's curves only move settings on its own track.
- No loops, through sound, triggers and controls together. The message gives the path: `Energy > Dirt > Energy`.
- A cable from inside a Notes box can move something outside: it follows the newest note. Sound leaves only through the box. Nodes marked "once" can't go inside.
- A sample can't be removed while something uses it. The message says what.

Some things are allowed but reported, such as notes beyond the end of a clip's loop.

## One kind of change

A change is a list of small facts: this field was X and is now Y, this record was made, this one was removed. It's all or nothing. Each has:

- a number that's never reused, and who made it, by a permanent id. If a player made it, which player, and "who" is whoever started that player
- the date, the bar, one line saying what it did, and the agent's own title if it gave one
- the group it belongs to, if any, and the change it undoes, if it's an undo

**Larger actions are built from these in `song`,** so the window and agents share them: put a node between two others, take one out and join the ends, swap one and keep what still fits, put a clip here and trim what's in the way, replace a stretch of notes or of a curve, copy things with everything in them.

**Writing notes back as text keeps ids.** A note with the same start and pitch is the same note.

**Undo makes a new change.** Any change can be undone by number, and undoing an undo is a redo. It's refused, with the reason, if someone has changed the same thing since or the result wouldn't be valid. A group undoes as one.

**"The same thing" is one field of one record.** The song can say at once who last changed any field, and when.

## Saving

A song is a folder, `Name.dawai`:

| File | What's in it |
|---|---|
| `history.jsonl` | Every edit, one line each, only ever added to. **This is written first** |
| `song.jsonl` | The song, one record a line. Its first line gives the format's version, the last edit it includes and the next free number |
| `samples/` | Audio, named by a fingerprint of its contents, so the same sound is stored once |

- Each edit is on disk within a second. `song.jsonl` is written beside the old one, then swapped in.
- Opening reads the song, then any later edits. A half-written last line is dropped. So a crash loses at most the last second, and never leaves the two out of step.
- If the history can't be read, the song still opens, and says so.
- A song from a newer dawai is refused with a message, never half-opened.
- A sample's file goes only when neither the song nor its history uses it.
- A new setting on an old node has to start at a value that keeps old songs sounding the same.

**A saved sound is a piece of a song:** some nodes, cables, entries and samples in the same format. Adding one copies it in with new ids and no link back.

## What was tried

[Throwaway code](evidence/experiments/song-format/) with eight of the kinds and made-up settings, in the sandbox:

- 5,000 random sessions by three people. Undo always brought back exactly what was there. Everything saved could be opened. Once every change had landed, the sound was always the same as the song.
- With 73,900 records (30 tracks, 50,000 notes): turning a knob takes 0.4 µs, moving a note 7 µs, saving 38 ms and opening 94 ms. With 8,500 records the first two take 0.4 and 4 µs. An edit doesn't slow down as the song grows.
- It found two faults in how changes land, both now in [core.md](core.md#when-changes-land).

**Not tried:** the history file and crashes, samples, entries, players, and the rules about Notes boxes and clip curves.
