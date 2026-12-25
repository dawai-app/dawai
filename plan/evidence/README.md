# Evidence

Why the plan says what it says. **Nothing here is an instruction.** Where it differs from the plan, the plan is right.

| File | What's in it |
|---|---|
| [suggestions.md](suggestions.md) | Starting points for the architects and designers |
| [measurements.md](measurements.md) | Everything we measured |
| [engine-sources.md](engine-sources.md) | How other music tools handle controls, timing and threads. Rust libraries |
| [agent-tools-sources.md](agent-tools-sources.md) | What's known about agent tools, notes as text, and models that hear |
| [app-measurements.md](app-measurements.md) | Electron, Tauri and Swift compared |
| [merge-queue.md](merge-queue.md) | What GitHub's merge queue does, tried out, with times |
| [players.md](players.md) | Whether one kind of player fits all four of its jobs |
| [experiments/](experiments/) | The test code. Throwaway |

**Don't copy the experiments into the product.** They differ from the plan in ways that matter:
- They have no notes, samples, automation or musical units. Amounts are plain 0–1 fractions.
- They copy the whole project on every edit.
- Connections can only add, not set.

## Already considered

These were looked at and turned down. Reopen one only with something new.

| Idea | Why not |
|---|---|
| One rule for every control signal | A setting needs both a value and an offset from it |
| Amounts as percentages | Their meaning changes when a range changes |
| Loops of controls with a hidden delay | The sound would depend on which connection was cut |
| The project as text files agents patch | Music repeats, so matching text is ambiguous. Many agents have no shell |
| One tool that runs scripts | Hard for a person to follow, and needs a sandbox |
| Strudel or ABC as the stored form of notes | Loose timing is awkward, and one tune has many spellings |
| Locks between agents | They make everyone wait |
| Data types that merge anything (CRDTs) | One program already puts everything in order |
| Compiling new sound code while playing | Patches and a formula node come first |
| Tauri | Much smaller, but 60 frames a second by default and harder to test |
| A native Swift app | The best feel, but the slowest for agents to test |
| Screens in Rust | The libraries still change too often |
