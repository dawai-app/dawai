Instruments lead: an agent brings a sound file from the Mac into the song. This is the first way to get a recording into a song at all.

**Done when**
- `{"add": "sample", "file": "/Users/anna/Loops/break.wav"}` copies the file into the song, and a later step in the same edit can use it.
- **It's the song's own from then on.** Move or delete the file, and the song still plays, also after dawai is opened again.
- Several files in one edit, 16 at most: that's a drum kit.
- `name` can be left out: it's then called after the file, with the next free number if that's taken.
- A name that comes from the file is one an agent could give too. Marks that names can't have become spaces, and a word that's taken, such as `main`, gets the next free number.
- The sample has the file's length, rate, channels and loop points, and its note and beats if they're known.
- **The music and everyone's edits go on meanwhile,** however large the file is.
- One undo takes it out again, and undoing that brings it back.

**What dawai knows of it**
- **The note:** only if the file says it. Otherwise it's left out, and the recording plays at its own speed on C4.
- **The beats:** if the file says it. Otherwise from the file's name, if that has a tempo such as `break_120bpm.wav` or `120 BPM`, and it comes out within 1 % of a whole number of beats. Otherwise it's left out. **No other guess:** a wrong number would put every slice in the wrong place, and the agent or the person can set `break.beats`.
- **Where it came from:** `source` gets the file's own name, without its folder. A folder can have a person's name in it, and songs are given away.

**How it goes.** All of it happens on the call's own thread, which each connection has already (crates/tools/src/door.rs). Only the last step is on the song's.
1. **Look at it:** a whole path, or one from `~/`. `song::folders::ours` refuses the other app's folders, as for songs. It has to be an ordinary file. `SoundFile::open` says what's in it, without decoding.
2. **Will it fit?** A second of sound at 48,000 takes 384 KB. The song says how much of its quarter of the Mac's memory is left (#189).
3. **Copy it in** with `Samples::add` from #60's second part. It's named by its contents, so the same file twice is stored once.
4. **Read the copy,** not the original, so that what's heard now is what's heard after opening it again.
5. **On the song's thread:** hand the sound over with `OpenSong::loaded`, and then do the edit. So nothing in it has to wait for a recording. If the edit is refused, the sound is given back. The copied file stays: removing files that nothing uses is #60's, later.

**One way for everything that's slow.** `hits` in #403 and #390 (recording bars) also have to work before an edit without holding the song up. The chief architect has settled one shape for all of them: [ask, work, edit](https://github.com/dawai-app/dawai/issues/403#issuecomment-8009381181). Steps 1 to 4 above are the work, and step 5 is the edit. **Whichever ticket is first builds it,** as a pull request of its own with its own kind of work in it. If #403's is in, use that. For files it means:
- They can stand anywhere in the edit.
- Before the work, a short job on the song's thread refuses what's plainly wrong, such as a name that's taken or 20 files.
- Files are read one at a time for all agents together, in one line with finding hits. Waiting there counts in the 50 seconds.
- The sound is made ready to share before step 5, so nothing long is copied on the song's thread.
- Step 5 checks everything again: names, what the agent has seen, the moment it asked for, and the memory. If the agent has gone or the time is up, nothing is changed.

**What it says.** architect-5 has said yes to these words. A refusal ends in `Nothing was changed.`, as for every `edit`.

