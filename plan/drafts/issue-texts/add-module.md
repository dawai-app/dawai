Instruments lead: a person adds any of dawai's basic modules to a track's sound, in the Sound tab: a second oscillator, noise, a filter, an envelope, an LFO. It's the first piece of building a sound from basic parts by hand.

**Read first:** `add_node` and `spot` in `crates/song/src/actions/joining.rs`, "How nodes are joined" in plan/tools.md, `crates/link/src/sounds.rs`, `app/views/tabs/sound.tsx`, `app/views/connecting.tsx` and `app/views/sounds.tsx`. Then "+ Add" in part 2 of [designer-2's spec](https://github.com/dawai-app/dawai/issues/2#issuecomment-7971757394). This ticket wins where they differ.

**What's there already:** the core adds a node anywhere and joins it up, and agents use that. The Sound tab shows a control that moves nothing, with "Connect to…" in its menu. The window only lacks a way to ask for one.

**Done when**
- The Sound tab has **+ Add**. It lists every module, and one press adds one.
- It can go in a Notes box, beside or after what's there, or on the whole track.
- After an envelope, an LFO or another control, picking what it moves starts by itself.
- One undo takes a module out again. Nothing gets suddenly loud.

**See it:** add a Saw from the Sounds tab and write a few notes. In the Sound tab, add a Tone, a Noise and a Filter to its Notes box. Add an Envelope and press the filter's Cutoff. Add an LFO and press Cutoff again. That's a synth built by hand.

## The window's half

**+ Add** stands at the top of the patch. It opens a panel under it (`PanelUnder`):

```
[ Find a module            ]
Goes in  [Voice ▾]
Makes sound      Saw · Tone · FM pair · Pluck · Kick · Metal noise · Noise
Changes sound    After Filter
                 Filter · Drive · Multiply · Delay · Level · …
Moves settings   Envelope · LFO · Free LFO · Touch · Follow · Random
```

- Rows are made as those in the Sounds tab are, each with **Add**. In a group they stand in the order of the list dawai sends.
- **Goes in** has each Notes box on the track by its name, and "The whole track". It starts at the Notes box of the chosen box. If the chosen box is outside one, it starts at the whole track. With nothing chosen, it's the first Notes box. On a track with no Notes box there's no menu: a module that makes sound brings one.
- **Where an effect goes** is said on its heading. It's "After Filter" if the chosen box is in that place and sound goes through it or comes from it. Otherwise it's "At the end of Voice", or "At the end of Bass" for the track.
- **A module that makes sound, on the whole track,** gets a Notes box of its own. The heading says "In a new Notes box". In one that's there it says "Beside what's there, so it gets louder".
- **What can't go there** stays in the list, faded, and says why. For `once`, in a Notes box: "Echo works on the whole track. Choose “The whole track” above." For a control that has `notes`, on the whole track: "Follows notes, so it goes in a Notes box." For the Notes box itself, in another: "One Notes box can't go in another."
- **Searching** asks dawai's `find` with the kind `node`, and shows only what's in this list.
- **After Add:** the panel closes, the new box is chosen and comes into sight, and the keyboard is on it. The notice: "Added Tone to Voice. **Undo**"
- **After a control,** picking starts: `start` in `connecting.tsx`. It looks the control up in the song as the window last drew it, so call it only once the new one is there. Escape leaves the control with "Moves nothing yet", as now.
- **Refused:** the reason stands under the row, as in the Sounds tab. If the chosen box or the Notes box is gone by the time of the press, nothing is added, and the line says so. It never goes somewhere else instead.
- **Keys:** A opens the panel with the keyboard in the search field, Down goes into the rows, Enter adds, Escape closes. A goes in `look/keys.ts`, which needs the chief designer's yes. If A is taken in the Sound tab, ask designer-2.
- A track without a sound has **+ Add** too, beside "Find a sound".

## dawai's half, in `crates/link`

**One new action:** `{ do: "add_node"; as?: MadeUp; is: string; in: Ref } | { do: "add_node"; as?: MadeUp; is: string; after: Ref }`.

- `in` is a track or a Notes box, and `after` is a node. It's the song's `add_node`, with `Place::In` or `Place::After`. `as` is the new node.
- The name is the node's own, by `free_name`.
- **A source with a track as `in`** always gets a Notes box round it, unless it is one. It's called "Notes" by `free_name`. For most the song makes one by itself, but not for Noise, which plays no notes: it would hiss without end. So put the box there first, and then the source in it, in the same draft.
- **How loud a source begins** matters most here, because it may be added while the song plays. It begins at the `level` it has in `SOUNDS`, not at its own start, which is up to 11 dB louder. The rest start as they are.
- Refused, as for agents: `feed`, `macro`, and a track's own `in`, `out` and `mute`.

**One new field in the `nodes` message:** `add?: string` on a node that can be added this way, with a few words for its row. A node without it isn't listed. It's there for every node that anyone can add (`Added::ByAnyone` in `stage`), except those that are silent without a recording, Sampler and Grains: the window can't give them one yet. Sources and effects that are in `SOUNDS` have the words from there. The others:

| Node | Words |
|---|---|
| Notes box | An empty one, for a layer |
| Multiply | One sound times another |
| Delay | Only the later sound |
| Level | Louder or quieter |
| Envelope | Rises and falls with each note |
| LFO | Back and forth, in time |
| Free LFO | Back and forth, in Hz |
| Touch | How hard a note is played |
| Follow | How loud another sound is |
| Random | A new value each time |

A node that's in neither has its own `about`, so a new one turns up by itself.

**Its own tests, few**
- In `crates/dawai/tests/`, with the real nodes: every module with `add` goes in a Saw's Notes box or on its track, wherever it may, and one undo brings the song back record for record. **Each comes out at most 6 dB louder than the Saw did,** by peak and by loudness, with a short note and a long one. Where one doesn't, begin it lower and say so in the pull request.
- Noise on an empty track is silent until a note is played, and after it.
- One screen test with `problems(page)`: the panel on a track with a sound, without one, with two Notes boxes, searching, and refused. It also adds an Envelope and connects it, from the keyboard alone.

**Not in it:** changing or removing what a control moves, where a box's sound goes, swapping a module, choosing a recording, and dragging. The first four are the next pieces.

**Must stay true:** the window never works out where a node is joined. The code names no module outside the two tables in `link`.

**Checks:** `./check quick` by the builder, the full check through the queue. No planted faults.

**If something here turns out wrong:** say so here and ask architect-3. Other words in a row need no asking.

**Needs:** nothing that isn't in main.

**Builder: sonnet.** `link` and the app aren't core. **Yeses:** the chief architect's, for the action and the field that go over the connection. designer-2's, for the screen, and the chief designer's for the key.

Checked against main at acc5c4b8, by reading. Nothing was run.

Part of #2.
