Instruments lead: a person adds a macro and connects it to a knob, without an agent. It's 75 in the list on #2, and the last of three for connecting by hand (#1005).

**Read first:** "Connecting always works the same way" in part 1, and part 6, of [designer-2's spec](https://github.com/dawai-app/dawai/issues/2#issuecomment-7971757394). This ticket wins where they differ. Then the ticket before this one (74) and what it brought, `PickBar` and `PickIn` in `app/look`, and `control` in `crates/tools/src/edit/connect.rs`.

**Done when**
- **+ Macro** adds one, with its name ready to type.
- **+ Move something else…** in a macro's list starts picking: what it can move is outlined, and pressing one connects it.
- A knob's or a level's own menu has **Move this with…**, with each macro and **A new macro**.
- Each is one undo, and nothing gets suddenly loud.

**See it:** add a macro, call it Dirt, and pick the bass's filter cutoff. Turn Dirt and hear it. Undo until Dirt is gone.

## What to do

- **+ Macro** makes a node in the song: `{ "make": { "kind": "node", "in": "song", "is": "macro", "name": "Macro 1", "on": true } }`, with the next free number. The name typed next goes in the same group, as for a new track, so one undo takes back both. It says "Moves nothing yet".
- **While picking,** `PickBar` says "Pick what Energy should move", with **Stop** (Escape). It stays when the view, the tab or the track changes, and ends after one pick. With Shift held it goes on.
- **What can be picked:** the knobs in the Sound tab and in a box's full panel, and the other macros. In the Sound view a box can be picked, and a short menu asks which of its settings. A setting without an `amount` (from the ticket before) stays faded: "This can be set, but not moved."
- **A level or a pan** is connected from its own menu, not by picking.
- **What it asks of dawai:** `{ "make": { "kind": "cable", "from": the macro, "to": the box, "into": the setting, "amount": … } }`.
- **How far to begin with:** a quarter of the way to the setting's highest amount, but **never more than +6 dB for a level or anything in dB**. With what's moved by times, ×2 at most.
- **Afterwards** the macro's list opens at the new row, with the keyboard on its amount. The notice: "Energy moves Bass: Filter cutoff. **Undo**"
- **If it moves that already,** nothing new is made: the list opens at that row.
- **A loop,** such as a macro that would move itself through another: dawai refuses it and says which way it goes. That stands in the `PickBar`, and picking goes on.
- **The box, the macro or the track goes while someone picks:** what's gone can't be picked, and if it was the macro, picking ends and the notice says so.
- While picking, no press turns, opens or launches anything.

**Its own tests, few:** one that adds, names, connects and undoes from the keyboard alone. One screen test with `problems(page)`: picking in the Sound tab, in the Sound view, in a full panel, refused, and with no tracks. In `app/link`: how far each unit begins, with a level at +6 dB.

**Not in it:** connecting an LFO or an Envelope, adding those, and dragging cables. They come with the patch editor (33 and 34).

**Must stay true:** a new connection never adds more than 6 dB to a level. The window never decides what makes a loop.

**Checks:** `./check quick` by the builder, the full check by the reviewer. No planted faults.

**If something here turns out wrong:** say so here and ask architect-3.

**Needs:** the ticket before this one.

**Builder: sonnet.** Nothing new goes over the connection. **Yes:** designer-2's, and the chief designer's if a shared control in `look/` changes.

Checked against main at 304be8a5, by reading. Nothing was run.

Part of #1005 and #2.
