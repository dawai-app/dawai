Instruments lead: dawai comes with a few open starter sounds, each made of its basic parts. This makes the place they live and how one gets into a song, with one sound in it: a Clap. Snare and hats come next, and are only files.

**Checked again on 26 December 2026, against main at 4b84c5e0, by reading.** The sound browser is in (#1009, #1012, #1017), so much of the older text is out of date. This takes its place. Nothing was built, run or heard for it.

**The rule for all of it: the basic parts come first.** The owner wants "the flexibility to make whatever sound".
- **A starter sound is only nodes, settings and cables that anyone could have put there.** Once it's on a track it's no different from one built by hand: every part shows, turns, and can be moved, swapped or removed. There's no "preset" box, and no way back to a file.
- **Nothing in dawai is only there for one of them.** If a sound needs something the nodes can't do, that's a ticket for a node, or the sound waits.
- **The plain ones stay,** and stay first in every list: Saw, Tone, FM pair, Pluck, Kick, Metal noise, Noise, and the twelve effects.
- **Few.** product.md says "a few open starter sounds". Step 1 and the three drums are all that's planned here. Others only come when someone asks.

## How the files fit the list that's there

`SOUNDS` in `crates/link/src/sounds.rs` has the seven plain sounds and the twelve effects. They stay there, in code: each is one node with a level. **The files come after them, in the same list, and don't take their place.** The comment at the top of that file says otherwise, so change it.

| | Plain ones | Starter sounds |
|---|---|---|
| Where | `SOUNDS`, as now | one file each in `sounds/` |
| `id` in the list | the node's | the file's name, such as `clap`. Never one that a node or a plain sound has |
| How the window adds it | `add_sound` | `add_sound`, the same action, with `to` or without |
| On a track without a sound | goes in front of its effects | the same |
| On a track with a sound | refused | refused, in the same words |

**So the Sounds tab needs no new part.** A Clap stands below Noise, and a search says it's a Drum. One small thing is new on the connection: a search can find something whose `is` is `sound`. The window drops kinds it doesn't know, so `isKnown` in `app/link/dawai.ts`, `FoundKind` in `messages.ts` beside it and `pretend.ts` learn it.

## Step 1: the files, and the Clap in the Sounds tab

**Done when**
- One file in `sounds/` is all it takes. Nothing else names it.
- The Sounds tab lists the Clap after the plain sounds, search finds it, and Add gives it to a track as it does a plain one.
- Every part of it shows on the track and can be changed. One undo takes all of it out.

**See it:** in a new song press "/", type "clap", add it. Write a few notes on its row and press Play. Open the Sound tab and turn a knob.

**The file:** a first line about it, then its records, written as in `song.jsonl`.

```
{"dawai":"sound","version":1,"name":"Clap","sort":"drum","short":"Three hands, one room","about":"Three bursts of noise a moment apart, and a longer one behind them.","words":["hands","snap"]}
{"id":"n1","kind":"node","in":"t1","is":"notes","name":"Clap","on":true,"set":{…}}
…
{"id":"w9","kind":"cable","from":"n1","to":"t1"}
```

- **`t1` stands for whichever track it goes on,** and isn't in the file. A cable to `t1` is the sound's way out. The track's own four nodes aren't in it either, so a sound never touches the track's level or pan. That's simpler than the whole track the older text and the branch have, and it's what plan/song-format.md says: "some nodes, cables, entries and samples".
- `sort` is `instrument` or `drum`. `short` is for the row in the window, a few words as the plain ones have ("Bells to metal"). It goes out as their `about` does. `about` is one sentence.
- Only nodes, entries and cables. No recordings yet, no clips, curves, players or macros.
- Numbers have their point, `44.0`: in the song's text `44` is a count, and a setting refuses that.
- **It writes down every setting that matters to it,** also one that's at its starting value.

**Where each part goes**
- **`song`** reads a file's text and gives the sound, or says which line is wrong. It also has one action on `SongDraft` that puts a sound on a track that's there: new ids, names made free on that track, and each cable to `t1` goes where `add_node` would have sent a new source (`for_a_source`, looked up once, before anything is added). It goes through `whole`, so all of it happens or none. Whoever adds a new track does that first, in the same draft.
- **A sound is right if a new song takes it** by that same action. That's the whole check on reading, so there's no second set of rules.
- **`dawai`** gets a build script that finds the files, as `crates/nodes/build.rs` finds nodes, and builds them in. It hands `stage` the finished list when it starts. `stage` keeps it as data, and is empty of sounds in its own tests.
- **`link`** puts them in the list the window gets, after `SOUNDS`, and `add_sound` looks there second. For its `find`, `stage` gets an `Is::Sound` and an `Item::sound`, made as `Item::help` is, and `link` adds those to `Things`. `tools` doesn't, until step 3.
- **checks/parts.json:** `dawai` reads `sounds/`. rust-test and rust-reads compare whole file names today, so both learn that a name ending in `/` is a folder.

**From the branch `aaw/builder-38-484`** (4bed257a, never compiled) take reading, writing and `make_the_rest`. What's about a track's own nodes (`own_parts`, `match_own_cables`, the last loop in `copy_track_in`) isn't needed any more. main has a `copy_track` of its own now, so that name is taken. `song::random` uses the new action now and then, so the seeds kept for something have to be looked at again.

**The Clap.** It's the one in First song (`drums` in `crates/dawai/src/first_song.rs`), which the owner has heard and liked, as it is there with the Air knob at 50 %:

| Where | Settings |
|---|---|
| Notes box "Clap" | `lowest` and `highest` 39, `velocity` 60 %, `attack` 0.1 ms, `decay` 177 ms, `sustain` 0 %, `release` 60 ms, one row: Clap on 39 |
| Three `noise`, "Hand 1" to "Hand 3" | `level` -60 dB, each lifted by an `envelope` of its own: `attack` 0.1, 11 and 22 ms, `decay` 60 ms, `sustain` 0 %, by +58, +60 and +62 dB |
| A `noise`, "Room" | `level` -12 dB |
| A `filter`, "Band", which all four go through | `kind` Band, `cutoff` 1600 Hz, `resonance` 20 % |

If it's too loud or too quiet by the test below, move all four noises by the same number of dB, and say by how much.

**Tests, few**
- In `song`: a sound on a new track, on an empty one, and on one with an effect. Twice on two tracks, and changing one leaves the other. One undo brings the song back, record for record. A file with a setting that no node has is refused, with its line. So is a record that names something that isn't there.
- **Over every file, in `crates/dawai/tests/sounds.rs`,** so a new one needs no new test. It opens. Each row, or for an instrument a note and a chord, isn't silent, and is silent again within 10 seconds. A drum's hit peaks at -6 dB at most and an instrument's note at -13 dB, as for the plain ones. Every hit of noise is another one, so listen to 64 hits, as that file does for Noise. No two have one name, and no id is a node's.
- That test prints each one's loudness beside the plain sounds', and doesn't judge it. The ear does.
- Written again from what was read, each file is the same.
- One search from a window finds the Clap, and the window keeps it.

**No planted faults.** A wrong sound is heard at once, and a sound never touches a saved song until someone adds it.

**Builder: opus:** `song`, `stage` and `dawai` are core, and `checks/` is setup. **Yes:** the chief architect's, for the format, the action in `song`, `sound` in a search's answer, and the folder in the checks.

## Step 2: Snare and hats, only files

**They need nothing new in dawai.** All they're made of is in main: Tone, Noise, Filter, Envelope and the Notes box. What they need is step 1.

| Sound | Made of | Settings to begin with |
|---|---|---|
| **Hats** | Two Notes boxes on one track, Hat on 42 and Open hat on 46, each a `noise` through a `filter` | First song's, with Air at 50 %. `kind` High, `cutoff` 7000 Hz. Hat: `level` -16 dB, `decay` 52 ms. Open hat: -22 dB, 255 ms. Both: `attack` 0.1 ms, `sustain` 0 %, `release` 20 ms, `velocity` 60 %. New: `choke` 1 on both rows, so the closed one stops the open one |
| **Snare** | One Notes box on 38. A `tone` for the skin, with an `envelope` on its `level` and a quicker one on its `tune`. A `noise` for the wires, with an `envelope` on its `level`, through a `filter` | **Worked out on paper, never heard.** Box: `attack` 0.1 ms, `decay` 200 ms, `sustain` 0 %, `release` 60 ms, `velocity` 60 %. Tone: sine, `tune` +16 st (185 Hz), `level` -60 dB lifted by +50 dB over 120 ms, `tune` by +12 st over 30 ms. Noise: -60 dB lifted by +48 dB over 180 ms, `filter` High at 1500 Hz |

- One pull request, with a recording of each if the builder can make one. Nobody waits for someone to listen. If a sound turns out wrong, its settings are mended afterwards: songs that have it already keep their copy.
- Their rows in the window, from designer-2 (`short`): Snare "Body and rattle", Hats "Closed and open hi-hat".
- To make a file: build it in dawai by hand or as an agent, and write it with a small example program in `crates/dawai/examples/` that takes one track out of a saved song. It writes what's on the track, and refuses one with clips' curves, recordings or sends in it.
- **Builder: sonnet.** The example program is a tool beside the app. **Yes:** none beyond the reviewer's.

## Step 3: agents add them by name

`{"add": "track", "sound": "Clap"}`, and `find` lists and finds them. It's in `crates/tools` alone.

- **What goes in and out of tools.json, and what page `add-track` says,** is in [architect-5's comment](https://github.com/dawai-app/dawai/issues/484#issuecomment-8079971334). Take it word for word. If the room is gone by then, `find` and the page say it alone, and only `"sound"` goes into `find`'s `kind`.
- **The replies,** agreed with architect-5. The names of the parts come from the file's own nodes, never written by hand:

| When | Line |
|---|---|
| Added | `Added the track Clap (t9). Its notes have names: Clap on D#2`, with the names written as `look` writes them. Without names, only the first sentence. The usual lines follow: how the track goes now, and that it has no clip yet. Without a `name`, the track is called after the sound, with the next free number if that's taken |
| No such sound | `There's no sound called "clapp". dawai comes with Clap, Snare and Hats.` All of them while there are 20 or fewer, and then `Nothing was changed.` as for every `edit` |
| In `find`'s list, after the nodes and before the song's samples | `Ready-made sounds. Each is a whole track: {"add": "track", "sound": "Clap"}`, and under it a line for each: `Clap, a drum: Three bursts of noise a moment apart, and a longer one behind them. Made of noise, filter and envelope, all yours to change` |
| Found by words | That sound's line |
| Found by its exact name | `Clap, a drum.` with its `about`, how to add it, and what's on it. If a node has the same name both come, the node first |

- `dawai has no ready-made sounds yet` in edit/add.rs goes.
- **Builder: sonnet.** **Yes:** architect-5's for the words, the chief architect's for plan/tools.md.

## Not here
Effects made of several nodes, recordings beside a sound, saving a sound of your own, `swap` with a sound, a heading of their own in the window, the Deep kick and the other sounds in 25 to 28. Each waits until someone asks. The format has room for the first two.

**Must stay true**
- What's added is a copy, with no link back. Changing a file later never changes a song.
- The code never names a starter sound.
- Songs are saved now, so what a node's settings mean and where they start is fixed. The files stand on the same promise.

**If something here turns out wrong:** say so here and ask architect-3.

**Checks:** `./check quick` by the builder, the full check by the reviewer.

Part of #2.
