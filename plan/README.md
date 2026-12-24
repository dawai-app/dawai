# dawai: the plan for the new version

dawai is a music app for the Mac where one person and several AI agents make music together, live, on the same song. This folder is the plan for building it from scratch in a new repository. It says what to build and which ideas to keep, and leaves the details to the architects and designers.

**Status: building.** The owner said go on 22 December 2026. The core comes first. The other epics are planned once the song format, the tools and the node kit are in main.

"The owner" is the person dawai is being made for.

## What to read

| File | What it settles |
|---|---|
| [product.md](product.md) | What dawai does, what it won't do, and how the app is laid out |
| [architecture.md](architecture.md) | The ideas it's built on |
| [core.md](core.md) | The core's parts, how changes reach the sound, and what's performing |
| [song-format.md](song-format.md) | What a song is made of, how it changes and how it's saved |
| [agents.md](agents.md) | How agents use it, through seven tools |
| [tools.md](tools.md) | Exactly what each of the seven tools accepts and returns |
| [node-files.md](node-files.md) | How to write a node, with examples |
| [build-plan.md](build-plan.md) | What gets built in what order, how it's tested, and what finished means |
| [music-briefs.md](music-briefs.md) | The ten fixed pieces the music is judged by |
| [workspace.md](workspace.md) | How the work runs in aaw, and how checks stay fast |
| [look.md](look.md) | Colours, lettering, spacing and the shared controls |
| [design/](design/index.html) | The clickable design. Open it in Chrome |
| [evidence/](evidence/README.md) | Measurements, research and test code behind the plan. Not instructions |

**These files are the decisions.** When something changes, change the file it affects, in place. Don't keep a separate list or leave the old version beside the new one: the repository's history does that.

- **Only the owner changes what dawai is:** product.md, the layout in design/, and the ideas in architecture.md and agents.md.
- **Architects and designers decide how,** without asking. The plan leaves that open on purpose.
- **If two files disagree,** product.md wins, then the other plan files, then the design. Fix it when you find it. Evidence never overrides the plan.

## What the plan leaves open

These get settled first, because many builders depend on them:
- **Chief architect:** the song format, the node kit and the tools. Settled in [song-format.md](song-format.md), [node-files.md](node-files.md) and [tools.md](tools.md).
- **Chief designer:** colours, lettering, spacing and the shared controls. Settled in [look.md](look.md).

Each writes the answer into the repository, next to this plan.

## Not proven yet

- Whether seven tools work better than about twelve.
- Whether players can move settings well (#142). For notes, one kind of player does all four of its jobs: [the trial](evidence/players.md).
- Whether measurements help an agent mix well.
- Notes, samples, automation and musical units in the core. The tests had none of them.
- Speed with a full-sized song. Everything was tested small.
- How dragging and playing feel.
