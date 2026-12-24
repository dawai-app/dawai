import sys
quick,large,sha=sys.argv[1:4]
print(f'''For #104: agents get `project`, with `list`, `open`, `new` and `copy`. `export` comes with #184.

## What it does
- The song that's opened is open for everyone, paused, and silent until the person presses Play.
- The song before has to be on the disk first. If it can't be saved, it stays open and the agent is told why.
- While the person listens, another song is always refused. While someone else is here, it's refused unless the agent adds `anyway`.
- Nothing is ever written over, and neither a name nor a link leads out of the songs folder. `open` only takes names from `list`.
- What was begun in one song never goes on in the next. For agents that's decided in one place, `calls` in `crates/tools/src/mcp.rs`; for the window in `app/link/act.ts`.
- An agent hears in its next reply which song is open, and which one its own edits are in. If that reply isn't to `look`, what it asked for isn't done.
- If the song changes while it's copied, the copy isn't opened, and the reply says so.
- A window comes to the new song by itself, begins afresh and says so in one notice.

It's built to the chief architect's answer on #104.

## What to read
main is in, up to 42b69396 with `cue` (#634), so the list of files shows only this. Most of it is in `project.rs` and `mcp.rs` in `crates/tools/src`, `shelf.rs` and `open_song/another.rs` in `crates/dawai/src`, `copy` in `crates/song/src/saving`, and `is_about` in `crates/link/src/windows.rs`.

## What was run
All on GitHub, nothing on the Mac.
- **Every quick step** at {sha}: passed (run {quick}).
- **The screen tests of the window** (`trouble.test.ts`, with a drag held while another song opens): 25 of 25 at b3843cd6 (run 51483625588). The window's code has only changed since by what main brought.
- **Real use** with two agents and the real window in Chrome, no sound device, at {sha} (run {large}): asked first, refused while the person listens, a copy, a new song and back again; the held level changed nothing in the new song; every song was as it was left, and an old edit could still be undone. {{LARGE}}
- **Five planted faults** (runs 51483629174 and 51484282966): a song that opens before the last one is saved, a slow edit that lands in the new song, a name that leaves the folder, a link that does, and a copy without the newest change. Four were noticed at once. The first wasn't, so there's a new test for it now, and that notices it.

## Not checked
- Anything on a Mac, or with real sound.
- The full check: that's still to come.

## For later
- With #618 (who worked on a song), whichever comes second does what's agreed there: names, saving what each agent has seen, and keeping agents listed in the window when another song opens. Until then the window says "No agent has used dawai since you opened it" just after a change of song.
- An agent that misses A, B and A again isn't told that a cue it had waiting is gone. Both readers agreed to leave that.

Built with [aaw](https://github.com/colinhallett/aaw)''')
