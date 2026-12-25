Instruments lead: a sound file's contents can come from the window into dawai, so that a dropped file can become a recording in the song. This is dawai's side, and nothing shows yet. The window's side is #1006. It's 71 in the list on #2.

**Read first:** the [chief architect's decision on #1006](https://github.com/dawai-app/dawai/issues/1006), which wins where this differs. Then `crates/link/src/door.rs`, `crates/dawai/src/bring_in.rs`, `importer` and what brings a recording into the song in `crates/dawai/src/open_song.rs`, `crates/tools/src/edit/files.rs`, and app/link/dawai.ts for how the second connection is kept.

**Done when**
- `app/link` has one function that takes a browser's `File`, says how far it is, and can be cancelled. It ends with a recording that one edit can use, or with the reason why not.
- The song has the same sample as when an agent brings in that file by its path.
- Cancelled, cut off or refused, nothing is left: not in the song, not in its folder, and not in the system's.

**See it:** nothing to see in the app yet. The tests show it.

## The connection for a file

A third kind, through the same door, with the same checks of the page and the secret. One file each.

| Who | Says | When |
|---|---|---|
| Window | `hello` with `secret`, `version`, `window`, and `file: { name, bytes }` | first |
| dawai | `{ "is": "ready" }`, or `{ "is": "no", … }` with the reason | once it has looked for room |
| Window | a binary message, 1 MB at most | after `ready`, and after each `took` |
| dawai | `{ "is": "took", "bytes": … }`: how many it has in all | after each piece |
| dawai | `{ "is": "read", "file": …, "name": …, "same"?: … }`, or `no` with the reason | once all have come and it's been read |

- `file` is what a sample has in `file`, and `name` is what it would be called. `same` is the sample that has that file already, if there is one.
- The reasons have the words that agents get, without a path, and what the window can tell apart by: not a sound file, a kind dawai can't read, damaged, no room in memory, no room on the disk, stopped.
- **Only this kind takes binary messages.** Everything else that isn't JSON still ends a connection, as today.
- **Its own thread writes the pieces down and calls `bring_in`.** Nothing goes through the song's thread until the edit.
- **Closing the connection stops it,** also while `bring_in` reads. That thread is busy then, so `is_wanted` has to look at the connection without waiting for it.
- 60 seconds without a piece ends it. Another song being opened ends it too.
- One at a time for each window. A second one is told no.

## Where the pieces wait

In a new file in the system's folder for temporary files, readable only by this user, and taken out of the folder as soon as it's open. `bring_in` gets the open file. Its name is dawai's own, with nothing in it of what the window said.

**Before the first piece:** twice the file's size and 1 GB have to be free, for this file, the copy in the song and what always stays free. More bytes than announced end it. Fewer never become `read`.

**The name** is cut to its last part and cleaned, as an agent's is.

## The edit

One new action: `{ do: "add_sample"; as?: MadeUp; file: string }`.

- `file` is what `read` gave. dawai still has the rest, such as the length and the note, so the window doesn't send it back, and can't get it wrong.
- What's made is what an agent's `{"add": "sample", "file": …}` makes: a free name, the tempo in the file's name, the loop. Use the same code. `link` can't use `tools`, so `dawai` hands it over.
- If the song has that file already, `as` is the sample that's there, and no second one is made.
- The steps after it can use the sample at once: `add_sound` from #1009 with `"sample": "?sample"` makes one edit, and one undo.
- What was brought in is held while the file's connection is open. The window closes that once the edit is answered. If no edit used it, it goes.
- If the edit is refused, everything goes back as it was, as for agents.

**Its own tests, few,** for what could harm a file or the song:
- The sample is the same as that of the same file by its path.
- Cut off in the middle, and cancelled while it's being read: nothing is left, and the song is unchanged.
- The disk is too full. More bytes come than were announced.
- A wrong secret, and a page that may not.
- A Pause during a large file is answered as fast as without one.

**Must stay true**
- The person's file is only read, and dawai never learns where it is.
- Nothing of a file that didn't come in is in the song's folder.
- Nothing waits for the disk on the song's thread or the audio thread.

**Checks:** `./check quick` by the builder, the full check by the reviewer. Up to five planted faults, only where a mistake would leave something behind or go unnoticed. `VERSION` goes up if the rule beside it asks for that.

**If something here turns out wrong:** say so here and ask architect-3, or the chief architect about the connection.

**Needs:** nothing that isn't in main. #1009 changes `actions.rs` and `messages.ts` too, so it's easier after that one.

**Builder: opus.** It's core, and it handles people's files. **Yes:** the chief architect's.

Checked against main at 304be8a5, by reading. Nothing was run.

Part of #2.
