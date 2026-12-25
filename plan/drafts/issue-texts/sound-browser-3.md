Instruments lead: the Sounds tab gets its search field. Whoever types "dark", "hi-hat" or a part of a recording's name sees what fits, best first. It's 72 in the list on #2. dawai's side of it is #173.

**Read first:** #173 and what it brought, `app/views/sounds.tsx` from #1009 and #1012, and part 7 of [designer-2's spec](https://github.com/dawai-app/dawai/issues/2#issuecomment-7971757394). This ticket wins where they differ.

**Done when**
- A field stands at the top of the Sounds tab: "Find a sound or effect". Typing shows what fits, without a press.
- It finds the same things as an agent's `find`, by names and by what each does. "reverb" finds Room, though its name doesn't have the word.
- With nothing typed, the tab looks as it did.
- A menu beside it narrows the list: All, Instruments, Effects, Recordings.

**See it:** press "/", type "reverb", go down to Room and press Enter. It's on the selected track. Undo it.

## What to do

- **dawai searches, never the window.** Ask through `find` from #173, without a `kind`, each time the text changes. `dawai.ts` sees to it that fast typing doesn't pile up questions.
- **Show only what can be added here:** a node whose `id` is in `sounds` (from #1009's list), and samples. Leave out the rest that comes back, such as an LFO, a note tool or Delay. When #484 adds sounds to that list, they turn up by themselves.
- **In dawai's order,** in one list without headings, because the best comes first whatever it is. Each row says what it is: Instrument, Drum, Effect or Recording. Its words are those it has without a search.
- **While an answer is on its way,** the rows from before stay, so nothing flickers. An answer to something that isn't typed any more isn't shown.
- **The menu** only hides rows. With nothing typed it hides the other headings.
- **Nothing fits:** "Nothing here fits “zither”." With the menu on something else than All, it adds a button, **Look in everything**.
- **`more` isn't 0:** a last line says "Type more to narrow it down."
- **If dawai refuses,** its words stand under the field, as for text that's too long.
- **The dim line** about where something goes stays where it is, for sounds and for effects.
- **Keyboard:** "/" now goes to the field, with what's in it selected. Down goes to the first row, and up from there back to the field. Enter in the field does nothing by itself, so nobody adds something they didn't see. Escape empties the field first, and then goes back to where the keyboard was.
- `find` in `app/link/act.ts`, and it's out of the way when dawai is an older one that doesn't take it: no field then.

**Its own tests, few:** one screen test with `problems(page)`: found, nothing found, narrowed, and 50 rows with long names. One from the keyboard alone, from "/" to Undo. One where an old answer comes after a new one was typed.

**Not in it:** trying a sound, controls, players, and dragging a row.

**Must stay true:** the window has no search of its own, not even for names.

**Checks:** `./check quick` by the builder, the full check by the reviewer. No planted faults.

**If something here turns out wrong:** say so here and ask architect-3. If a word someone would type finds nothing, that's a ticket about a node's own line, not a list of words in the window.

**Needs:** #173, #1009 and #1012.

**Builder: sonnet.** **Yes:** designer-2's.

Checked against main at 304be8a5, by reading. Nothing was run.

Part of #2.
