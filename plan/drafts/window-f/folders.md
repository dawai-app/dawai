# Folders of your own in the browser

**DRAFT, and nothing gets built from it until the owner has heard about it** (the last part). 27 December 2026, for [#1803](https://github.com/dawai-app/dawai/issues/1803), from main at 6b754254. Nothing was run, and no folder on the owner's Mac was opened.

After each answer about macOS: **[Apple]** its documentation says so, **[others]** people report it, **[guess]** nobody I found says it. The last two are for the Tester. Apple's forum wouldn't open for me, so what its engineers say there I only know from search excerpts, and it counts as [others].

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

- **One small module touches these folders.** It can list a folder, look at a file and open one to read, and has nothing that writes. It never gives a path to other code, only an open file. A folder picked for exports is another type, so the two can't be mixed up.
- **iCloud:** the reading thread first tells macOS never to fetch, with `setiopolicy_np` [Apple: [TN3150](https://developer.apple.com/documentation/technotes/tn3150-getting-ready-for-data-less-files)]. Looking at the mark for "only online", as `open_named` does, isn't enough: listing a folder that's only online fetches it too [Apple, same page]. If macOS refuses the setting, nothing is read. Such files are listed as "Only online". A folder that's only online says so too, and can't be opened.
- **What macOS does itself:** it can put a hidden mark of its own on what you pick (`com.apple.macl`) [others]. dawai can't prevent that, so the owner is told "dawai changes nothing", not "nothing changes". The time a file was last read stays as it was: a second setting of the same kind [Apple: [its manual page](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/man/man3/getiopolicy_np.3)].
- **Tests:** one that the module can't write: all it offers is to list, to look and to open for reading, and what it opens refuses a write. And a tree of files is the same before and after, by name, contents and times.

## 4. Choosing a folder

- **The Mac app opens the dialog,** on its window, with Electron's `showOpenDialog`. It opens in Music the first time, then where the last pick was. A window that isn't in the Mac app has no "Add folder…" button.
- **The way of the path:** the page asks the app with `POST /pick`, as it does `/start`, and says only what for: `browse` or `exports`. The app gives the path to dawai itself, over the port it already uses. dawai answers with a number, and only that goes to the page.
- **A secret of its own:** the page knows `window_secret`, so with that alone a page could send any path. `running.json` gets a second one, `app_secret`, that `/where` never gives out. Only it may bring a path. A connection with it can bring a picked folder and do nothing else that a window or an agent can.
- **#186 uses the same,** with `exports`. That folder may be written to, one for `browse` never.
- **Refused, with why:** the Mac's own disk as a whole, the home folder and `Library` (but not iCloud Drive), because reading them would bring question after question. For `exports` also the other app's folders, by `folders::ours`. For `browse` those are allowed: the owner said dawai may read sound files there (see `open_named`).

## 5. Where the list is, and what the window gets

- **`folders.json` beside `person.json`,** readable only by this user: each folder's number, name and path. Never in a song. What's in a folder isn't saved: it's read again.
- **The window gets** the first 200 rows and how many there are, and more as you scroll. So 50,000 names never go over the connection. For each file: a number, its name, which folder it's in (also a number), whether it's only online, and a length once known. Numbers of files last until dawai quits, and are never used twice.
- **Length:** only for rows on the screen, and only WAV, AIFF and FLAC, which say it at their start. Some MP3s must be read through, so they have none until they're played.
- **Agents aren't in the first step.** Whether they may look through these folders is a question for the owner (part 9). Nothing here stands in the way of a yes: `find` could ask the same search as the window.

## 6. Looking through them

- **When:** when you open a folder in the browser, and at "Look again". Never at the start of dawai: after a restart or a new copy, a question from macOS would come out of nowhere, perhaps in the middle of a song.
- **First only names,** by their endings (WAV, AIFF, FLAC, MP3, M4A), and the first rows show while the rest is still being read. No file is opened.
- **Searching:** dawai does it, on the reading side, never on the song's thread or in the window. The window sends some text, and a folder if it's only about that one, and gets rows and a count as in part 5.
- **The search covers the folders read since dawai started.** For the others it says "2 folders aren't read yet", with a button, "Read them". So the Mac's question still only follows a press of yours.
- **Later, if wanted:** keeping the names between starts, so that the search is whole at once. It costs a file with the names of all your sounds in dawai's own folder, a few MB, and names that may be out of date until a folder is read again. It's an addition and changes nothing here.
- **Left out:** hidden files, and folders the Mac shows as one thing, such as apps, photo libraries and `.dawai` songs.
- **Links aren't followed,** so nothing goes round and nothing leads out of the folder you picked. It costs those who sort with links. The folder says how many were left out.
- **Limits:** 50,000 sounds and 20 folders deep for each folder you add. Past that it says "Only the first 50,000 are listed." My estimate is under 10 MB for that many.
- **A disk that hangs:** nobody waits for the reading thread, not the song, the window, saving or quitting. After 10 seconds without a sign the row says "This disk isn't answering", and another thread takes the other folders. The stuck one isn't tried again until it comes back, and there are four at most.
- **Unplugged or gone:** "This folder isn't there now." It stays in the list, and works again once it's back.
- **New files, the choice:** looking again when it's opened (pick), or having macOS tell us (FSEvents). Apple calls that list [advisory](https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/UsingtheFSEventsFramework/UsingtheFSEventsFramework.html), so we'd need to look again anyway. The pick costs this: a file added while the folder is open shows only after "Look again".
- **While music plays:** the thread gives way, by `mac::gives_way`, and does nothing on the song's or the sound's thread but hand over finished pieces. I expect no dropouts. The Tester measures it.

## 7. Hearing and using a file (C-B2, C-B3)

Both begin with a number. The module of part 3 gives an open file, or says why not: gone, only online, not allowed.
- **Hearing** reads it piece by piece, on a thread that may hang.
- **Using** hands it to `bring_in`, as a dropped file: copied into the song, then one ordinary edit. So a song never needs the folder again.

## 8. The tickets

Each needs the chief architect's yes. The last needs a designer's too.

| | What | Files | The Tester |
|---|---|---|---|
| **C-B1a** | Reading a folder: the module, the limits, never fetching, a disk that hangs. Opus | new `crates/dawai/src/library.rs`, `crates/song/src/folders.rs`, new `crates/mac/src/only_reads.rs` | iCloud: nothing is fetched |
| **C-B1b** | Picking: the dialog, `/pick`, `app_secret`. A reason for iCloud's question, which `build.ts` lacks (`NSFileProviderDomainUsageDescription`). Opus | `app/shell/main.ts`, `program.ts`, `build.ts`, `crates/dawai/src/main.rs`, `crates/link/src/windows.rs` | All of the list below |
| **C-B1c** | The list, the search and their messages: `folders.json`, numbers, lengths. Opus | `crates/dawai/src/library.rs`, `crates/link/src/`, `app/link/messages.ts` | 20,000 files while a song plays |
| **B4** | The rows and the search in the browser, with every sentence above. Sonnet | `app/views/sounds.tsx` | One look |

C-B1a and C-B1b can go side by side, then C-B1c, then B4. C-B2 and C-B3 come after C-B1c.

**For the Tester,** with a try's app (it has an id of its own), made-up files and folders made for it:
1. Pick a folder in Documents. Does macOS ask, and in whose name? And for the folders inside it?
2. The same after quitting dawai, after restarting the Mac, and with a newly built copy.
3. Say no. Is it `EPERM`, and does "Look again" work after allowing it in Settings? Also with a new copy, where Settings may still show the old answer.
4. While the question is open: does the music go on, and does dawai quit?
5. End the window's process by force and open the app again, so that `dawai-program` played on. Can it still read?
6. Files and a folder that are only online: listed, and still only online afterwards.
7. A folder outside the places in part 1, an external disk, and a network disk that's cut off while it's read.

1 to 3 matter most, and a small throwaway app can answer them before C-B1b is built.

## 9. What to tell the owner first

> You'll be able to add folders of your own to dawai's browser. You pick each one in the Mac's usual dialog, and dawai lists the sounds in it.
>
> dawai only reads there. It never changes, moves or adds a file, and never downloads anything from iCloud: what's only online is shown as that.
>
> For Documents, Desktop, Downloads, iCloud Drive and other disks, the Mac may ask whether dawai may read there. It's the Mac asking, and "Allow" is right if you picked that folder. If you say no, the folders you picked in that place stay empty, and you can change it in System Settings.
>
> It will probably ask again after each new copy of dawai, because our copies aren't registered with Apple. That's harmless. If it gets annoying, there are ways to stop it, and one of them costs money, so you'd decide that.
>
> One question for you: should agents be able to look through these folders too? They could then find sounds there for you, and they'd see the names of the files in them. Today they can already add a sound file if they're told where it is.
