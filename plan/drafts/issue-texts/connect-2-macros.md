Instruments lead: a person sees what a macro moves, changes how far, takes one away, and can delete the macro. It's 74 in the list on #2, and the second of three for connecting by hand (#1005). It comes before connecting itself, so that nobody can make a connection they can't change.

**Read first:** "Macros strip" (part 6) and "How far" in part 1 of [designer-2's spec](https://github.com/dawai-app/dawai/issues/2#issuecomment-7971757394). This ticket wins where they differ. Then `Macros` in `app/views/frame.tsx`, `#macros` in `app/link/shown.ts`, `app/link/units.ts`, `Amount` and `Popover` in `app/look`, and `amount` in `crates/translator/src/nodes.rs`.

**Done when**
- Under each macro stands a quiet button, "Moves 4 things". It opens a list of them, each with how far it's moved.
- Each amount can be dragged or typed, and each connection removed.
- A macro can be deleted, and undo brings back all it moved.

**See it:** on First song, open what Energy moves. Turn Energy to 100 %, change one amount and hear it. Remove one. Delete Energy, and undo until it's as it was.

## dawai's half: one field

The window has to know how far each setting can be moved. `song` knows: `amount` of a `Setting`. So each setting in the list of nodes gets `amount?: { low: number; high: number }`, and none if nothing can move it. It's in `settings` in `crates/link/src/messages.rs`, `SettingInfo` in `app/link/messages.ts`, and `dawai-nodes.json`. An older window leaves it alone.

## The window's half

- **`Macro` in the model** gets a list of its connections: the cable's id, what it moves in words, the amount as a value from 0 to 1, and in words. It's made from the macro's cables, so it also has what `moves` leaves out today, such as a track's own level.
- **In words:** "Hats: Filter cutoff", or a macro's name. A box that's called the same as another on its track goes by the name it has in the Sound tab.
- **An amount reads** "up to +12 semitones", "up to +6 dB", "up to +20 %", "up to ×2" or "up to +3", by the setting's unit. Hz is moved by semitones. What's moved by times is even on both sides of ×1. Reading what's typed goes the same ways as `read_amount` in `crates/kit/src/describe/units.rs`, beside `written` and `read` in `units.ts`. What can't be read says why.
- **Dragging an amount is one edit,** `{ "set": the cable, "field": "amount", "now": … }`, made when it's let go. Until then only the number moves. Hearing it while it moves is #304.
- **Remove** takes the cable: `{ "remove": … }`. No notice: the row goes, and the keyboard goes to the next one. "Undo" is where it always is.
- **"Moved by"** below that lists what moves this macro, with the same amounts, or "Nothing".
- **Delete,** in the list's heading and in the knob's menu: "Deleted Energy. It moved 4 things. **Undo**". The keyboard goes to the next macro.
- **Someone else changes it while it's open:** the rows follow. If the macro is gone, the list closes and the notice says who removed it.
- An amount that isn't allowed is refused by dawai, and its words stand under the row.

**Its own tests, few**
- In `link`: the list has an `amount` for every setting that can be moved, and none for a choice or a switch.
- In `app/link`: each unit's words and back again, and typing past the end.
- One screen test with `problems(page)`: moves nothing, one thing, 30 things, another macro, and one that's being dragged while an agent removes it.

**Not in it:** "+ Macro" and "+ Move something else…". They come with connecting, the next ticket.

**Must stay true:** after a deleted macro is brought back, every amount is as it was.

**Checks:** `./check quick` by the builder, the full check by the reviewer. No planted faults.

**If something here turns out wrong:** say so here and ask architect-3.

**Needs:** nothing that isn't in main.

**Builder: sonnet.** **Yeses:** the chief architect's for the new field, designer-2's for the list.

Checked against main at 304be8a5, by reading. Nothing was run.

Part of #1005 and #2.
