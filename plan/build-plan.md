# Build order, tests and what finished means

**The whole product gets built in one go.** There's no small first version, and no point where work stops to wait for the owner's approval. The order below exists only because some parts stand on others.

## Order

**1. The core.** The song format, the tools and the node kit are settled first, because everything stands on them. The other epics each say what they need from the core, then stop. They're planned once all three are in main.
- The check command and the rule on what may depend on what.
- The song, undo and saving. When changes land. The translator, the engine and the node kit.
- The seven tools and the app window, connected to the core from the start.
- Two trials: the seven tools against a set of about twelve, and a player for each of the four jobs in [agents.md](agents.md#players).

**2. Everything else in [product.md](product.md), side by side.** An epic starts building as soon as the parts it needs are in main. This is where many builders help.

**Agents first.** When there's a choice about what's built first, what an agent needs to make music comes before the same thing by hand in the window. The owner's words: "Yeah agents first for creating music. A human controlled feature can always come second."
- It's about order only. Nothing done by hand is dropped, and a person's hand still comes first on a knob.
- Safety, undo and saving don't wait behind it.

**3. Bringing it together.** Full-size songs, long sessions, and every screen finished to the same standard.

**All the way through**
- The main version always opens and plays. The owner can try it whenever they like, and what they say becomes tickets.
- If the core still needs frequent changes once step 2 is under way, no more epics start building until the chief architect has fixed the cause.

**Size.** A guess, with low confidence: 300–450 merged changes.

## Finished means

| | Mark | Judged by |
|---|---|---|
| **Complete** | Everything under "Building" in product.md works, in the app and through the tools | Tester |
| **Solid** | 30 tracks, three agents and a person, 30 minutes, no dropouts while a build runs | Tester |
| **Awkward cases work** | A clip's automation over the arrangement's; editing an instrument under held notes; a person editing something an agent has waiting; a sampled instrument that's still loading | Tester |
| **Easy to extend** | An agent new to the code adds an effect with a trigger input as one file | Tester |
| **Quick** | The full check is within its limit | Tester |
| **Music** | From 10 tries by fresh agents on [fixed briefs](music-briefs.md), the owner would keep at least 7 | Owner |
| **Feel** | The owner wants to keep using it | Owner |

The Tester tries the first five as soon as there's enough to try, and repeats them with every deep check. Problems with the core are cheapest to fix early.

## Tests

**1. Rules that always hold,** checked with thousands of random edits by several people and agents:
- Undo returns exactly what was there. Whatever saves will open.
- Once every change has landed, the sound matches the project.
- A hand on something already sounding never waits.

The random edits are made from the same descriptions as the app, so a new feature is covered as soon as it exists.

**2. Rules about sound,** for every node:
- Each setting changes something. Each connection changes something.
- Levels stay sane.
- An edit elsewhere is never heard.
- Every written note plays on every loop, including after many loops and in a loop that starts late in the song.
- Rendering to a file sounds the same as playing live.

The test sound has to get louder and quieter, as music does. With a steady tone, a compressor's release setting looks as if it does nothing.

**3. The real app:** the main things people do, screenshots of every screen, and long playback counting dropouts. Sound must be right whichever view is open.

**4. A fresh agent** with only the MCP address has to make music.

Tests can't judge tone, layout or taste. That's what the designers, the Player and the owner are for. How the checks are run and kept fast is in [workspace.md](workspace.md).

## Main risks

1. **The core design is wrong somewhere, and a lot is already built on it.** The Tester pushes it to full size early. The Tester and Player can report faults straight to the assistant for the owner's note, not only to the architect.
2. **It works but feels bland.** A chief designer has the final say on every screen.
3. **The tools are harder to use than they look.** Tried in step 1.
4. **It never quite finishes.** Only what's in product.md gets built.
