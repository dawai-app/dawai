Instruments lead: a sound file from the Mac becomes a recording in the song. It's then the song's own: move or delete the file, and the song still plays.

**Which files an agent may bring in is the owner's to decide,** and that isn't decided yet: see the [chief architect's answer](https://github.com/dawai-app/dawai/issues/486#issuecomment-8013071830). Everything else holds whatever the owner says. So this is in three pieces, and only the last one knows what a path is.

| Piece | What it does | What it needs |
|---|---|---|
| 1. Bringing it in | From an opened file and its name to a recording the song can play. No agent, no path | #539 (reading a song's recordings), which has builder-34's `Samples` in it. Both are in #551 |
| 2. The step in `edit` | `{"add": "sample", "file": …}`, its words, and waiting without holding up the song | Piece 1, and builder-35's `slow.rs` from the branch `hits` |
| 3. Which file | One function that opens a file, or refuses | #540's rule that only ordinary files are opened |

**All of 1 and 3 can be written now.** So can most of 2: the step, the sample it makes and its words. In a test, what was brought in is simply handed over. Only the waiting comes from builder-35.

**From #60 nothing more is needed.** Its half about recordings is all this uses. Keeping people with the song, and removing files that nothing uses, are later and not missed here.

**Read first:** `crates/dawai/src/recordings.rs` and `memory.rs`, `crates/song/src/saving/samples.rs`, `loaded` in `crates/dawai/src/open_song.rs`, `crates/sound-files/src/reading.rs`, and on `hits`: `crates/tools/src/slow.rs` and `edit/hits.rs`.

## 1. Bringing it in

A new file in `crates/dawai`. It's given an opened file and the name it had, and works away from the song's thread. The window can use the same piece later for a file that's dropped in.

1. **Look at it without decoding.** `SoundFile::open` takes a path and opens it again two or three times. Give it a second way in, from an opened file, that never goes back to the path. `open` then uses that one.
2. **Take room for it** with `Memory::take`. What doesn't fit, isn't sound or is damaged at the start is refused here, before anything is copied.
3. **Copy it in** with `Samples::add`. The ending comes from what's in it, not from its name. `OpenSong::opened` throws `opened.samples` away today, so keep it.
4. **Read the copy,** not the original. So what's heard now is what's heard after dawai is opened again.
5. **A file with a value over 100 times full level (+40 dB) is refused as damaged.** A few wrong bytes in a float WAV can make any number, and nothing may be suddenly loud. Up to there it's kept as it is.

What comes out: `file` (the fingerprint), rate, length, channels, loop points, note, beats, `source`, a name to use, and the sound in an `Arc`, ready to share.

**Handing it over,** in one job on the song's thread, in one function on `OpenSong`: `loaded` for the sounds, then the edit. So the edit never waits for a recording.
- **Room is asked for again here,** as two calls can have counted on the same room.
- **If the edit is refused, all of it is taken back:** the sound in `Recordings`, what the reader and the stage know of it, and the room. But not for a recording that a sample in the song uses.
- **Two calls can bring in the same file at once.** If one is refused, the other's room must stay taken. The simplest way: the count remembers how many hold each file.
- **The copy goes from the song's folder again too,** by the same code as #390's: only if it wasn't there before, no other edit holds it, and neither the song nor its history ever had it. When in doubt it stays.
- If this file was missing from the song, it's back and heard again. That comes by itself.

**What dawai knows of it**
- **Note:** only if the file says it. See "The note" below.
- **Beats:** from the name, if there's one tempo in it, such as `break_120bpm.wav`, `120 BPM` or `bpm 92.5`: a number from 20 to 999 right beside `bpm`, with at most a space, `-` or `_` between. It counts only if the length then comes out within 0.05 beats of a whole number, and `beats` is that whole number. With two different tempos in the name, neither counts. No other guess is made: a wrong number would put every slice in the wrong place. (This was "within 1 %" before. For anything over 50 beats that's always true.)
- **`source`:** the file's own name, without its folder. A folder can have a person's name in it, and songs are given away.
- **Name:** `source` without its ending. Whatever a name can't have (`/ . @ |` and what isn't printed) becomes a space, several spaces become one, and it's 200 characters at most. If nothing is left, it's `Sample`.

