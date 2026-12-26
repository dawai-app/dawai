Instruments lead: a person sees everything an LFO, envelope or other control moves, changes how far, and takes a connection away. It's the second piece of building a sound from basic parts by hand, after the one that adds any module.

**Read first:** `app/views/moves.tsx`, `app/views/connecting.tsx`, `app/views/tabs/sound.tsx`, `#sound` and `#link` in `app/link/shown.ts`, and `app/link/macros.ts`. A macro has all of this already. This gives it to the controls on a track.

**Today:** a control can be connected to one thing, and the amount stays where it began. After that its menu has no "Connect to…" any more. The patch draws only its first cable. One that only moves another control, or its track's level or pan, isn't shown at all (#1322).

**Done when**
- A control's panel lists all it moves, each with how far and **Remove**, and **+ Move something else…** starts picking.
- "Connect to…" is in a control's menu however much it moves.
- Every control on a track is shown, and has a cable to each box it moves.
- A knob's own menu can take off or open what moves it.

**See it:** add an Envelope and connect it to a filter's Cutoff. Open the envelope, drag how far to two octaves and hear it. Connect it to the Tone's Level as well. Both stand in the list. Remove one, and undo.

## What to do

- **One list for both.** `Moves` in `moves.tsx` takes what it needs of a macro (`id`, `name`, `links`), and a control has those too. In a control's panel it stands under the knobs, without the macro's heading and Delete. "Moved by" stays: it lists macros and controls that move this one.
- **Its links** come from `#link`, which already words any cable. Since the box is on the same track, leave the track's name out: "Filter cutoff", and for the track's own "Level" or "Pan".
- **How far** is the same `Amount`, and so is typing it. `setAmount` and `unlink` in `macros.ts` work for any cable already.
- **After picking for a control,** its panel opens at the new row, with the keyboard on the amount, as a macro's list does.
- **What a control can pick** (`reaches` in `connecting.tsx`): also the other controls on its track, now that they show. Itself never.
- **In the patch:** `Control.moves` stays the first box it moves, and it stands under that one. A new field has the others, and each box gets one cable from it, however many of its settings are moved.
- **One that moves no box** stands at the end of the row, where one that moves nothing stands. Its state says what it does move: "Moves LFO depth", "Moves the level", or "Moves 3 things".
- **A knob that's moved** gets **What moves this** in its menu, with a row for each: a macro opens its list at that row, and a control its panel.

**Its own tests, few**
- In `app/link`: a control with cables to two boxes, to another control and to the track's level is shown once, with four rows in the right words.
- One screen test with `problems(page)`: connect a second thing, type an amount, remove one, undo, all from the keyboard. Also one that an agent removes while its panel is open.

**Not in it:** where a box's sound goes, sounds that move a setting (the next piece), dragging cables, and drawing an envelope's shape.

**Must stay true:** nothing new goes over the connection. A new connection adds 6 dB at most to a level. The list never works out what makes a loop: dawai refuses that, and the words stand where they do for a macro.

**Checks:** `./check quick` by the builder, the full check through the queue. No planted faults.

**If something here turns out wrong:** say so here and ask architect-3.

**Needs:** nothing that isn't in main. It changes the same screen files as the ticket that adds any module, so it's easier after that one.

**Builder: sonnet.** **Yes:** designer-2's, and the chief designer's if a shared control in `look/` changes.

Checked against main at acc5c4b8, by reading. Nothing was run.

Its pull request also closes #1322. Part of #2.