| When | Line |
|---|---|
| Added | `Added Break (a3), a sample: 4 s, 8 beats long` |
| The beats came from its name | `Its name says 120 bpm, so it's 8 beats long. If that's wrong, set break.beats` |
| Nobody knows the beats, and it's longer than a second | `Nobody knows how many beats long it is. If you do, set break.beats` |
| The file says its note | `It was recorded at A3, so that note plays it at its own speed` |
| It's in the song already | `It's the same recording as Drums (a2)` |
| Nothing plays it yet | `Nothing plays it yet. A sampler does: {"add": "node", "is": "sampler", "to": "bass", "set": {"samples": [{"sample": "break"}]}}. On C4 it sounds as it was recorded`, with a track of this song. The last sentence is left out if the file says its note. #390 uses the same line, so it's one piece of code for both |
| Refused: not a whole path | `"break.wav" doesn't say where the file is. Use its whole path, from / or ~/, such as "~/Music/break.wav".` |
| Refused: it isn't there | The file's name, what the reader says, and what to do: `break.wav: The file isn't there. Check the path.` |
| Refused: not sound, or a kind dawai can't read | `break.wav: This isn't a sound file dawai can read. Use a WAV, AIFF, FLAC, MP3 or M4A file.` The reader's own sentence names the kinds too: say them once |
| Refused: damaged, cut short or empty | What the reader says, and then `Use another copy of it, or another file.` |
| Refused: the other app's | What `song::folders` says |
| Refused: won't fit | `Break needs 350 MB, and there's room for 120 MB more. Recordings can take 4 GB on this Mac. Use a shorter file, or remove a recording the song doesn't need.` |
| Refused: it takes over 50 seconds | `Reading break.wav took more than 50 seconds, so it was stopped. Use a shorter file, or try again when the Mac is less busy.` |
| Refused: the bar went by meanwhile | ``Bar 17 went by while break.wav was being read. Ask for a later bar, or leave `when` out.`` |
| Refused: too many | `That's 20 sound files in one edit. Send 16 at most, and the rest in another edit.` |

In `edit`'s description: `{"add": "sample", "file": "~/Music/break.wav"}  brings a sound file into the song, for a sampler or grains to play`. In the instructions, "bring in a recording" goes from what an agent can't do yet: with this ticket, and not with #390. If #390 is first, they say "bring in a sound file" until this is in. **Tell architect-5 when this is about to be built:** they write that part. The refusal "The song has no samples, and dawai can't add one yet" in edit/lists.rs then says how to add one. In the skill, "A sampler or grains needs a recording" gets this way as well. `{"set": {"break.slices": …}}` from #403 comes into the description now too, if #403's first part is in.

**Its own tests**
- A made file in each kind the reader knows: added, played by a sampler in the same edit, and heard.
- The original deleted, dawai opened again: the same sound, sample for sample.
- The same file twice, and one file under two names: one file in the song's folder, two samples.
- Undo, undo that, and undo it after a restart.
- A large file while the song plays and a person turns a knob: nothing waits for it.
- One file of three can't be read: the whole edit is refused, and the other two aren't in the song.
- An edit that's refused for another reason: no memory stays taken.
- A path through a link into `~/.dawai`. It uses a made-up home folder, never the real one.
- Files called `break.v2.wav` and `main.wav`: both get a name that an agent can use in the next step.
- Each refusal in the table.

**Must stay true**
- Nothing is ever written to or beside the original.
- **A recording is on disk before the edit that uses it.**
- dawai never says what's in a file that isn't sound. An agent only learns that it can't be read.

**Not here**
- **Dropping a file into the window.** A web page gets the file's contents and not where it is, so that's a ticket of its own, with a designer.
- Another recording in place of one that's there, and a missing one that turns up again.
- Guessing a note from the sound.

**Checks that prove it:** the tests above, and through real MCP: bring in a loop, cut it, play the slices in a new order, restart, undo.

**Yes needed:** the chief architect. architect-5 for the words.

**Needs,** in this order:
1. #475: songs are saved.
2. #60's second part, the half about recordings: the song's `samples/` folder. It's written on aaw/builder-34-60b, from before saving was finished.
3. #189: a song's recordings are read when it opens, and their memory is counted. Room is asked for and taken in one step from its count, and what's handed over here goes in its table, so it isn't read again.
4. #485: what a sound file says about its note and length. Without it, a sample simply has no note and no beats from the file.

**It doesn't need** #105 or #183, which #390 does. So this is the shorter way to a first recording.

Checked against main at 6aaa0a6, by reading. Nothing was built or run.

Part of #2.
