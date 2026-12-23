Core lead: agents and the window can see which recordings are missing, one that turns up again is heard again, and memory that nobody needs is given back. This is the rest of #189, which reads a song's recordings when it opens and knows how each one is doing. plan/core.md, plan/song-format.md and plan/look.md have the decisions, and win where this ticket differs.

It's three pull requests, each useful by itself. They're in the order they're needed.

**1. Agents see it**

*Done when*
- `look` says it for each sample that isn't loaded: loading, missing, can't be read and why, or doesn't fit.
- The first `look` at a song says in one line if any recording is missing, and which. So an agent doesn't have to guess why a drum is silent.
- An edit that waits for a recording gives the sample's name. Today it says "the recording" and then the file's name, which is a long fingerprint.

*Rough approach:* #189 has one function on `OpenSong` that gives all of this as data. `tools` asks through its `Dawai` trait. The places are `sample` in `crates/tools/src/look/others.rs`, the outline, and `heard.rs`. `hear` has a list of reasons why something is silent, from #105: "its recording is missing" is one more. **The words are architect-5's.** Suggestions:
- `break, a sample: missing, so what plays it is silent.`
- `break, a sample: loading.`
- `#12 waits for break to load.`

**2. A missing recording that turns up again**

*Done when*
- If the file is back in the song's folder, it's heard again by itself, with no edit and without opening the song again.
- Only the same recording counts. Another file under that name changes nothing: using it is an edit, after asking.
- One that didn't fit is tried again when there's room: each time memory is given back (part 3). For example, a large recording takes the place of another large one, and they don't fit together. The new one is silent only until the old one is gone.

*Rough approach:* while something is missing, the thread that reads looks again every 5 seconds, through the same function it was handed in #189. For a file that isn't there that's only a look at a name, so it costs almost nothing. If a file is there but isn't the right one, that function reads all of it each time. So remember its size and date, and only look inside again when those change. When nothing is missing, nothing is looked at.

Picking a file from elsewhere on the Mac to put back isn't here. It belongs with importing by hand, and `put_back` on builder-34's branch is made for it.

**3. Memory is given back**

*Done when*
- When room is needed and there isn't any, recordings that nothing uses make way, the one unused for longest first.
- Until then they stay. So undoing the removal of a sample is heard at once, and doesn't wait for a file.
- It's never freed on the audio thread, nor a long one on the song's thread.
- Closing a song gives everything back.

*Rough approach*
- **"Nothing uses it"** means no sample has that file, in the song with all edits, in the copy that's sounding, or in an edit that's waiting.
- **The count goes down only once the sound is really gone.** A plan that's still playing, or a render that's going on, keeps it a little longer. So count what's still held, and not what was let go of.
- The thread that reads can do the freeing: hand it the last piece.
- The stage has to know: `Stage::not_loaded` is there for it.
- **Measure two things here:** letting go of a 5-minute stereo recording on the song's thread, and making a plan the first time a long recording with 64 slices is used. Each slice is a copy, made on the song's thread today, and again for every render. If either takes over 1 ms, tell the chief architect. The way out for slices would be to let one point into the whole recording and not copy it. They'd then take no memory of their own either.

**The window**

It isn't one of the three, because the pieces are in other tickets. What it needs from the core is that dawai tells it how each sample is doing, when it connects and when that changes. **That message goes in with the first pull request.** Then:
- plan/look.md has a missing sample as dark words on red on the track's lane, and "how many samples are loaded" while a song opens. This part is for whoever builds the app's screens, with a designer's yes. It can be a fourth pull request here, or a ticket of the app's own.
- What doesn't fit in memory is #191.
- What was missing when a song opened is #441. That one is about changes that couldn't be read, but a missing recording belongs in the same place.

**See it**
- A song with one recording taken away: `look` says so. Put the file back while it plays, and the sampler comes in by itself within a few seconds.
- With a limit that fits two recordings: use two, remove one, and bring in a third. It loads. Undo both: the first comes back after a moment.

**Its own tests:** both of those, and also:
- Another file under the missing one's name isn't taken.
- An unused recording stays while there's room, and undo is then heard at once.
- One that only the sounding copy still uses isn't freed.
- The count is right while an old plan still plays.
- Nothing is freed on the audio thread.

**Must stay true:** a node only ever sees a recording or nothing. Looking for files never holds up the song or the sound. Nothing here changes or removes a file in the song's folder: that's #60.

**Checks:** `./check quick`, then the first of the two by hand. plan/tools.md changes with 1, and plan/core.md with 3.

**Yes needed:** the chief architect's for each, and architect-5's for the words. **Builder and reviewer:** opus for 2 and 3, sonnet for 1.

**Needs:** #189. For 2 in the real program also #60's recordings half.

Checked against main at 38c1feb1, by reading only.

Part of #1.