**The note** goes in with this, as a commit of its own. It was half of #485, and it's a few lines where the loop points are read already (`reading/boxes.rs`):
- WAV, `smpl`: the note is the 4 bytes at 12, and the part of a semitone above it the 4 bytes at 16, where 0x80000000 is half a semitone.
- AIFF, `INST`: the note is the first byte. The second is a detune in cents, and it's left out: programs don't agree on which way it goes. `aiff` returns early today if there's no loop, and the note has to be read all the same.
- 0 or anything above 127 counts as not said, and never makes a file unreadable.

What's left in #485 is `acid`, which isn't in any official description. It isn't needed here.

## 2. The step in `edit`

`{"add": "sample", "file": "~/Music/break.wav"}`, with a `name` if the agent likes. Later steps in the same edit can use it: cut it, play it.
- **Several in one edit, 16 at most:** that's a drum kit.
- **Without a `name`** it gets the file's. If that's taken, or means something in dawai (`main`), or looks like an id (`a3`), it gets the next free number. `Names::free` only does that on a track today.
- It lands all together or not at all. One undo takes it out, and undoing that brings it back.

**What it takes from builder-35:** an edit runs, stops at what isn't there yet, waits on its own thread, and runs again from the start. `Turn`, `Waits`, `slow::work`, `Tool::InTurns` and the loop in `mcp.rs` stay as they are. Three things change:
- **`Found` and `Wanted` are only about hits.** They get a second kind, for files. So do the words for "too late" and "too busy".
- **All files of an edit are one piece of work.** A file needs nothing from the song, so the first step whose file isn't there asks for all of them. Otherwise 16 files would mean 17 runs. The first such step's name is checked before anything is read. A later one's can depend on the steps between, so a name that's taken there is refused after the reading.
- **The work is told whether anybody still waits,** and stops in the middle of a file if not. `SoundFile::read` can be stopped. Today that's only looked at before it begins.

**`hits` on a file from the same edit:** `look_for` asks dawai for the sound, and there isn't any yet. So it looks first in what this edit has brought in.

**`tools` never touches the disk.** It gets one more thing from `Dawai`: something that can be used on any thread, takes the text of `file`, and gives what was brought in or a refusal. In dawai that's pieces 3 and 1, one after the other. In the tests it's a stand-in.

**#390 is being written now by builder-37, and shares three things.** Whoever is first writes them, so talk to each other:
- the action in `song` that makes a sample from a `Recording`, beside `add_track`;
- handing over its sound together with the edit;
- the line `Nothing plays it yet`.

**`look` says the file's name.** Today it shows `file`, and that's now a fingerprint of 64 letters. If a sample has a `source`, it's `Break (a3), a sample: from break.wav, 2.000 s, 44100 Hz, 2 channels`. Without one, the file isn't mentioned. `find` shows a sample with the same words, so it changes along. Two tests expect the old ones: one line in `look/tests/everything.txt`, and after #549 one in `crates/tools/src/find.rs`.

**A file's name comes from outside,** and so does `source` in a song from someone else. Wherever one is shown, in a reply, a refusal or `look`, it stands on one line, without anything that isn't printed, and is cut at 200 characters. Otherwise it could pass for lines of dawai's own. That's one function for all of them.

**What it says.** architect-5 has agreed to all of these. Every refusal ends in `Nothing was changed.`

