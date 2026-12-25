Instruments lead: in the window, the only thing a person can do to a box in a track's sound is switch it off and on. This adds remove, duplicate, and moving an effect earlier or later. It's the first piece of #1005 (68 in the list on #2). Connecting is a later one.

**Read first:** `boxMenu` in `app/views/soundrow.tsx`, `box` in `app/link/act.ts`, `app/link/tracks.ts`, `crates/link/src/actions.rs`, `take_out` and `move_node` in `crates/song/src/actions/joining.rs`, `copy_node` in `copy.rs` beside it, app/AGENTS.md and checks/AGENTS.md.

**Done when**
- A box's menu can remove it, duplicate it, and move an effect earlier or later. The sound stays joined up each time.
- The same menu is there on the boxes in the Sound tab, which have none today.
- Each is one undo.

**See it:** on First song, move an effect later, duplicate it, remove the copy, and undo three times. The track sounds as it did at first.

The song can do all three already. Only the window has no way to ask. One pull request, or two if the builder prefers: dawai's half first.

## 1. dawai's half: three actions in `crates/link/src/actions.rs`

```
{ do: "take_out"; id: Ref }                       // the sound on either side is joined up
{ do: "copy_node"; as?: MadeUp; id: Ref }         // right after it, or beside it if it makes sound by itself
{ do: "move_node"; id: Ref; after: Ref }          // both on the same track, or in the same box
```

- Each calls the song's own function of that name. Nothing in `song` changes.
- **`copy_node`:** the place is `Place::After` the node itself for an effect, and `Place::In` what it's in for a source. The copy's name is `free_name` of the first one's: "Echo 2".
- **A plain `remove` isn't enough for a box.** It takes the cables along and joins nothing, so everything before it falls silent. That's why `take_out` is there.
- Refusals come from the song as they are. One of the track's own four nodes can't be moved or copied: the song says so. For `take_out` it has to be said here: "Every track keeps its level", as agents are told in `crates/tools/src/edit/remove.rs`.

## 2. The window's half

- **`act.box`** gets `"remove"`, `"duplicate"`, `"earlier"` and `"later"`. The first two come out of `NOT_YET`. "Turn into a sample…" stays off.
- **The menu,** in this order: Open, Rename, Switch off, Duplicate, Move earlier, Move later, Turn into a sample…, Remove. The same function makes it for the Sound view and the Sound tab. Export it; don't write it twice.
- **Move later** asks `move_node` with this box and `after` the next effect. **Move earlier** asks it with the effect before this one, and `after` this one. So the two always change places.
- **Only effects show the two,** without keys. The first has Move earlier off, "It's first already.", and the last has Move later off, "It's last already." In a Notes box an effect moves among the effects in there, and never across its edge. The track's level counts as an edge too. One that isn't joined up shows neither.
- **Duplicate is off for controls,** such as an Envelope or an LFO: "A copy would move nothing yet."
- **Notices, each with Undo:** "Removed Filter." For a Notes box: "Removed Notes and the 4 boxes in it." "Duplicated Echo as Echo 2." For an instrument: "Copied Saw. Both play, so it's louder." If another track lost its trigger or a control now moves nothing, it says that too: `lost_trigger` and `move_nothing` are in the answer. Moving gives no notice, because it shows.
- **The keyboard** goes to the box before the one that was removed, to the copy after Duplicate, and stays on the box that was moved.
- **Keys:** ⌫ and ⌘D work on a box as soon as its menu has them (`useMenu` sees to that). Held down, ⌫ may only remove one box, not one after another.
- An agent can remove the box while its menu is open. dawai then refuses, and the window says so as for other changes.

**Its own tests, few**
- In `link`: each action, once on a track and once inside a Notes box, and that undo brings the song back as it was. Removing the middle one of three effects leaves the outer two joined.
- One screen test: the menu's four from the keyboard, on a first, a middle and a last effect, with `problems(page)`. An example for each action in `crates/link/messages/`.

**Must stay true**
- A track keeps its own four nodes.
- The window never works out cables. dawai does.
- Taking away a box that made a sound quieter can make it louder, and so does a second instrument. That's what was asked for, and the final mix has its limiter. Nothing else may get louder.

**Checks:** `./check quick` by the builder, the full check by the reviewer. No planted faults, and no long random runs.

**If something here turns out wrong:** say so here and ask architect-3.

**Needs:** nothing that isn't in main. It changes `actions.rs`, `messages.ts` and `act.ts`, and so does #1009. So it comes after that one, best with the same builder.

**Builder: sonnet.** `link` and the app aren't core. **Yeses:** the chief architect's for the three actions, designer-2's for the menu and the notices.

Checked against main at 304be8a5, by reading. Nothing was run.

Part of #1005 and #2.
