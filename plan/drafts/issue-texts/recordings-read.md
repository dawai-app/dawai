Core lead: when a song is opened, its recordings are read, so a sampler makes sound. It's built by the instruments epic (#2). This is the first piece of what this ticket was: the rest has a ticket of its own (see the end). plan/core.md and plan/song-format.md have the decisions, and win where this ticket differs.

**Done when**
- Every recording a song uses is read when it opens, and later when an edit or an undo brings one in.
- Opening waits for nothing. The song opens and plays, and a sampler is silent until its recording is there. If that's while it plays, it comes in then.
- For each sample, dawai can say: loading, loaded, missing, can't be read (and why), or doesn't fit (and how much is used).
- Recordings take at most a quarter of the Mac's memory. What doesn't fit is named, and the rest loads.
- The song's thread and the sound never wait for a file.

**See it:** a song with a sampler, rendered twice: once with its recording there, and once with the file taken away. The second plays everything else and names what's missing.

**In main already, so not to build:** the reader of sound files (`sound-files`), `OpenSong::loaded`, which hands recordings to the stage and the translator, edits that wait for a recording, slices as shorter recordings, and new plans while the song plays.

**The limits, from the chief architect**
- **One reader, on a thread of its own, in a new file in `crates/dawai`.** It never reads on the song's thread. What it has read goes to `OpenSong::loaded`, all that's ready at once.
- **It reads every sample in the song as it is with all edits,** also those that haven't landed. Otherwise an edit would wait for a recording that nobody is reading.
- **What it knows is data, from one function on `OpenSong`.** A render says which recordings it had to do without, and so does "how are you" in `--stepped`.
- **The memory limit is a number it's handed.** Only the real program works out a quarter of the Mac's. It counts 8 bytes a frame, and what slices take as well, because each is a copy. It asks for room before reading, from the file's length.
- **No long copies on the song's thread.** `Recordings::add` copies the whole recording today. The reader's thread makes the shared piece, and hands that over. Measure handing over a 5-minute stereo recording: over 1 ms goes to the chief architect.
- **No new outside crate** without the chief architect's yes, also not for the Mac's memory.
- **It never names the `samples/` folder, and changes nothing in `crates/song`.** It's handed one function: from what a sample has in `file` to where that file is, or nothing. Tests hand it their own.

**Two parts, because of saving (#475)**
1. **Now:** the reader and the count, each in a file of its own, with their tests. Also the shared piece in `crates/translator/src/recordings.rs`, beside `add` as it is. Nothing in `open_song.rs`, `owner.rs`, `outside.rs`, `launch.rs` or `main.rs`: saving changes all of them.
2. **Once #475 is in main:** bring main in and join it up there. Both parts are one pull request, opened when this second part is done.

builder-34 makes the function that finds a file, in `song::saving`, as part of #60. Whichever of the two merges second joins them, which should be one line where a song is opened. Until then the real program gives a function that finds nothing, so every recording is missing, and it says so.

**Rough approach**
- **Finding the file belongs on the reader's thread too.** builder-34's function reads through the whole file to see that it's the right one. That's slow, and may fail. A test can hold the reader up there for as long as it likes.
- **When to look for new ones:** in the song's thread, right where it hands over what's new to be saved. There it's one look for each change, whoever made it. Only if the song has changed since the last look.
- **How results come back:** the reader puts them in a channel, and the song's thread looks there on each round. While something is being read, it looks every 10 ms, as it does while a song plays. **Don't give the reader an `Owner`.** The song's thread ends when the last of those is gone, and it would then never end.
- **Hand over at the right time.** `OpenSong::loaded` says when: once the list of what's waiting is finished, or after twice as many pieces as there are held edits.
- **Stopping:** when the song is closed, the reader stops in the middle of a file. `SoundFile::read` asks after each piece whether to go on.
- **One table, by file.** Two samples with one file are read and counted once. What `loaded` is given from elsewhere goes in the same table, so it's never read again: importing (#486) and recorded bars (#390) will hand over sound they have already.
- **Room is asked for and taken in one step,** in one small shared count, so that two can't both get the last of it. #486 and #390 use the same count. For slices, count from a sample's first slice to its end once more. That's the most they can take. Once #402 is in, a slice runs on 1 ms past its end, so count 1 ms more for each. Work it out again whenever the song has changed.
- **In the song's order.** What doesn't fit doesn't stop a smaller one after it.
- **For a moment a recording is in memory twice,** while the shared piece is made. The reader takes one file at a time, so that's never more than one.
- **How much memory the Mac has:** macOS has a function for it, `sysctlbyname` with `hw.memsize`, that can be called without a new crate. `crates/mac` is the place, as it has the other calls to macOS. On Linux it's in `/proc/meminfo`. If it can't be found out, take 8 GB as the Mac's, so the limit is 2 GB.
- **What people read is the sample's name,** never its `file`, which is a long fingerprint. "How are you" and a render give the name, which of the five it is, and the reason.
- **A render doesn't wait for what's still loading.** It says so, in the same list. A test asks "how are you" until nothing is loading, and then renders.

**An edit whose recording can't come lands as soon as that's certain.** For example, someone undoes taking a sample away, and its file is gone. The node is silent and the sample says why, as when a song opens with a recording missing. The chief architect said yes to this on 23 December.
- **Certain means** missing, can't be read, or doesn't fit. Never while it's still being read, or because the reader was stopped.
- **It's a call of its own on `OpenSong`,** and not `loaded` with an empty sound. `Recordings` holds nothing for that file. For the stage it's the same as loaded.
- **When it lands** follows the same rule as for a loaded one: a person's edit at once, an agent's at a new moment.
- If the recording turns up later, `loaded` makes it heard.

**Its own tests**
- The two renders above.
- A slow read while the music plays: no dropout, and the song's thread answers meanwhile. The sampler comes in once it's read.
- One that doesn't fit, beside one that does. The reply says how much it needs, how much is used and what the limit is. The test gives the limit, so no big files are needed.
- One with slices that fits without them and not with them.
- An edit that brings a recording in lands once it's read. The same for an undo.
- A damaged file: the reason is the reader's own, and everything else plays.
- An undo brings back a sample whose recording can't come: once with the file missing, once damaged, once too big. Each lands, everything else plays on, and an edit made after it lands too.
- After that the file is there, and `loaded` is given it: it's heard.
- Two samples with one file: read once, counted once.
- Closing a song in the middle of a read: the thread ends at once.
- Handing over 5 minutes of stereo sound, measured.

**Must stay true**
- A node only ever sees a recording or nothing.
- A missing file never stops a song from opening or playing.
- Nothing is read, copied at length or freed on the audio thread.
- The same song with the same recordings gives the same render, sample for sample, whatever order they were read in.

**Not here**
- The rest of this ticket: agents and the window see it, memory is given back, and a missing recording that turns up again. They have a ticket of their own: #487.
- Importing a file (#486), and the `samples/` folder (#60).
- The window's warning when a recording doesn't fit (#191).

**Checks:** `./check quick`, then the two renders by hand. plan/core.md says "Recordings are held in memory, up to a quarter of the Mac's": add there that slices count too. Its sixth landing rule gets half a line: a change whose recording can't come lands without it, and says so.

**Yes needed:** the chief architect's. **Builder and reviewer:** opus. builder-38 builds it.

**Needs:** #475 (saving), for the second part only. Then #60's recordings half, for songs in the real program to find their files.

Checked against main at 38c1feb1, and against saving at its branch, by reading only.

Part of #1.
