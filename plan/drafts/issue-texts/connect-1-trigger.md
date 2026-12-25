Instruments lead: a person can choose what a Compressor or a Gate listens to, so that a bass dips under the kick. Today only an agent can. It's 73 in the list on #2, and the first of three for connecting by hand (#1005).

**Read first:** "Choosing a trigger" and "Node panels" (parts 3 and 4) in [designer-2's spec](https://github.com/dawai-app/dawai/issues/2#issuecomment-7971757394). This ticket wins where they differ. Then `#sound` in `app/link/shown.ts`, `app/views/tabs/sound.tsx`, the cables in `app/views/views.tsx`, and `trigger` in `crates/tools/src/edit/connect.rs`, which does the same for agents.

**Done when**
- Every box that can listen to something has a small box under it, "Listens to [Kick ▾]", in the Sound tab. Each has its own, and a menu that changes only that one.
- One that listens to nothing else says "Its own sound", so it can be found.
- A change is heard at once, and is one undo.

**See it:** on First song, set the bass's compressor to "Its own sound" and hear the pumping stop. Set it back to the kick, and undo both.

## What to do

- **Which boxes:** every node whose `inputs` in the list of nodes has `trigger`: today Compressor, Gate, Follow and Random. One that takes no sound of its own, as the last two, says "Nothing" in place of "Its own sound".
- **The model has one trigger for a track today** (`trigger` and `listens` on `Track`). It becomes one for each box: what it listens to, by id and in words, and its tap. The Sound view, the Clips strip and the Sound tab then draw all of them.
- **The menu's choices, in this order:** its own sound, every other track, and for a track with several Notes boxes also each of those, "Drums: Kick". The boxes of its own track are there too if it has several. Its own whole track isn't.
- **What it asks of dawai:** one edit that removes this box's trigger cable, if there is one, and makes the new one: `{ "make": { "kind": "cable", "from": …, "tap": "raw", "to": the box, "into": "trigger" } }`. `tap` is only there when `from` is a track. If it was a track before too, it keeps the tap it had.
- **If two things trigger it,** which an agent can do, the menu says "Kick and Snare". Choosing one puts it in place of both.
- **A choice that would make a loop** isn't greyed in this ticket. dawai refuses it and says which way the loop goes. That stands beside the box, and the menu goes back to what it was.
- **In the box's full panel** the same menu, and under it, when it listens to a track: **Even when it's muted** (`raw`, the start) or **After its level** (`after`). If an agent chose `before`, a third choice shows it: **Before its level**. If the track is muted and it's still heard here, a line says so: "Kick is muted, but this still hears it."
- **From the Clips strip,** pressing "Listens to Kick" opens the Sound tab as it does today, with the keyboard on that menu.
- **If the track it listens to is deleted,** the notice about that names it already. The menu then says "Its own sound".

**Its own tests, few:** in `app/link`: two compressors on one track that listen to different things, and changing one leaves the other. One screen test with `problems(page)`: listening to nothing, to a track, to one of its Notes boxes, refused, and two on one track.

**Not in it:** greyed choices, and the Reading "Turning down 6 dB", which comes with the automatic panel (31).

**Must stay true:** the window never decides what makes a loop. A muted track still triggers, unless it's "After its level".

**Checks:** `./check quick` by the builder, the full check by the reviewer. No planted faults.

**If something here turns out wrong:** say so here and ask architect-3.

**Needs:** nothing that isn't in main. #1011 works in `sound.tsx` too, so it's easier after that one.

**Builder: sonnet.** Nothing changes in dawai itself, and nothing new goes over the connection. **Yes:** designer-2's.

Checked against main at 304be8a5, by reading. Nothing was run.

Part of #1005 and #2.
