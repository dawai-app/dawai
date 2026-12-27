# Folders of your own in the browser

**DRAFT.** The owner answered its two questions on 27 December 2026: agents may look through these folders too, "as a second step", and nothing is tried on the owner's Mac: "No, find out from the first copy". Written that day for [#1803](https://github.com/dawai-app/dawai/issues/1803), from main at 6b754254. Nothing was run, and no folder on the owner's Mac was opened.

After each answer about macOS: **[Apple]** its documentation says so, **[others]** people report it, **[guess]** nobody I found says it. What the last two come to shows in the first copy (part 8). Apple's forum wouldn't open for me, so what its engineers say there I only know from search excerpts, and it counts as [others].

**In short:** you pick a folder in the Mac's own dialog. dawai reads it when you open it in the browser, never by itself. The Mac may ask you once for each kind of place, and most likely again after each new copy of dawai.

## 1. When macOS asks

- **Places:** Documents, Desktop, Downloads, iCloud Drive, network disks and removable disks [Apple: [security guide](https://support.apple.com/guide/security/secddd1d86a6/web)]. Not for others, such as a folder of your own in Music [guess].
- **Picking counts as a yes** for a file chosen in the Mac's dialog, "right away and any time in the future" [Apple: [Documents](https://developer.apple.com/documentation/bundleresources/information-property-list/nsdocumentsfolderusagedescription)]. Apple only says it of files. For a folder and the files in it, [others](https://eclecticlight.co/2026/04/20/privacy-how-locations-are-protected/) saw it work, and saw it [forgotten when the Mac restarts](https://eclecticlight.co/2026/04/21/the-macl-extended-attribute/). Folders inside it: [guess].
- **How often:** without such a yes it asks the first time, once for each kind of place, and remembers the answer [Apple, same page].
- **After a new copy: expect it to ask again.** We sign with `--sign -`, which ties the app's identity to that exact version, so macOS can't tell that the next one is the same app [Apple: [TN3127](https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements), whose example is the microphone]. For folders: [others].
- **Who is asked for:** "dawai", the app. macOS goes from a program to the app that started it [[others](https://www.qt.io/blog/the-curious-case-of-the-responsible-process)]. Two doubts [guess]: whether a pick in the window's dialog also counts for `dawai-program`, which does the reading, and what happens after the window crashed and `dawai-program` played on.

**Pick: count on none of the yeses.** dawai just reads, and if macOS asks, it asks. So a wrong guess here costs one question more, not a new design.

**Choice: how we sign**

| | What it costs |
|---|---|
| **As now (pick)** | Questions again after a new copy, one for each kind of place |
| A certificate made on this Mac | No money. A key in the owner's keychain to look after, and our rule against a lasting signature changes. It should keep the answers [others] |
| Apple's developer account | Money each year, so only the owner decides. Keeps the answers [Apple, TN3127] |

## 2. When the answer is no

- The folder stays in the list and says: "The Mac doesn't let dawai read this folder. Allow it in System Settings, under Privacy & Security, Files & Folders. Then press Look again." The same if a yes is taken back later.
- dawai doesn't try again until you press that, and macOS doesn't ask twice [Apple]. The other folders go on.
- While macOS waits for your answer, only the reading thread waits [guess]. After 2 seconds the row says "Waiting for the Mac. It may be asking you something."
- A picked folder may stay readable although Settings says no, until the Mac restarts [[others](https://eclecticlight.co/2026/04/20/privacy-how-locations-are-protected/)]. To be sure, remove it from the browser: dawai then never reads it.

## 3. dawai only reads there

- **One small module touches these folders.** It can list a folder, look at a file and open one to read, and has nothing that writes. It never gives a path to other code, only an open file, and that only on the thread that's set to never fetch: another thread reading it would change when it was last read. A folder picked for exports is another type, so the two can't be mixed up.
- **iCloud:** the reading thread first tells macOS never to fetch, with `setiopolicy_np` [Apple: [TN3150](https://developer.apple.com/documentation/technotes/tn3150-getting-ready-for-data-less-files)]. Looking at the mark for "only online", as `open_named` does, isn't enough: listing a folder that's only online fetches it too [Apple, same page]. If macOS refuses the setting, nothing is read. Such files are listed as "Only online". A folder that's only online says so too, and can't be opened.
- **What macOS does itself:** it can put a hidden mark of its own on what you pick (`com.apple.macl`) [others]. dawai can't prevent that, so the owner is told "dawai changes nothing", not "nothing changes". The time a file was last read stays as it was: a second setting of the same kind [Apple: [its manual page](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/man/man3/getiopolicy_np.3)].
- **Tests:** one that the module can't write: all it offers is to list, to look and to open for reading, and what it opens refuses a write. And a tree of files is the same before and after, by name, contents and times.

## 4. Choosing a folder

- **The Mac app opens the dialog,** on its window, with Electron's `showOpenDialog`. It opens in Music the first time, then where the last pick was. macOS remembers that itself, so the app keeps no path [guess]. A window that isn't in the Mac app has no "+ Folder…" button.
- **The way of the path:** the page asks the app with `POST /pick`, as it does `/start`, and says only what for: `browse` or `exports`. The app gives the path to dawai itself, over the port it already uses. dawai answers with a number, and only that goes to the page.
- **A secret of its own:** the page knows `window_secret`, so with that alone a page could send any path. `running.json` gets a second one, `app_secret`, that `/where` never gives out. Only it may bring a path. A connection with it can bring a picked folder and do nothing else that a window or an agent can.
- **#186 uses the same,** with `exports`. That folder may be written to, one for `browse` never.
- **Refused, with why:** the Mac's own disk as a whole, the home folder and `Library`, because reading them would bring question after question. In `Library`, iCloud Drive is fine. For `browse` so are `Library/CloudStorage`, where Dropbox and Google Drive are on newer Macs, and `Library/Audio`, where Apple Loops are: musicians keep sounds in both. dawai fetches nothing from any of them, and what's only online says so. For `exports` those two stay refused until #186 decides. For `exports` also the other app's folders, by `folders::ours`. For `browse` those are allowed: the owner said dawai may read sound files there (see `open_named`).

## 5. Where the list is, and what the window gets

- **`folders.json` beside `person.json`,** readable only by this user: each folder's number, name and path. Never in a song. dawai looks at none of them when it starts. Each goes through the refusals of part 4 again whenever it's read, and a link that has come in its place isn't followed, because nobody picked that. If the file is broken it's set aside as `folders.json.damaged`, and dawai begins with an empty list and says so. What's in a folder isn't saved: it's read again.
- **The window gets** the first 200 rows and how many there are, and more as you scroll. So 50,000 names never go over the connection. For each file: a number, its name, which folder it's in (also a number), whether it's only online, and a length once known. Numbers of files last until dawai quits, and are never used twice. A file that's still there after "Look again" keeps its own.
- **Length:** only for rows on the screen, and only WAV, AIFF and FLAC, which say it at their start. Some MP3s must be read through, so they have none until they're played.
- **Agents aren't in the first step.** They come second (#1813), after #1810: the owner said "Yes, as a second step". They see only folders you've added, by name and never by path, and only read. They can't add a folder, or have one read that isn't read yet. `find` asks the same search as the window.

## 6. Looking through them

- **When:** when you open a folder in the browser, and at "Look again". Never at the start of dawai: after a restart or a new copy, a question from macOS would come out of nowhere, perhaps in the middle of a song.
- **First only names,** by their endings (WAV, AIFF, FLAC, MP3, M4A), and the first rows show while the rest is still being read. No file is opened. A folder's own sounds come first, by name as in Finder, and then the folders in it, each the same way. So no row jumps while more come. At "Look again" the old rows stay until all is read.
- **Searching:** dawai does it, on the reading side, never on the song's thread or in the window. The window sends some text, and a folder if it's only about that one, and gets rows and a count as in part 5. Each word has to be in the sound's name or in that of the folder it lies in, so "kicks" also finds `01.wav` in `Kicks`. Capitals and accents make no difference.
- **The search covers the folders read since dawai started.** For the others it says "2 folders aren't read yet", with a button, "Read them". So the Mac's question still only follows a press of yours.
- **Later, if wanted:** keeping the names between starts, so that the search is whole at once. It costs a file with the names of all your sounds in dawai's own folder, a few MB, and names that may be out of date until a folder is read again. It's an addition and changes nothing here.
- **Left out:** hidden files, and folders the Mac shows as one thing, such as apps, photo libraries and `.dawai` songs. Those go by the ending of their name, from a list in `library.rs`.
- **Links aren't followed,** so nothing goes round and nothing leads out of the folder you picked. It costs those who sort with links. The folder says how many were left out.
- **Limits:** 50,000 sounds and 20 folders deep for each folder you add. Past that it says "Only the first 50,000 are listed." My estimate is under 10 MB for that many.
- **A disk that hangs:** nobody waits for the reading thread, not the song, the window, saving or quitting. After 10 seconds without a sign the row says "This disk isn't answering", and another thread takes the other folders. The stuck one isn't tried again until it comes back, nor is any file in it opened, and there are four at most. While all four are stuck, other folders wait too, and say so.
- **Unplugged or gone:** "This folder isn't there now." It stays in the list, and works again once it's back.
- **New files, the choice:** looking again when it's opened (pick), or having macOS tell us (FSEvents). Apple calls that list [advisory](https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/UsingtheFSEventsFramework/UsingtheFSEventsFramework.html), so we'd need to look again anyway. The pick costs this: a file added while the folder is open shows only after "Look again".
- **While music plays:** the thread gives way, by `mac::gives_way`, and does nothing on the song's or the sound's thread but hand over finished pieces. I expect no dropouts. It's measured on GitHub's Mac, as far as that goes without a sound device.

## 7. Hearing and using a file (C-B2, C-B3)

Both begin with a number. The module of part 3 gives an open file, or says why not: gone, only online, not allowed.
- **Hearing** reads its first 30 seconds into memory, on a thread that may hang, and then plays it as a guest ([core.md](../../core.md), "Trying something out"). It's `try_sound` with `in_folder`.
- **Using** is as with a dropped file: copied into the song, then one ordinary edit. So a song never needs the folder again. The window says only the sound's number, on a connection like the one for a dropped file.
  - **The reading thread only hands over pieces,** to that connection's thread, which writes them where a dropped file's pieces wait and then calls `bring_in`. Not `bring_in` on the original itself: it holds the song's recordings while it copies, so a disk that hangs there would hold up every other one and leave half a file in the song's folder. It costs writing the file twice.
  - **Taking the folder out of the list** stops one that's on its way. A file that changes while it's read is refused.

## 8. The tickets

Each needs the chief architect's yes. The last needs a designer's too.

| | What | Files |
|---|---|---|
| **C-B1a** | Reading a folder: the module, the limits, never fetching, a disk that hangs (#1807). Opus | new `crates/dawai/src/library.rs`, `crates/song/src/folders.rs`, new `crates/mac/src/only_reads.rs` |
| **C-B1b** | Picking: the dialog, `/pick`, `app_secret`. A reason for iCloud's question, which `build.ts` lacks (`NSFileProviderDomainUsageDescription`). Opus | `app/shell/main.ts`, `program.ts`, `build.ts`, `crates/dawai/src/main.rs`, `crates/link/src/windows.rs` |
| **C-B1c** | The list, the search and their messages: `folders.json`, numbers, lengths. Opus | `crates/dawai/src/library.rs`, `crates/link/src/`, `app/link/messages.ts` |
| **B4** | The rows and the search in the browser, with every sentence above. Sonnet | `app/views/sounds.tsx` |

C-B1a and C-B1b can go side by side, then C-B1c, then B4. C-B2 and C-B3 come after C-B1c.

**What the first copy will show.** Nothing is tried on the owner's Mac before it, and no copy's round asks for a permission or picks a folder. So these stay open until the owner uses it:
1. Does macOS ask for a folder in Documents that was picked in the dialog, and in whose name? And for the folders inside it?
2. Does it ask again after quitting dawai, after restarting the Mac, and with a new copy?
3. After "Don't Allow", does "Look again" work once it's allowed in Settings? Also with a new copy, where Settings may still show the old answer.
4. After the window crashed and `dawai-program` played on, can it still read?
5. Do files and folders that are only online stay only online?

**Tried instead, before that**
- **On Linux:** the reading, the limits, links and the search on made-up folders. A pretend disk that hangs, is unplugged or says no, and a pretend question that nobody answers: the song plays on, and dawai saves and quits.
- **On GitHub's Mac:** that macOS takes both settings of part 3, that a tree of files is the same afterwards, and how long 20,000 files take.
- **Neither can show** macOS's own question, or a file that's really only in iCloud.

## 9. For the notes of the first copy with folders

> **New: your own folders in the browser.** In the browser, choose Folders, then "+ Folder…", and pick a folder. dawai lists the sounds in it. It only reads there: it never changes, moves or adds a file, and never downloads anything from iCloud.
>
> **The Mac may ask you something.** When you open a folder in Documents, Desktop, Downloads, iCloud Drive or on another disk, the Mac may ask whether dawai may read there. Press "Allow" if you picked that folder. It may ask once for each of these places, and probably again after each new copy of dawai. That's harmless.
>
> **If you pressed "Don't Allow":** the folder stays in the list and says that it can't be read. Nothing else in dawai changes. To allow it after all, open System Settings, then Privacy & Security, then Files & Folders, and switch on that place under dawai. Then press "Look again" in the browser. If it still says no, quit dawai and open it again.
>
> **This is the first time it runs on a real Mac.** If the Mac asks more often than this, or a folder stays empty although you allowed it, tell us which place it was in.