| When | Line |
|---|---|
| Added | `Added Break (a3), a sample: 4 s, 8 beats long` |
| The beats came from its name | `Its name says 120 bpm, so it's 8 beats long. If that's wrong, set break.beats` |
| Nobody knows the beats, and it's longer than a second | `Nobody knows how many beats long it is. If you do, set break.beats` |
| The file says its note, and it isn't C4 | `It was recorded at A3, so that note plays it at its own speed` |
| It's in the song already | `It's the same recording as Drums (a2)` |
| Nothing plays it yet | `Nothing plays it yet. A sampler does: {"add": "node", "is": "sampler", "to": "bass", "set": {"samples": [{"sample": "break"}]}}. On C4 it sounds as it was recorded`, with a track of this song, and its own note in place of C4 if it has one |
| Refused: not sound, or a kind dawai can't read | `break.wav: This isn't a sound file dawai can read. Use a WAV, AIFF, FLAC, MP3 or M4A file.` The reader's own sentence names the kinds too: say them once |
| Refused: damaged, cut short or empty | What the reader says, and then `Use another copy of it, or another file.` |
| Refused: won't fit | `Break needs 350 MB, and there's room for 120 MB more. Recordings can take 4 GB on this Mac. Use a shorter file.` It no longer says to remove a recording: until #487's third part that gives nothing back |
| Refused: it can't be copied | `break.wav couldn't be copied into the song: No space left on device. Ask the person to look at the disk.` The Mac's reason goes without its number, such as `(os error 28)`, and without any path |
| Refused: it takes too long | `Reading break.wav took more than 50 seconds, so it was stopped. Use a shorter file, or try again when the Mac is less busy.` |
| Refused: the bar went by meanwhile | ``Bar 17 went by while break.wav was being read. Ask for a later bar, or leave `when` out.`` |
| Refused: too many | `That's 20 sound files in one edit. Send 16 at most, and the rest in another edit.` |
| Refused: the song is in no folder, as dawai's test songs are | `This song isn't saved in a folder, so it can't take in files. Build the sound from nodes instead.` |

plan/tools.md says that files, too, can take more than a second.

## 3. Which file

**One function in `song::folders`,** where everything else that decides about folders is. It gets what the agent wrote and a list of folders, and gives the opened file or a refusal. The chief architect's answer has the rules, and wins where this differs:
- A whole path, or one from `~/`.
- The other app's folders are refused first, whatever the list says.
- **All links are followed first, and then it's asked whether the real place is in one of the folders.** The same folder can be written two ways on a Mac, such as in capitals. `is_not_ours` has that already.
- **Outside the folders the refusal is always the same,** whether or not something is there.
- Only an ordinary file is opened, for reading only. Look before opening, as in #540, because opening a pipe can wait for ever. Then ask the opened file once more.
- From then on only the opened file is used, never the path.

**The list is empty until the owner has answered.** So every path is refused, and no option, tool or song can add to it. Tests hand in a folder of their own.

| When | Line |
|---|---|
| While the list is empty, for any file | #390's agreed line: `dawai can't bring in a file yet. Record some bars of the song with "render", or build the sound from nodes.` Before #390 is in, without `Record some … "render", or` |
| Outside the folders | architect-5's words, once there are folders |
| Not a whole path | `"break.wav" doesn't say where the file is. Use its whole path, from / or ~/.` |
| Inside, and not there | `break.wav: The file isn't there. Check the path.` |
| Inside, and a folder or something else that's no file | `break.wav: This isn't a file. Use the path of a sound file.` |
| The other app's | What `song::folders` says |

While the list is empty, only the first line can come. A step with no `file` at all is answered as it is today.

**Agents aren't told of the step while the list is empty:** nothing in `edit`'s description, in the instructions or in the skill. `The song has no samples, and dawai can't add one yet` stays as it is, unless #390 changes it. When the owner has said which folders, that's a small change of its own: the list, those words, and what an agent is told. It's written then, with architect-5, and it brings a help page (#119).

## Its own tests

