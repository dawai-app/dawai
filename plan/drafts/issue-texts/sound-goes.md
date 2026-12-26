Instruments lead: a person chooses where a module's sound goes: into another module, past one, or into a knob, for FM and ring modulation. It's the third piece of building a sound from basic parts by hand, and the one that makes any patch possible.

**Read first:** `connect` and `disconnect` in `crates/tools/src/edit/connect.rs` with `into_sound` in `ends.rs` beside it, which do the same for agents. "Connections" in plan/tools.md. Then `app/views/connecting.tsx`, `app/views/tabs/sound.tsx`, and `#sound`, `#along` and `#loose` in `app/link/shown.ts`.

**Today:** dawai joins a new module up by itself, and only Move earlier and Move later change that. The song can hold any patch, and agents make them.

**Done when**
- A box's panel says where its sound goes, and each way can be changed or removed.
- **+ Send it to…** picks another box, the way out, or a knob that a sound can move.
- Every sound cable is drawn, also when two leave one box or two go into one.
- Each is one undo.

**See it:** in a Notes box with two Tones, open the second and choose **+ Send it to…**, then press the first one's Phase. Remove its way to the mixer. That's FM, built by hand. Then add a Multiply after the first Tone, and send the second to its Amount: ring modulation.

## The list, in the panel of every box that gives sound

```
Its sound goes to
  Filter                       Change…  Remove
  Tone phase   up to +200 %    Change…  Remove
  + Send it to…
```

- One row for each cable: a box by its name, "Out of Voice" for the way out of its Notes box, "The mixer" for the end of the track, or a knob with how far. That last row is a control's own (the `Amount` from the ticket before).
- Sends to other tracks aren't here: they stand at the end of the track's row in Sound.
- **Change…** picks another place for that way. It takes the old cable out and puts the new one in as one edit, so nothing is silent or doubled in between.
- **With no row** it says "Nowhere, so it can't be heard."
- "Send it to…" is in the box's menu too.

## Picking

- The `PickBar` says "Pick where Tone's sound should go".
- **Boxes that can be picked:** those in the same Notes box that take sound, and that Notes box itself for its way out. For a box outside every Notes box: those on the track that take sound, other than what's in a Notes box, and the Mixer.
- **Knobs that can be picked:** those marked `fast` on boxes in the same place. The others stay faded: "Only an LFO or envelope can move this."
- A press on a box sends the sound into it, and asks for no setting. A press on a knob moves that knob.
- What it goes to already opens that row, and makes nothing new.

## What it asks of dawai

Nothing new goes over the connection: these are plain cables, as agents make them.
- Into a box: `{ make: { kind: "cable", from, to, into } }`. `into` is the first of the `inputs` of what it goes to. For the end of a track, `to` is that track's own `mute`.
- Into a knob: the same with `into` the setting, and `amount` from `firstAmount`, as for a control.
- Remove is `{ remove: <the cable> }`.
- **dawai refuses a circle** that doesn't go through a Delay, and says which way it goes. That stands in the `PickBar`, and picking goes on.

## In the patch

- Each box keeps the place it has. `after` gives only one cable into a box, so a new field has the others, and they run along the top as those with `by` do now.
- **A sound that moves a knob** is drawn as a control's cable, not as sound, and doesn't count as sound going into that box. Look at `source` in `#sound` and at `#loose` for that: they look at any cable today.
- A box that only moves a knob isn't "Not connected".

**Loudness:** a second way to the same place adds to the first. The notice says so, as a copy's does: "Tone goes to Drive as well, so it may be louder. **Undo**". A sound into a level begins at +6 dB at most.

**Its own tests, few**
- In `app/link`: a box with two ways out, one with two ways in, a sound into a knob, and none at all. The right cables and the right words for each.
- In `crates/dawai/tests/`, through a window's connection: the FM above comes out different from the plain Tone, and one undo for each step brings the song back.
- One screen test with `problems(page)`, from the keyboard alone: send to a box, to a knob, Change, Remove, and a circle that's refused.

**Not in it:** dragging cables, places that stay where you put them, sound from another track, and moving a box into or out of a Notes box.

**Must stay true:** only dawai decides what makes a circle. Sound never leaves a Notes box except by its way out.

**Checks:** `./check quick` by the builder, the full check through the queue. No planted faults.

**If something here turns out wrong:** say so here and ask architect-3.

**Needs:** the ticket before this one, for the list and its amounts.

**Builder: sonnet.** **Yes:** designer-2's, and the chief designer's if a shared control in `look/` changes.

Checked against main at acc5c4b8, by reading. Nothing was run.

Part of #2.
