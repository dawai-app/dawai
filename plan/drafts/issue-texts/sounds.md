**Draft of 24, from reading only. Not an issue yet: #102's second step isn't in main.**

---

Instruments lead: dawai comes with sounds that anyone can add by name. This makes the place they live and the way they're added, with one sound in it: the Deep kick. Tickets 25 to 28 then only add files.

**Done when**
- A sound is one file in `sounds/`, and adding one there is all it takes: nothing else names it.
- `{"add": "track", "sound": "Deep kick"}` adds a track that plays it. `name` can be left out: it's then called after the sound, with the next free number if that's taken.
- `{"add": "node", "is": "Dub echo", "to": "chords"}` adds an effect made of several nodes, where one node would go.
- What's added is a copy, with new ids and no link back. Changing a sound later never changes a song.
- One undo takes it all out again.

**The file.** A first line about it, then the records of one track, written as in `song.jsonl`:

```
{"dawai":"sound","version":1,"name":"Deep kick","sort":"drum","words":["kick","sub","808","low","long"],"about":"A low kick that rings for three seconds."}
{"id":"t1","kind":"track", ...}
{"id":"n5","kind":"node","in":"t1","is":"notes","name":"Kick drum","on":true,"set":{...}}
```

- `sort` is instrument, drum or effect. `find` (#43) shows it.
- It's always one whole track with its own four nodes, also for an effect. So the song's own rules can check every file, and there's one way to read them. An effect is what lies between that track's `in` and its `mute`: one way in, one way out, and nothing else on the track. The track's own four nodes are at their starting values, because an effect's file can't bring those along.
- No clips, curves, players or macros. Colour and order are the song's to choose.

**The first sound: Deep kick, "subby"**

| Where | Settings |
|---|---|
| The Notes box, "Kick drum" | `until` The end, `play` Mono, `velocity` 60 %, `lowest` and `highest` C2, one row: Kick on C2 |
| `kick` in it, "Kick" | `tune` 44 Hz, `punch` 24 st, `tail` 3000 ms (3 s), `level` where it starts, -6 dB |

`until` The end, because a short note would cut it off. `play` Mono, so hits don't pile up. Only C2 plays it, because 25 puts a Rim beside it in a box of its own.

**In three steps, each a pull request of its own**
1. The files, adding one as a track, the checks, and the Deep kick.
2. Effects made of several nodes. A test's own effect is enough until 28 brings real ones.
3. Recordings beside a sound. Each has a line that says where it came from and that we may ship it, and it's copied into the song's `samples/`. Nothing before 25's Dusty kit needs this.

**Rough approach**
- **No new crate.** The chief architect said yes to this split on 23 December 2026, from the draft:
  - `song` reads a piece of a song from text and copies it in. The reader in saving/text.rs already reads a record and refuses a node or setting that isn't there. It takes JSON, which the others may not use, so `song` gets one function that takes a whole file's text and gives its first line and its records. A sound someone saves themselves is read the same way later.
  - `dawai` finds the files in its build script, as `crates/nodes/build.rs` finds nodes, and builds them into the program. Then none can be missing when it runs, and a changed sound rebuilds and tests only `dawai`. It hands `stage` the finished list when it starts.
  - `stage` keeps that list, beside its `find`, for agents, the window and the search. It's data: `stage` opens no file. The tests of `stage` and `tools` have a small list of their own, so they don't fail when a sound changes.
- In checks/parts.json, `dawai` reads `sounds/`. The check rust-test compares whole file names, so it can't take a folder yet. That's a small change to it, and has the chief architect's yes.
- Recordings may be too big to build in. Ask the chief architect in step 3.
- Copying in is an action of `SongDraft`, beside `add_track` and `add_node`: it makes the track with `add_track`, matches the file's own four nodes to the new ones by `own`, and makes the rest with new ids. An effect's first and last node are joined as `add_node` joins one. Copying a track or a node inside a song (`copy` in plan/tools.md) needs the same thing later, so write it for any set of records. One that names something outside the set is refused. It's one ordinary change, and `song::random` uses it from the start.
- In `tools`, `track` in edit/add.rs refuses `sound` today with "dawai has no ready-made sounds yet". That goes. `kind_of` there looks at the nodes first, and then at these effects.
- A small example program that takes one track out of a saved song and writes it as a sound, so 25 to 28 can be made by ear and not typed.

**What it says.** architect-5 has said yes to these words. A refusal ends in `Nothing was changed.`, as for every `edit`.

| When | Line |
|---|---|
| Added as a track | `Added the track Deep kick (t9). Its notes have names: Kick on C2`, with the names written as `look` writes them. Without names, only the first sentence. The usual line follows: `Deep kick has no clip yet, so nothing plays on it` |
| Added as an effect | `Added Dub echo to Chords: Echo (n40), Filter (n41) and Drive (n42)`, in the order the sound goes through |
| Refused: no such sound | `There's no sound called "deep kik". dawai comes with Deep kick and Warm chords.` Only whole tracks, and all of them while there are 20 or fewer |
| Refused: no such node or effect | As now, with the ready-made effects after dawai's own: `... limiter, stutter, Dub echo.` |
| Refused: an effect added as a track | `Dub echo is an effect. Add it to a track: {"add": "node", "is": "Dub echo", "to": "chords"}`, with a track of this song in the example |
| Refused: a sound added as a node | `Deep kick is a whole track. Use {"add": "track", "sound": "Deep kick"}` |
| Refused: an effect with `set` or `name` | `Dub echo is several nodes, so it takes no "set" here. Add it, then set them by the names in the reply.` For `name`: `... so it takes no "name". Each of them has one.` |

In `edit`'s description, under the line for a track: `{"add": "track", "sound": "Deep kick"}  a ready-made one, with its sound. A name that isn't there lists them all`. Once `find` lists them (#43), its end becomes `find lists them`. With step 2, and not before, under the line for a node: `"is" can also be a ready-made effect, such as "Dub echo"`. Send architect-5 a real reply once there is one.

**Checks that go over every file, so a new sound is checked without a new test**
- It opens, and the song it's put in is valid.
- It plays. A drum is given each of its rows, four hits a beat apart. An instrument is given a note and a chord. An effect is given a short tune.
- It isn't silent, nothing goes over 0 dB, and it's silent again within 10 seconds of the last note.
- **It's about as loud as the others.** Measured with `measure`: for an instrument its loudness, for a drum its peak, because a low kick measures quiet and doesn't sound it. **Nobody fixes how close they must be before the first five sounds are there.** Until then the check only prints both numbers for each sound. The lead settles it with those five.
- An effect's file has one way in after `in`, one way out before `mute`, nothing else on the track, and the track's own four nodes at their starting values. The message names the file and the line. Otherwise something in it would be lost without a word.
- No two sounds have the same name, and no effect has a node's name.
- From step 3: no recording lacks its line.

They need the engine, so they go in `crates/dawai/tests/`.

**Its own tests**
- Added twice: two tracks, "Deep kick" and "Deep kick 2", and changing one leaves the other.
- Added and undone: the song is as it was, record for record.
- The Deep kick with a note of a 16th still rings at 2 seconds. A second hit cuts the first without a click.
- An effect of two nodes added last, and with `after`: sound goes through both, in order.
- A file with a setting that no node has stops the check, and the message names the file and the line.

**Must stay true**
- Once dawai can save, a node's starting values and what its settings mean are fixed, and the sounds stand on the same promise. So their check never needs an exception.
- The code never names a sound, except in the Deep kick's own test.
- When a node changes a setting's id or its starting value before dawai can save songs (#326), the check fails for a sound that no longer opens. One that only sounds different isn't noticed, so a file writes down every setting that matters to it, also where it's the starting value.

**Not here:** `swap` with a sound, saving a sound of your own, the browser in the window, and the other sounds.

**Checks that prove it:** the ones above, and through real MCP: add the Deep kick, write a clip on C2, hear it, undo.

**Yes needed:** the chief architect, on each pull request. They've agreed the plan. architect-5 has agreed the words: ask them if one changes.

**Needs:** #102's second step in main. Step 3 also needs #189. `find` (#43) can come before or after.

Read against main at 647d6ab and #102's branch `builder-37/edit-nodes` at 4400ce4. Nothing was built or run, and nobody has listened to these settings as a sound of dawai's.

Part of #2.
