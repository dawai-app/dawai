**For reading only: none of the Rust here has been compiled yet.** The build comes when the core lead gives it a place.

For #104: agents get `project`, with `list`, `open`, `new` and `copy`. `export` comes with #184.

## What it does
- The song that's opened is open for everyone, paused, and silent until the person presses Play.
- The song before has to be on the disk first. If it can't be saved, it stays open and the agent is told why.
- While the person listens, another song is always refused. While someone else is here, it's refused unless the agent adds `anyway`.
- Nothing is ever written over, and a name can't leave the songs folder. `open` only takes names from `list`.
- What was begun in one song never goes on in the next. That's decided in one place, `calls` in `crates/tools/src/mcp.rs`.
- Other agents hear in their next reply who opened what. If that reply isn't to `look`, what they asked for isn't done.
- If the song changes while it's copied, the copy isn't opened, and the reply says so.
- A window comes back to the new song by itself and says so in one notice.

It's built to the chief architect's answer on #104.

## What to read
This stands on #582, #585, #569, #576 and #593, so the list of files shows theirs too. The new part is `git diff 6e4f7d25^ project`. Most of it is in:
- `crates/tools/src/project.rs` and `mcp.rs`
- `crates/dawai/src/shelf.rs` and `open_song/another.rs`
- `copy` in `crates/song/src/saving`
- `is_about` in `crates/link/src/windows.rs`

It goes in after those five. How they're joined here is only so that this can be read: whoever joins them for real decides.

## What was run
The window's types, and 50 tests of its connection: all pass. No Rust test, no screen test, nothing on the Mac.

## Still to come
Compiling, all tests, one real use with two agents and a window, pictures of the notice, and three planted faults: a swap before the song is saved, a slow edit that lands in the new song, and a name that leaves the folder.

Built with [aaw](https://github.com/colinhallett/aaw)