Few, and most of them where something of the person's could be touched.
- **The original stays as it was.** A file that can only be read, in a folder that can only be read, comes in. Afterwards what's in it, its date and what's in its folder are the same.
- The original deleted, dawai opened again: the same sound, sample for sample. With a WAV, and with one of the packed kinds (MP3 or M4A).
- The same file twice in one edit: two samples, one file in the song's folder.
- An edit that's refused after its files were read: no room stays taken, and the next one gets it. And with two calls for the same file, where one is refused: it's still counted once.
- One of three files can't be read: nothing is in the song.
- Brought in, cut at `hits` and played by a sampler, all in one edit, and heard. Undo, and undo that.
- While a file is being read, held up by the test, someone else's edit goes through at once. The other cases of waiting have builder-35's tests already.
- Names: `break.v2.wav`, `main.wav` and `a3.wav` can each be used in the next step. Tempos: `120bpm`, `BPM 92.5`, two of them, and one that doesn't fit the length.
- Which file, the chief architect's five: one inside; the same refusal for one outside and one that isn't there; a link that leads out; `..` that leads out; the other app's folder, with a list that would allow it. A made-up home folder, never the real one.
- The words in the tables, in one test each. One of the files has a line break in its name.

Two planted faults, both of the kind nobody would notice: the folder is asked about before links are followed, and the room isn't given back.

## Words of five settings and nodes, as a commit of its own

They're in main already, and only what they say of themselves changes. No sound does.
- `sampler.rs`, its own line: "Plays recordings, whole or chopped into slices, at the pitch of the note."
- `sampler.rs`, the help of `sample`: "The recording. If it begins right on its hit, set the Notes box's attack to 0.1 ms, or the hit loses its edge. Keep it at 1 ms for slices played one after another, so that they join without a bump."
- `compressor.rs`, its own line: "Squashes a sound: turns it down when it, or its trigger, gets loud. With another track as its trigger, that's pumping."
- `stutter.rs`, its own line: "While it's held, repeats the last slice of sound in time with the song, like a glitch."
- `drive.rs`, its own line begins "Distortion or saturation: makes a sound warmer, dirty or broken." The rest of it stays. An agent looked for "saturation" and found nothing.
- `drive.rs`, the help of `amount`: "How hard the sound is pushed into it. That also makes it louder: turning this up from 12 dB to 36 dB adds about 6 to 9 dB, so take level down as you do. With Crush, it's how coarse the sound gets, and hardly louder."

What the sampler says also stands in `crates/link/messages/dawai-nodes.json`, which a test compares.

## Must stay true
- **Nothing is ever written to or beside the original.** It's opened for reading only.
- A recording is on disk before the edit that uses it.
- dawai never says what's in a file that isn't sound.
- The song's format doesn't change.

## Known
- **A Mac can ask the person first** before an app may read in some folders, such as Downloads. dawai then waits, and so does whoever else waits for slow work. The agent gets its answer after 50 seconds at the latest. Which folders that is about depends on what the owner says. The Tester tries it then.
- The memory of a recording that's taken out of the song isn't given back until #487's third part, or until dawai is opened again.

**Not here:** dropping a file into the window (a ticket of its own, with a designer; for a short sound its Notes box gets `attack` at 0.1 ms and `until` at The end, or a drum loses its edge), another recording in place of one that's there, picking a missing one again, `acid` (#485), and guessing a note from the sound.

**How it goes in:** two pull requests, or one if they're ready together. First piece 1 with the note. Then 2 and 3 together, so the step is never there without the function that guards it.

**Checks:** the builder runs `./check quick`. The reviewer runs the full check, in its merging turn. Trying it through real MCP waits until there's a folder to use.

**Yes needed:** the chief architect, on both. architect-5 has agreed to the words: ask them if one changes.

**Builder and reviewer:** opus.

**Needs:** #551 for everything (#539 with #526, and #542), #540 for piece 3, and builder-35's `hits` (#403's second part) for the waiting in piece 2. It doesn't need #390, #485, #487 or the rest of #60.

Checked against main at 377f8b8d, #551 at 130bb626, #540 at 7f65dbbb and `hits` at 0d4c9ef3, by reading. Nothing was run. This text is newer than any comment below but the chief architect's of 23:32, which wins where they differ.

Part of #2.
