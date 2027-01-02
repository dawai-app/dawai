# The seven tools

Exactly what each tool accepts and returns. The ideas are in [agents.md](agents.md). The chief architect settled this on 22 December 2026, after working the five jobs through with fresh agents.

**What agents are told** is in `crates/tools/src/tools.json`, one introduction and seven descriptions, and in the help pages beside it. Those words count, and this page has to match them. The first ones, from the trial, are in [evidence](evidence/experiments/seven-tools/tools.json).

## Rules for all seven

- **Text in, text out.** A reply is plain text, written to be read by an agent that has nothing else. It's never JSON.
- **A refusal is an MCP error result with two parts:** what was wrong, and what to do instead, with the right names listed. For an edit it also gives the step, and "Nothing was changed."
- **An unknown field is refused,** with the ones that exist. So is a value outside its range.
- **Replies say what isn't obvious.** A new clip in the grid isn't playing yet. Removing what's playing leaves the track silent. A launched clip is covering the song. Fresh agents got each of these wrong until the reply said so.
- **All the descriptions together stay under 3,500 tokens,** because every agent carries them all the time. Each tool's stays under 4,096 characters, because that's where Claude Code cuts it off, and so does the introduction. A check counts both, with four characters to a token. It was 3,000 until 24 December 2026. With `cue`, `project`, recording and the note tools it was full, and cutting further would have taken out what keeps a first edit from being refused. It isn't raised again for each new tool: the next one after launching clips and the grid makes room first.
- **A reply stays under 8,000 characters.** A longer one is cut at a whole item, and says what's missing and which call shows it. In [an outline](#look), clips go first, and then tracks get one short line each.
- A call answers within a second, except `look` with a `wait`, `hear`, `project` when it exports, and `edit` when it brings in a sound file, renders a sample or finds the hits in one. None takes over 50 seconds. If an export isn't done by then, the reply says so, and `project` with `list` shows how far it is.

### Who's asking

- **`me` is the agent's name.** Its first `look`, without `me`, gives it a free one. Every call after that passes it. `find` works without it, and anything else is refused.
- **Asking for a name with `look` gets it,** new or old. That's how an agent comes back after its memory is cleared, or takes a name the person gives it. If the name was last used between one and ten minutes ago, the reply says so, and how to get another. Under a minute it doesn't, because an agent at work passes its name every time. A person's name is refused, and so is "You", which is what the window calls the person.
- **Another name is another agent,** with its own edits to undo. If Juniper asks for "Bassist", Juniper's edits stay Juniper's, and passing `Juniper` still works.
- If a person renames an agent, its old name goes on working. Nobody else can take it.
- **Someone is here** if they're a person with the window open, or an agent that called a tool in the last ten minutes or has something waiting or running.
- An agent could claim another's name. dawai trusts them not to.

### Names

| Written | Means |
|---|---|
| `bass` | a track, a macro, a player, a row, a sample or a section |
| `bass/filter` | a node on a track, wherever it is in the patch, in a rack or not |
| `bass/Growl`, `bass/Dirt` | a [rack](song-format.md#racks) on a track, and a knob of one: a rack's macro goes by its track and its name |
| `break/3` | the third slice of a sample |
| `bass/Answer` | a clip. If several share the name, the one in the grid |
| `bass@17` | the timeline clip that starts in bar 17, or else the one playing there. `bass@17\|3` if two start in that bar |
| `section@33`, `tempo@33`, `signature@33` | the one that starts at that bar |
| `bass/filter.cutoff`, `bass.level`, `song.key` | a setting. A macro's name alone is its knob: `energy`. `song.tempo` is the tempo at the start, and the reply says if there are others |
| `n12` | anything, by its id |

- Capitals don't matter. **If a name still fits two things, it's refused, and the reply lists both with their ids.** It never guesses. A track and a section can have one name. Alone it means the track, and the section goes by its bar, `section@33`. `remove` and `.name` ask which. **Only what can stand in that place counts:** a track or a sample before `/`, a track before `@`, and after a dot only what has that part. So `drums.level` is the track, also when a row is called Drums, and `pads/panes.cutoff` is the node, also when a clip is called Panes. Launching and writing notes take the clip, and `connect` and `after` the node.
- **In the song a name can be anything, and can repeat.** `look` always shows ids, and an id always works, but for `main` (see below). A name with `/`, `.`, `@` or `|` in it can only be reached by its id.
- **An agent can't make a name that would be unclear:** one that a track, macro, player, row, sample or section already has (but a section can share its name with a row, a track or another section), one with those marks, one shaped like an id, or a word dawai uses (`song`, `main`, `in`, `out`, `set`, `none`, `section`, `tempo`, `signature`, and the words `look` takes in `at`). **On a track those words are ordinary names,** all but `in` and `out`, because what's on a track is always written with it: `strings/main`. If a person made one of the others, the word means dawai's. Only `main` doesn't, because people do call things Main: while something else that goes by its name alone has that name, `main` is refused, and the reply lists them all and says what to write for the final mix, such as `Master`. If the final mix's own name isn't clear, `main` still means it. Where `main` is written, what can't stand there doesn't count either.
- **On one track a clip and a node, or a rack, can share a name,** and the edit that makes the second says so, with both ids. Otherwise a node or a clip can't get a name that something else on its track has already. Only a copied clip keeps its name: `bass@17` tells them apart. A copied node gets the next free number if another node has its name.
- **Names dawai makes itself are always free ones on that track:** the type's name, or for a send the name of the track it goes to, and with the next number if that's taken, such as `Filter 2`.
- Every track has `level`, `pan` and `mute`. A clip has `loop`, `for` and `from`, and a grid clip a `signature`. A node has `on`. A player has `code`. Everything has a `name`. They're set like any setting, and so is any other field in the [song format](song-format.md#the-kinds), by its name there, such as `bass.colour`, `bass.order`, or `section@33.at` to move a section. A sample's `file` gives it another recording. `none` empties what can be empty: `song.key`, `song.aim`, `song.end`, or a setting that holds a recording. `song.aim` is a loudness, `-9 LUFS` or `-9`. `song.end` is a place, `65|1`: [where the song ends](song-format.md#the-songs-end). Whoever puts a clip after it, or moves one there, is told that it isn't heard. `song.about` is the [text about the song](#the-text-about-the-song), and an edit replaces all of it: `none`, or an empty text, takes it away. Three things can't be set: what a thing belongs to, a node's `is` (use `swap`), and what dawai fills in itself, such as a player's `by` or a sample's `rate`.

### Values, places and notes

- Values take the units in [node-files.md](node-files.md#the-description): `400 Hz`, `1.2 kHz`, `-6 dB`, `off`, `35 %`, `120 ms`, `2 beats`, `4:1`, `C2`. A plain number is in the setting's own unit. A setting in Hz takes a note too, such as `A2`, and is kept in Hz. Replies show the note beside a value within 3 cents of one: `43.6535 Hz (F1)`. A curve's points don't.
- A place is `bar|beat`, both from 1. On the timeline a bar is the song's. In a clip, bars count from the clip's start.
- **A beat is the signature's bottom number in places, note lengths, `loop`, `for` and `over`.** In 7/8, a note of length 1 is an eighth. **In a setting it's always a quarter note:** an LFO's `2 beats` is the same in any signature.
- A timeline clip keeps the signature the song has where it starts. A grid clip has its own, or the song's first if it has none.
- **A note is one line: start, pitch, length, velocity.** `2|3.5 Ab1 .5 v96`. Velocity can be left out, and is then 96. `1/3` and `1+1/3` work. On a track with rows, a row's name can be the pitch. dawai spells a note the way the song's key does: `Ab` in F minor, `F#` in E minor. It reads both in every key.
- **A grid is one line for each row, with one pair of lines `|` for each bar:** `kick |x...x...x...x...|x...x...x..x.x..|`. `x` is 96, `X` is 120 and `o` is 60. A bar has a step for each sixteenth, so 16 in 4/4 and 14 in 7/8, or any other number of equal steps, such as 12 for triplets. With `bars`, the first bar of a grid is the first of those bars. Notes give their own bar. Agents can write either. dawai always replies with notes. A hit is as long as its step, and `.` is the only rest. A line is for a row or a pitch, and each has one line, so bars aren't piled onto the first by mistake. A grid and single notes can be in one text, and a grid isn't repeated. When a bar's steps aren't sixteenths, the reply says so.
- A length is `4 bars` or `2 beats`. A stretch is `17-24`, with both ends in it. **When it's about a clip it's the clip's own bars, otherwise the timeline's.** That holds for `look`, `edit` and `hear`.

### When

Without `when`, a change lands on the next bar. The moments are in [core.md](core.md#when-changes-land). **Every reply to `edit`, `cue` and `undo` starts with the change's number and when it will be heard:** `#415 lands at bar 33, in 1.97 s.` Nothing in a try has a number. `loop` is the next time the longest thing that's going round comes back to its start: the bars that loop, or a launched clip. With nothing going round it's `4 bars`.

## `look`

| Accepts | |
|---|---|
| `at` | A list of things to read in full: any name above, or `macros`, `samples`, `players`, `waiting`. And `now`, which is [the start of an outline](#now) |
| `bars` | Only these bars, of clips and curves |
| `try` | One of your private tries, instead of the song |
| `wait` | Up to 50 seconds, until someone else changes something, a change of the agent's own lands, a ramp ends or a player fails. The reply says which, or that nobody changed anything. One that landed since the agent's last call is told at once, and only once |

`wait` ends when someone else changes something, when an edit, undo or cue of the agent's own lands (not a cue with a ramp: then when the ramp ends), or when a ramp or player of the agent's own ends. One that landed before the `look` came is told at once. There's no `log` to read: what others changed is in the outline, and an agent's own numbers are in its replies. **`try` with `at` reads those things as they are in the try. Without `at` it lists the try's edits,** and which don't fit now. None of that counts as having seen the song, and it can't `wait`.

**Without `at` it gives an outline,** in this order:

1. Tempo, key, signature, whether it's playing and where, which nodes failed while it played and are switched off, and who is here. `look` at such a node, or at its track, says why. Where the last clip ends is there too, and [the song's end](song-format.md#the-songs-end) if one is set, with whether that cuts anything. While this Mac can hardly keep up, or the sound is breaking up, it says so, and which tracks use the most if it's because of the song. Right after whether it's playing comes **which whole bars were played since the agent's last change:** "Since your last change, #41, these bars were played: 17-24." That's its edit or undo that landed last and isn't undone. It says "played" and never "heard", because dawai can't know whether anyone was there, or whether the Mac's own volume was down. **Then comes Volume, in a line of its own,** apart from every level in the song: "Volume on this Mac: -24 dB. It's only what the person hears here. You can't change it." It says so if it's off, if dawai was started muted, or if it has no sound at all. **No tool can move it:** an agent that tries is told whose it is and to ask them, unless something in the song is called Volume. `hear` measures the song and never counts it.
2. **What others changed since this agent last looked,** one line each: its number, who, the title they gave, and what it did in dawai's own words, such as `Bass/Loop: 4 notes → 16`. Of up to 12 notes it says what each was and is. The title of an undo is in words for people, such as “30 % left”, so it also gets the name and the values as `edit` takes them.
3. What's playing from the grid, ramps, what's held and by whom, solo, players running, what's waiting to land, and the agent's own tries.
4. Macros, sections, rows and samples.
5. Each track: its nodes in the order sound goes through them, what moves what, which settings have a curve, where it sends to, what triggers it, its level, and whether it's following the timeline, playing from the grid, or stopped. Then its clips.

**An outline that's too long still names every track.** First the clips go: each track then says how many it has. Then tracks get one short line each, as many as it takes: what it plays if that isn't the timeline, level, muted or soloed, how many clips, and what's wrong, which is a node that failed or why it's silent. Those that nobody else has changed since the last look are shortened first, the last ones before the earlier. The tracks stay in the song's order, and a line at the end says how to read one in full. Only when even short lines are too long, with about a hundred tracks, are the last ones only named. **A short line shows nothing in full,** so it never counts as having seen the track.

#### Now

**`look` with `at: ["now"]`** is for an agent that only needs what's changed, what's playing and what's waiting. It's points 1 to 3 above, with a line for each track that doesn't play the timeline: no macros, sections, rows, samples, tracks or clips. It has the text about the song neither, only a line when there's one the agent hasn't read as it is now, and it doesn't count as having read it. What others changed counts as seen as in the outline, only for what's listed, and nothing else does. It goes with `wait`, and with other names, such as `["now", "bass"]`: then it comes first, and the rest is as without it, the text about the song too. `bars` changes nothing for it. A `try` isn't playing, so it's refused there.

**Recordings that can't be heard have a line near the top,** for as long as that's so: "These samples can't be heard: break (missing) and pad (can't be read)." It names five at most. If one is missing, it says to ask the person where the file is and to bring it in again: the same file is heard again wherever the missing one was used. Those that are still loading have a line of their own. `look` at a sample says what's wrong with it, with the reader's reason or how much memory it needs, and that what plays it is silent.

**It also says what the person has chosen in the window,** in one line after who's soloed, so that an agent knows what they mean by "this": `The person has Bass@17 chosen. If they say "this" or "here", it's probably that. By itself it doesn't ask you to change anything.`

- **It's the narrowest thing that's chosen on screen:** notes, clips or bars in Song, the open clip in Clips, a box, or else the track. Of a box and a clip, it's the one that was chosen last. Names and bars are the ones `edit` takes, so of notes it's the clip's own bars. After three names it says how many more, and after five minutes since when.
- **It only tells.** No tool takes it, and an agent can't change it.
- There's no line before the person has chosen something themselves, and none once all of it is gone from the song. What the window picks after an edit doesn't count.
- It's what the window that said something last has chosen, until that window closes or another song opens. It's never saved, isn't in the log, and doesn't end a `wait`.

**A value is shown as it is now.** If that isn't what the song has stored, both are given: `57 % now (held by Robin; 35 % in the song)`.

- A setting that several things move shows the total, and names them: `44 % now (moved by Energy; 20 % in the song)`.
- One that's still to land says so: `-3 dB now, -9 dB from bar 33 (#415)`.
- **With `at`, each thing is shown once,** also when it's asked for by itself and with its track.
- **With `at`, a setting gives its value, what moves it, and the points of its curves,** in the arrangement and in clips. They're written as `edit` takes them. A node gives every setting and what moves it. A clip gives its notes. A track gives both. **Clips in one reply with the same notes, loop length and signature give them once:** each later one has its own line, which says whose notes it has, and they count as read with that line. A different start in the loop is said on the line, and a clip's curves stay its own. **A player gives its code, which loop it's in, the notes it's playing in it, and each setting it moves.** Where something it gives isn't heard, it says why: another player, a hand, someone who gave the setting back, or a node that was swapped.

**What an agent has seen** is kept as one number, the newest change that was listed for it, with every older one listed too. Beside it, each thing that a reply showed in full has a number of its own. So looking at the bass never hides a change to the drums. A reply that was cut short counts only for what it showed. A change that's listed with "and 4 more" counts as seen: the agent was told who and what, and that there's more. A node read by itself doesn't say where its sound comes from or goes to, so the cables for that count as seen with its track. Everything from before an agent's first look at this song counts as seen. **An agent that makes a new song has seen it** as it is at that moment, so it can edit at once; what others change afterwards is refused as always. Not so for a song it copies or opens, nor for anyone else in the new one: they look first. An edit, or applying a try, from an agent of which nothing is known is refused for that before its steps are read. **When dawai has been restarted, one number is left of all this:** the oldest change the agent hadn't seen. Everything from there on counts as not seen, so it may be told something twice, but never misses anything. It's kept in the song's `people.json`. **If it isn't known,** such as in a song saved before there was such a file, an agent that comes back after a restart has to look before it can edit, and what others changed before the restart counts as seen only once a reply has shown it. The song keeps up to which change that is, so from then on the agent goes on from its number again.

**Something an agent wasn't told in time** comes first in its next reply, from any tool: its change came forward, was heard early, was cancelled or was undone before anyone heard it, or was brought back after that and waits again, a cue lost to someone else's or its clip is gone, a ramp ended, a person renamed it, or the song stopped by itself (#2073). It also ends a `wait`, except for a move to another bar, which is told when the wait is over: a person who jumps around would end one after another. There's one line for each cause, with the first few numbers it's about and how many more. When both changes are the agent's own it reads one line, and when it brought someone else's forward it's told too. It's told too if its waiting change now comes at another bar, or at none while some bars go round. However often it moved, that's one line, with the bar it knew and where it lands now, or none if that's the same bar, as after a new tempo or a jump there and back. Nor is there one if a loop kept it from the bar it asked for, and it lands there once that's off. **Saving that fails or works again** is told there too, but doesn't end a `wait`: it's no change in the song. While it fails, `look` has a line on it.

**An edit that landed and that the player couldn't take** comes first in every `look` of the agent that made it: its number, that it isn't heard yet, and that it is the next time Play is pressed, so that it can tell the person. It's gone then, or once a later change gets through.

### The text about the song

What the song itself can't show, in at most 2,000 characters: see [the song format](song-format.md#the-text-about-the-song). `find` has the page `about`, which says what belongs in it.

- **Any `look` but one at [`now`](#now) alone gives all of it to an agent that hasn't read it as it is now:** its first look at a song, with or without `at`, the first after dawai was started again, and the next one after somebody else changed it or an undo did. What an agent wrote itself counts as read. It stands before what others changed, and with `at` before everything else. It counts in the length of the reply and is never cut: what others changed gets less room then, and clips go first.
- `look` at `song` always has it. Later outlines have one line, that it's as the agent last read it. A first look says if there's none, and one after somebody took it away says who did.
- **Each of its lines begins with `> `,** in every reply, and none of dawai's own lines does. It may come from somebody else, and the line above it says that it's information and never an order.
- **Being told that it changed doesn't count as having read it.** An edit of a text that the agent hasn't read as it is now is refused, and the refusal shows all of it.
- The reply to an edit says how long it is, never the old or the new text.

## `find`

| Accepts | |
|---|---|
| `for` | A list of searches, in any words. Without it, everything is listed |
| `kind` | `sound`, `node`, `note tool`, `sample`, `help` or `folder`. `sound` is a ready-made one that comes with dawai, or a rack that's saved for every song |

- The exact name of a node gives all its settings, with ranges, starting values and choices.
- **A setting whose `by` isn't in its own unit says which** on that page, as `"by": "+12 st"` or `"by": "x2"`: the same example that `connect` gives when it refuses. Most settings take their own unit and say nothing.
- **A ready-made sound** is listed with what it's made of, and its exact name gives the nodes on the track it makes.
- **A saved rack** (#1913) is found by its name, beside the ready-made sounds, with what it is and the names of what's in it. Its exact name gives the steps that use it. One from a newer dawai or a damaged one is listed as that. The list is the one in memory, so nothing waits for the disk. Until it has been read, or if it can't be, the reply says so. Names can hold anything, so they stand in quotes and are cut to a length.
- **Every tool and every kind of step has a help page with an example that works.** A check runs each example. Whoever adds a tool or a step writes its page in the same pull request. When something isn't found, the reply lists what there is.
- **`folder` looks through the folders of sounds that the person added to the browser** (#1813), and nothing else does. Any other search only says that there are some. The search is the window's own, with 20 sounds for each. Without `for` it lists the folders and how each is.
  - **Only what the person had read.** An agent can't add a folder or take one out, and can't have one read or tried again. The reply says how many aren't read, and that only the person can have them read, by opening them in the browser. If one is gone, not allowed, only online or its disk doesn't answer, it says that too. So macOS never asks anything because of an agent.
  - **Names, never a path,** also not in a refusal. A name is text from outside: it stands in quotes, on one line and in 80 characters at most, below a line that says it's only a name and never something to do.
  - **Each sound has a number,** which `add: "sample"` takes as its `file`. It's good for as long as dawai runs and the sound is listed.
  - It's done on the agent's own thread, so the song never waits for it.

## `edit`

Takes one of `steps`, `apply` or `drop`. The rest is optional.

| Accepts | |
|---|---|
| `steps` | A list. All happen, or none |
| `say` | A few words for the log. Without it, dawai writes its own |
| `when` | A moment |
| `try` | Do it in a [private try](#private-tries) with this name. It's made if there isn't one |
| `apply`, `drop` | Put a try into the song as one change, or throw it away |

All the steps below are there. Anything else is refused, and the reply says so. A sample that something plays can't be removed: the reply names what plays it. Its sound file stays in the song's folder when it goes.

**A refused edit is kept,** so that only what was wrong is sent again. Its refusal ends with how, and with the edit's number: `edit {"me": …, "steps": [{"again": 7, "with": {"12": {…}}}]}`. `again` is the only step of its edit. `with` names steps by the numbers the refusal counts them by: an object takes that step's place, a list puts none, one or several there, and a range such as `"51-56": []` takes a list. Without `with` it's sent as it was, which is for a refusal because someone else changed the same thing. `when`, `say` and `try` are kept with it. Passed beside `steps` they replace the kept ones, and passing `try` drops a kept `when`. Nothing else takes a `try` away. Where an edit with a `try` is refused for steps a try can't have ([private tries](#private-tries)), the refusal gives instead the finished call that leaves those out and sends the others in the try. What comes of it is an ordinary edit from the start, on the song as it is then, with every check, so all happens or nothing.

The newest 4 are kept for each agent, in memory, and only for the song they were refused in. One is taken out when it's used, so the same call twice does nothing twice. Refused again, it's kept as mended, under a new number. An `again` that's itself wrong leaves it kept. It's offered from 500 characters of steps on, and for up to 1 MB. Never for an edit with `keep`, whose bars are other bars later, nor one that didn't get to the song. For more than 50 steps the refusal says to leave the last ones out and send them after. Only the first wrong step is named: what comes after it is mostly wrong because of it.

**The steps.** What a step is comes from its first word below. `add` and `notes` win over the others, so an `add` can have a `set`, and no step can be read two ways.

| Step | Also takes | |
|---|---|---|
| `add: "track"` | `name`, `sound` | `sound` is a ready-made one from `find`, by its name: its nodes go on the new track, to be changed like any others, and then `name` can be left out. **It's refused if nothing would come out of it at the end of the edit,** unless it only has effects, and a sound sent there would come out: no sources, clips or notes, and an effect that's joined on the way from where sound comes in to its `out` (one that gets sound only at its trigger isn't). Then it's made, such as a shared room before anything is sent to it, the reply says that nothing goes into it yet and how to send a track there, and `look` and `hear` say the same of it for as long as that's so. A person may make an empty one |
| `add: "clip"` | `to`, `name`, `loop`, `notes`, and `row` and `signature`, or `at` and `for`, and `over` | `over: true` replaces what's in the way. `row` is a row by its name, or `true` for the track's first empty one, or a new one if it has none. The reply says which. With `"launch": true`, a clip in the grid is launched in the same call, [as below](#edit). A name that isn't there is refused, so that a slip doesn't make a row. Without `signature` its bars are counted in the song's first one |
| `add: "node"` | `is`, `to`, `name`, `after`, `set`, `inside` | See [how nodes are joined](#how-nodes-are-joined). `is` can also be the name of an effect that comes with dawai and is made of several nodes. The reply lists them |
| `add: "sample"` | `name`, and `file`, or `render` with `bars` and `tail` | `file` is the whole path of any sound file on the Mac, from `/` or `~/`, or the number that `find` gave a sound in the person's folders. dawai only reads it, and plays its own copy. For `render`, see [recording the song](#recording-the-song). The reply comes when it's made, and nothing is in the song before then. One that would take over 50 seconds is refused |
| `add: "player"` | `name`, `to`, `code` | `to` is a clip, a setting or `song`. It's tried for two loops first, and refused if it fails |
| `add: "macro"` | `name` | One knob, in the song itself. Its name alone is its value. Removing it takes its connections and its automation |
| `group` | `name` | A list of devices that are next to each other on one track: they become a [rack](song-format.md#racks). Controls that move only what's in it come along |
| `ungroup` | | A rack, by its name. What's in it stays |
| `add: "macro"` | `name`, `to` | With `to` a rack, a knob of that rack's own. It only moves what's in the rack. `bass/dirt.pinned` puts it beside the song's macros |
| `add: "row"`, `"section"`, `"tempo"`, `"signature"` | `name`, `at`, `bpm`, `then`, `is`, as they need | A tempo takes `at`, `bpm` and `then` (`hold` without it, or `line` to glide to the next), a signature `at` and `is`. Where one is already, the new one gets its place. The ones at the start are set, never added, moved or removed |
| `set` | | `{setting: value}`, as many as you like. A list setting takes the whole list. One entry of a sampler's `samples` or a Notes box's `rows` can also be set by the id `look` shows, as `{"i12.sample": "choir", "i12.pan": "-20"}`: only what's named changes, and the entry stays the same record. An id never means another entry, so one that's gone, such as after someone set the whole list, is refused with the sampler as it is now. A value an entry hasn't got, and the whole list and one of its entries in the same edit, are refused too. Adding or removing an entry takes the whole list, and a sample's slices aren't set this way. A sample's `slices` takes a list of places, `8 equal` or `hits`. In a sampler's list, `{"slices": "break", "from": "C2"}` stands for all of them, one note each, going up. Places are plain numbers from its start, in beats if the song knows how many it has, otherwise in seconds. The reply gives the places, and what lost its slice. It's refused if someone else has changed how long the sample is, in beats or in itself, and the agent hasn't seen that: the same number would be another place |
| `notes` | `are`, `also` or `without`, and `bars` | `are` replaces them, in those bars or the whole clip |
| `curve` | `are`, `in`, `bars` | Points, one a line: `17\|1 400 Hz line`, or `hold`. With neither word it's `line`, or `hold` for a switch or a choice. `are` replaces them, in those bars or the whole curve. With `bars`, [nothing outside them changes](song-format.md#one-kind-of-change), and a point can also be exactly at their end. `in` is for a clip's curve. Empty takes them away |
| `connect` | `to`, `by`, `tap` | See [connections](#connections) |
| `clear` | `bars`, always | A list of tracks, or `true` for every track. Takes away the clips on their timelines in those bars, and trims or splits ones that cross the edges. Automation stays, and the reply says so if there is any |
| `add: "rack"` | `saved`, and `to` or `after` | A copy of a rack that's [saved for every song](song-format.md#a-saved-rack), on a track or right after a device. See [saved racks](#saved-racks) |
| `add: "bars"`, `remove: "bars"` | `at` and `for`, or `bars` | Puts empty bars in, or takes bars out, in the whole song, and everything after them moves. Later steps go by the new bar numbers. The others are told in their next reply, and a call that goes by bar numbers and was sent before that is refused once. `find` has the page `add bars` |
| `disconnect` | `from` | The same names as `connect` took |
| `copy` | `to`, `at` or `row`, `for`, `name`, `over` | A clip. A copied timeline clip keeps its length unless you say `for`. One from the grid plays its loop once. It keeps its name without `name`. `move` takes the same, and with only `to` the clip keeps its bars or its row |
| `copy` | `bars`, `at`, `over`, `automation` | A list of tracks, or `true` for every track. The clips in those bars, again from `at`. Of one that crosses an edge, only the part inside. With `"automation": true` the song's own automation in those bars comes too, fills as well, and with `true` for the tracks also that of macros and Master. Points that are in the way of it take `over`, as clips do. Without the word it isn't copied, and the reply says so if there is any |
| `copy` | `name` | A track, with everything in it, what moves its settings, its triggers and its own sends. What other tracks send to it or take from it stays with the first one. Players aren't copied, and the reply says so. Without `name` it gets the next free number, such as `Bass 2` |
| `copy`, `move` | `to`, `after`, `name` | A node. Moving can go into a Notes box or out of one: its settings and curves stay, and so does what's connected to it where that works there. The reply says what's gone. An effect or a whole Notes box can also move to another track, with its settings, its automation in the song and what macros do to it. Its curves in clips stay behind, and so does what moved or triggered it from the old track. If its name is taken there, it's refused until `name` gives another; what's in a box gets the next free name. A Notes box that comes to a track with a source comes in no louder than one added by hand, or than it was on its old track if [that's known](song-format.md#one-kind-of-change), and the reply says by how many dB it was turned down. A control, or a source by itself, is refused: copy it. What runs once stays out of a box, and what plays notes stays in one. A copy takes its settings, not its connections or curves |
| `double` | | A clip, by its name. Its loop is twice as long, and the second half is a copy of the first: notes and automation. It sounds the same until one half is changed, which a later step can do. A clip in the song keeps its place and its length, and the reply says when it now ends before the second half. Notes and points of automation past the old end are removed, and the reply says how many of each. It's the core's `double_loop`: see [clips](song-format.md) |
| `swap` | `is`, `name`, `set`, `inside`, or `sound`, or `saved` | Puts another node in a node's place and keeps what still fits. For a track, puts another sound's instrument in place of its own and keeps the track's effects. Without a `level` the new sources begin about as loud as the old instrument is with the track's own notes, and never more than 1 dB louder: dawai plays both first where nobody hears them, so the agent waits for that. Where that can't be measured, or the track has no notes yet, they begin at least 6 dB lower than the window gives them on a new track. [core.md](core.md) has the rules, and "Use" in the window does the same. `saved` is [a saved rack](#saved-racks) in place of that. With `sound` in place of `is`, one of dawai's ready-made sounds takes the instrument's place just as "Use" puts it there: the same records, all turned up or down by as much. The reply says by how much. The reply says what didn't fit or wasn't brought, and which other tracks lost a trigger |
| `copy`, `move` | `to`, `after`, `name` | A rack, with all that's in it, as one. A copy without `to` or `after` goes right after the first. To another track it comes in as [the song format](song-format.md#racks) says |
| `remove` | | Anything with a name. A rack goes with all that's in it. Taking out a node joins up the sound on either side of it. Taking out a send's `feed` ends the send |
| `shape` | `with`, `amount`, `bars`, `set` | A note tool, on the notes of a clip or only those in `bars`. `with` is its id or name, `amount` its main setting if it has one, and `set` any of its settings by their ids. What isn't given is where it starts. `{"shape": "bass/riff", "with": "swing", "amount": "60 %", "set": {"grid": "1/16"}}`. If a note lands on another, one is taken out, and the reply says how many |
| `keep` | `at` | `"last 8 bars"` or `"bars 17-24"` of what was heard. See [keep](#keep) |

- **A rack is a `to` for `add` and `move` of a node,** which puts it last there, and its name is an `after`, which puts it right after the rack. `bass/growl.on` switches all of it off or on. `look` at a track shows its racks in the order of the sound, with their knobs, and at a rack what's in it and what each knob moves.
- **A new thing's name works in later steps.**
- **A clip in the grid can be added and launched in one call,** with `"launch": true`. Once the edit is in, the launch is asked for with the edit's own `when`. An edit that waits lands at the same moment. One with nothing else to be heard is in the song at once, as any such edit is, and only the launch waits. Several in one edit are one launch, as with a row. They're two things with two numbers: `undo` takes the clip away and leaves the launch, and `cancel` in `cue` takes back a launch that waits. The reply says after the edit's lines what `cue` would have said, or why it wasn't launched. A clip that a later step removes isn't launched, `hear` launches nothing, and while nothing plays the launch waits for Play.
- **A clip that's added or copied onto the timeline:** without `over: true` it's refused if a clip is in the way, and with it that clip makes way.
- The reply has one line for each step: what it was and what it is now, new ids, and anything that isn't obvious.
- **It's refused if someone else changed the same thing and this agent hasn't [seen](#look) it.** The same thing is one field of one record, never a whole clip, so a person and an agent can change different notes in one clip. The reply says who and what, and **gives the thing in full as it is now,** so the agent can fit its edit to it. Sending the same edit again replaces theirs. The reply counts as having seen it.
- **The same for a note or a point that someone took away.** It's refused if the edit would put one where it was (the same start and pitch, or the same time on the same line) and this agent hasn't seen the clip or curve since. So writing a whole clip or curve never brings back what a person deleted without asking.
- **The same for a slice's number,** such as `break/3`: it's refused if that means another slice since someone else cut the sample again and this agent hasn't seen it. A slice's own id always means that slice.
- **Taking something away counts everything in it.** `remove`, `clear`, `swap`, `over`, `keep`, `are` for notes or a curve, `set` for a list or a sample's `file`, and `disconnect` when it takes a send's `feed`, are refused if someone changed anything they'd take away. So nobody's work goes without a word.
- Adding a signature in the middle moves later bar lines. The reply lists the clips that no longer start on one.
- A setting that a curve moves, or that a person, a ramp or a player is moving or has left where it is, can still be edited. The reply says what's hiding it, and that it won't be heard until then.

### How nodes are joined

A node that takes sound is an effect. One that doesn't, such as a saw, a sampler or a Notes box, is a source. **Sources stand side by side, and their sound is added together where they meet.**

| | Without `after` | With `after` |
|---|---|---|
| **An effect** | Last: everything goes through it, before the track's mute and level. Only a limiter straight on Master goes after everything that reaches its `out`, so after the level | Right after that node, on its sound alone. It takes over that node's sound cables on the track. Triggers taken from the node, and settings it moves, stay with it |
| **A source** | Into the first node that everything there already goes through, or the track's mute if there's none | Into the first node that all of that node's sound goes through after it, so it's never added twice |
| **A control** | It moves nothing until it's connected | Refused |

- **"Everything there"** is every source on the track, and `in`. What reaches nothing doesn't count. In a Notes box it's every source in the box, with the box's `out` in place of the mute.
- **When no source is left, or none is there yet, an effect with no sound cable into it, or only the one from `in`, counts as if a source were in front of it.** What comes round to a Delay from after it doesn't count as a cable into it. So a saw can be taken out and a kick put in, through the same filter, and an effect can be added before its source. If another track goes into this one, `in` counts as a source, and this doesn't apply. A source whose own sound reaches nothing doesn't count as one that's left.
- So a second saw goes through the same filter as the first. A second Notes box is a layer, through the same effects, but not through an effect that's on another layer only. `after: "low"` puts an effect on the low layer only.
- `after: "in"` is for sound arriving from other tracks, before anything else. `after: "level"` is right after the level, so before Master's limiter. To be last of all, name the last node: `after: "limiter"`. A limiter added to Master with no place given goes last by itself, after its level, where a new song's is. No source or Notes box goes on Master: no clip can be there, so nothing would play it. `after: "out"` is refused, and so is `after` a send's `feed`: its sound goes to another track, so nothing here comes after it.
- `to` is a track, or a Notes box on it: `bass/voice`. If `after` names a node in a box, the new one goes in that box, and `to` can be the box or its track. Anything else is refused.
- **`inside`** follows the same rules, in the order given. Each takes `is`, `name` and `set`.
- The reply gives the order sound now goes in, and says if nothing reaches a node.
- **A source that plays notes, added outside a Notes box, gets a new box round it,** in the same edit. `name` and `set` go to the source, and the box is called `Notes box`. The reply says how the box ends its notes, because it can cut a drum off. To put the source in a box that's there, say so: `"to": "bass/voice"`.
- **A control that follows notes, such as an envelope, is refused outside a box.** It has to be in the one it follows.
- `feed` is refused, and points to `connect`: a feed that goes nowhere is silent.
- `level` can be added anywhere. The second is called `level 2`, because `bass.level` is always the track's own.
- For any other shape, `connect` and `disconnect` join one node to another by name. A node connected to its own track goes to the end of it, before the mute, and one connected to its own box goes to the box's `out`.

### Connections

| `connect` | `to` | `by` | Makes |
|---|---|---|---|
| a macro, LFO or envelope | a setting | how far: `+12 st`, `x2`, `+20 %` | A control. Connecting it again changes how far |
| a macro | `song.tempo` | how far: `-20 bpm` | Its turns move the tempo that's heard, never the song's own. Only a macro can: an LFO, an envelope or a sound is refused, and the reply says what to use. It's no cable but `tempo` on the macro, and `disconnect` clears that. If the macro has automation or a player, the reply says those don't move the tempo. `look` has it after the settings it moves: `moves Bass/Filter.cutoff +12 st, song.tempo -20 bpm` |
| a sound marked fast | a setting marked fast | the same | The sound moves the setting. If it's also heard by itself, the reply says so, and how to stop that |
| a track, or a node on any track | `bass/compressor.trigger` | – | A trigger |
| a track | a track | a level: `-12 dB` | A send |
| a node | a node on the same track | – | Sound from one to the other |

- **A send is a `feed` node on the track it comes from, named after where it goes.** So `chords/reverb.level` sets it, and can be automated.
- **`tap` says where the sound leaves a track:** `after` its level, `before` its level, or, for a trigger only, `raw`, before its mute. Without it a send uses `after` and a trigger uses `raw`.
- **A track goes to another track only once,** as a plain cable or as a send. A send beside a plain cable is refused, and so is the other way round, because it would be louder and not quieter.
- **Connecting what's connected already,** with nothing different, is no mistake. The step does nothing, and the reply says so.
- **Without `by`,** a track goes to `main` by the plain cable a new track has, and to any other track by a send at 0 dB. A control without `by` is refused, with an example in that setting's unit.
- Connecting a send that's already there changes its level or `tap`. Without `by` it keeps its level. Removing the last way out of a send removes its `feed` too. The reply says which tracks now go nowhere.
- A new track goes to `main`. To put tracks through a group, send them to it at `0 dB` and disconnect them from `main`.
- **A trigger can come from one Notes box,** such as `drums/kick`. A row inside a box can't be a trigger, and the refusal says so. dawai's own drum kits have a box for each drum, so the kick is always there to use.

### Recording the song

`add: "sample"` with `render` turns some bars of the timeline, or clips of the grid, into a recording the song can use.

| `render` | Where the sound is taken | |
|---|---|---|
| A track, or a list of them | What arrives at Master, before anything on it | The others play too, unheard, by the same rule as solo. Groups, and their share of a shared reverb, are in it |
| One node on a track | As it comes out of that node, before what comes after it and the track's level and mute | What comes before it is in it, and no shared reverb. Not a node inside a Notes box, which plays once for each note, and not a control |
| A row or clips of the grid, one on a track at most | What arrives at Master of their tracks | Once round for the longest loop, from silence, as in `hear`. A shorter loop comes round again. No other track plays. The timeline's automation is in it as at the song's start, and the reply says so |
| `main` | As it leaves Master | The whole song, finished. Played in the song it goes through Master again. The reply says so while something on Master is switched on besides its own mute and level |

- **This is the one difference from `hear`,** which measures everything together as it leaves Master. A recording goes back into the song, so it would pass Master's limiter twice.
- `bars` has to be given, but for a row or a clip of the grid. Those go round by themselves, so there it's refused.
- **It hears the song as it was before the edit,** with what's still waiting to land. So its step has to come first in the edit, and later steps can use the recording. Anywhere else it's refused, and so is a second recording in the same edit.
- **Nothing is rounded or cut off.** Tracks by themselves can go over 0 dB before Master's limiter, so the recording is kept as 32-bit float, and it's exactly what was playing.
- **Refused in `render`:** `main` or a node together with other names, a row or a clip of the grid together with anything else, and naming only tracks that go nowhere, because nothing of them reaches Master. If only some of them go nowhere, the reply says which.
- Whether someone else changed the same thing is looked at again when the recording is ready. If the edit is refused then, nothing is left behind.
- **If someone changes those bars while they're recorded,** the recording is of how they were when it was asked for. Only what the edit itself changes is looked at again.
- **Players aren't in it,** but for what was kept, and the reply names those that run in those bars.
- **Silence is refused,** with the reason. Something very faint is recorded, and the reply says how faint. If only some of the named tracks give nothing, the reply says which.
- **A person has the same,** as "Turn into a sample" beside the note tools, and in the menu of a box, a clip and a row. A small menu asks how it should end: "Cut at the last bar", "Let it ring out" or "Loop, keeping the ring". The window sends a track or a node with the bars, or a clip or row of the grid without any, and that, and dawai makes the step above and does it as the person's own edit. The new sample is named after what was recorded and its bars.
- **`tail`** says what becomes of what still rings after the last bar. Without it, it's `cut` there.
  - **`keep`** lets it ring on, and the recording is longer than its bars. Its length in beats grows with it, so beat 5 of the bars is still at beat 5.
  - **`wrap`** folds it onto the start, round and round, for a loop that keeps its echo. The recording is exactly as long as its bars. It begins from silence, because what rang before the bars comes from the fold. All of it is its loop, so a Sampler goes round it under one long note.
  - With both, nothing new begins after the last bar on any track, what's held there ends, and automation goes on. It ends once it's quiet. What still sounds after 30 seconds, such as Noise straight on a track, fades out there with `keep`, and the reply says so. With `wrap` it's refused, because so much of it on top of itself would be far louder than the track.
  - **A fold can be louder than the track was,** also over 0 dB. It's kept as it is, and the reply gives its peak. Over 0 dB a person is told too. After a compressor or a distortion it's close and not exact: there the end and the start went through one after the other.
- **Not there yet:** recording in a private try, which then hears the try and not the song. Until then it's refused.

### Saved racks

Agents find the racks that are saved and add them (#1913), and save new ones (#1914). They never rename, replace or remove one, not even their own: no tool has a way to.

- **`saved` is a name or a number.** A text is always the whole name, whatever is in it, such as a slash. One that's written exactly alike comes first, then capitals don't matter. If two still fit, it's refused with the number of each. A number is always a number.
- **It's the window's own way.** The recordings are copied, and checked, on the thread that reads files for agents. Then one ordinary edit uses them, with one undo, that waits or lands as any other.
- **How loud it is** goes by the rules for a person ([core.md](core.md)). `swap` with `saved` puts an instrument in the place of a track's sound, and is measured first, against the song as the steps before it leave it. It's measured once, also if someone changes the old sound meanwhile. If that takes too long, it's refused and nothing comes in. `add` beside another sound comes in no louder than new sources would, as a copied rack does.
- **What was copied goes again** if the edit is refused or given up. Once the edit is made the recordings stay in the song's folder, also while it waits to land and after an undo, because the history needs them. So it is with `file`.
- **At most four in an edit,** and one `swap`, because measuring can take ten seconds.
- **In a private try and in `hear`'s `steps`** only `add` works: `swap` is measured against the song first. In `hear`'s `steps` a rack can't bring recordings either, because that takes work of its own first.

### Private tries

- **A try is seen only by the agent that made it.** Two agents can use the same name for theirs. The outline lists the agent's own. It lasts until it's applied, dropped, or dawai closes. While another song is open it waits with its own, and with "Save as" it comes along ([core.md](core.md#private-tries)).
- Nothing in it lands, so `when` with `try` is refused. The reply says how to hear it, and gives the call that applies it.
- `undo` with `try` takes back its last edit. After the first one the try is gone.
- **An edit that no longer fits is left out,** and the reply to the next one says which and why, such as who deleted what it was about, or who has changed the connections around it. So is one that puts in bars or takes them out, once anyone has changed what's on the timeline, and one that cuts a clip in two, once anyone has changed that clip.
- **Sound files and saved racks can be in one** (#2206), and so can cutting at hits. The recording is copied into the song's folder, and the try keeps it, with its sound. Only `hear` and `look` with that try get any of it: what plays, the windows and the other agents don't. Once it's applied it's a recording like any other, and is there for the history.
  - **If the try is dropped or its edit undone, the copy goes again,** unless the song has ever used that recording, or another try or a waiting edit has it. The person's own file is never touched. When dawai closes or another song is opened, what only tries have goes too. Back in the song, the try is there, but an edit that had brought in a sound is left out, with whatever needs it, and the reply names it and says why.
  - **All tries together can have a quarter of the memory for recordings,** because a try stays until it's dropped, and the person can't see it. What the song plays too isn't counted. Past that it's refused: the reply says that it's the tries that are full, and to drop one or send the edit without `try`. It doesn't say what other agents have in theirs. A sound that's in a try never makes room for another, and only sounds that nothing but Undo needs do.
  - **The same recording is in memory once,** however many tries have it, and the song too.
  - "Save as" brings it along, and the try goes on in the new song. Opening a version changes nothing for a try.
- **What can't be in one yet:** `render`, `swap` with `saved`, a player's code and `keep`. Nor can `launch`, because nothing in a try plays. The refusal says what to do instead. It names every `render` and `keep` step at once, and the first of the others. Those go in a plain `edit` first, a player's code once the try is applied, and it gives the `again` call that sends the other steps in the try. There's no call for an edit that isn't kept: a short one, or one with `keep`.
- **`hear` with `try` measures the song with the try in it,** and with `steps` too, those on top. It measures just as it does once it's applied. An edit that no longer fits is named in the first line.
- **The window doesn't show** that an agent has a try ([#711](https://github.com/dawai-app/dawai/issues/711)).
- **`apply` is refused like any edit:** if a step no longer fits the song, or someone changed the same thing. The reply says which edit, and the try is kept. If someone changed the same thing, sending it again goes ahead. If an edit doesn't fit, sending it again doesn't help.

### Keep

- It takes whole bars. **`last 8 bars` are the latest eight that begin where a round begins,** so they can be looped: the round of the longest thing going round that fits in them, a launched clip or the bars that loop. If nothing that short goes round, none began long enough ago, or only the newest bars can be kept, they end at the last bar line. The reply says which bars it took, and if it left out newer ones.
- `bars 17-24` is the last time those bars were heard. If they weren't all heard, it's refused.
- **Without `at` it goes where it was heard.** If the song jumped or went round during those bars, there's no such place, and it asks for `at`.
- **Put somewhere else, it can sound different,** because a slow LFO goes by the song's time and is at another point there. The reply names the tracks and what moves them. It looks at an LFO or Chorus with a cycle of more than a beat, if the new place isn't a whole number of cycles away, and at a Random on the beat. In a Notes box they begin with each note, so there it's the same anywhere. Nothing is moved for it.
- It replaces what's there, and says what. It also says if the grid is still covering the song.
- It reaches back ten minutes of playing. Further back than that, it's refused. If fewer bars were played than `last` asks for, it keeps what there is and says so.
- **One keep writes 2,500 notes, clips and automation points at most,** so that doing it doesn't hold up the song for long. A larger one is refused before anything changes, and says how many bars fit. The notes in a clip that it cuts aren't counted, so cutting very full clips can still take a quarter of a second ([#931](https://github.com/dawai-app/dawai/issues/931)).
- It's a step by itself in its edit, and `when` can only be `now`. It lands at once, unless it cuts a clip that a change still waits on, or shortens one that a change has still to make. Then it waits with that change, and a person's brings the change along instead. If the song is just then playing the part after the cut, on the timeline, it needn't wait, unless bars go round over the part before the cut or a jump waits: then an agent's waits all the same. A person's never does, so if the song goes back to the part before the cut, a change that still waits there can be heard before its moment. The same holds for an agent's if bars are set to go round, or the song jumps, after it has landed. It changes nothing that's heard, unless it writes where the song is just then on a track that plays the timeline. It can't be tried first in `hear`.
- **A player on a clip it takes away whole goes with it,** and the reply names it. If a clip is cut in two, the part that plays stays that clip, with its players and whatever waits for it. The other part has no player, also if the song goes back there.
- **What a player gave is kept as notes,** and a loop that was late as what's written, because that played. What a player on the song gave a track is written as one clip, however many of its loops and clips of the track that goes over, unless all notes were cut at once in between. If it begins with the player's notes, it has the track's name, also over a clip. Silence takes away what's written. The automation of a clip there went on under it, so that's kept by the same rule as a clip's own.
- **A clip's own automation goes with it.** When only the notes differed from one loop to the next, as they do with a player, or when clips with other automation or none become one clip, it's written out over the whole length, and its points count towards the 2,500. It's left out if it or the clip's loop changed while it played, or if the node is gone. The reply then names it.
- **Settings that a hand, a ramp or a player had become automation,** with few points, wherever that differs from what's there. It's what they were set to, never what LFOs and macros added. Where a clip that played has its own curve for a setting, it goes into the kept clip's curve, and that clip is written out over the whole length. Everywhere else it goes into the arrangement's, and outside the kept bars the setting stays as it was. Kept somewhere else, the arrangement's own automation goes along too.
  - A setting stays where it is if a hand, a ramp or a player set it last, so its new automation is off: see [`cue`](#cue). The reply names those, for `automation_on`.
  - An edit of a stored value isn't a move: it counts as it is now. So does a patch that was changed since. A setting whose node is gone isn't kept. Nor is one that was in another unit at any time in those bars, because its node was swapped or is about to be: 10 % would become 10 dB. The same goes for a clip's own automation. The reply names what's left out.
- Kept where it was heard, a track that only played the timeline is left alone, also if its clips, or [the song's end](song-format.md#the-songs-end), were edited since. The newer edit then stays. If someone moved a setting that its clip moves too, that clip is written as it was heard, all its automation too, so newer edits to it go, and the reply names it. Soloing isn't kept.
- **A note at the edge of the kept bars is hit again if it was, and goes on if it did.** The engine plays the same note, with the same pitch and written on the same tick, as one across two clips of the timeline. So if the clip beside the kept bars has the same note and it was let go or hit again there, Keep writes its own a tick apart: it ends a tick sooner, or is written a tick sooner and still sounds from the bar line. The clip beside it isn't changed. A note that goes on is as loud as in the clip before. If the clips on both sides have that note on the same tick, and it was hit again at the start of the kept bars and went on at their end, one note can't do both. Then the start is right, and it's hit once more at the end.

## `cue`

Takes `do`, a list of actions, and `when`. Like an edit, all happen or none.

| Action | |
|---|---|
| `play: true`, `play: "17\|1"`, `stop: true` | Without a place, `play` begins at the [play marker](core.md#the-play-marker). With one it begins there, and the marker stays |
| `loop: "bars 17-20"`, `loop: "off"`, `loop: "on"`, `loop: "remove"` | Whole bars of the song go round, for everyone: see [looping some bars](core.md#looping-some-bars). `17-20`, `bar 17` and `17` are read too |
| `launch: "bass/Answer"`, `launch: "Scene 1"` | A row leaves tracks alone where it has no clip. The automation the clip has is turned on, also for a setting that had been moved. The reply says which |
| `stop: "bass"` | Silent until it's launched or given back |
| `stop: "energy"` | Ends a ramp where it is now |
| `back: "bass"`, `back: true` | Gives a track, or every track, back to the song. Settings stay where they are, and the reply says which have their automation off |
| `automation_on: "bass/filter.cutoff"`, `automation_on: "bass"`, `automation_on: true` | Turns automation back on for a setting, a track's settings, or all that a hand, a ramp or a player had moved. Ramps on them end, and running players leave them alone until they're started again |
| `back: "energy"` | A moved setting that has no automation goes back to its value in the song. If it has some, the refusal says to use `automation_on`, and the other way round |
| `ramp: "energy", to: "90 %", over: "16 bars"` | From where it is now. Any setting that can be moved |
| `ramp: "song.tempo", to: 96, over: "8 bars"` | Moves the tempo for now, from 20 to 400. Without `over` it's there at once. `stop: "song.tempo"` ends the ramp where it is, `back: "song.tempo"` gives the song's own tempos again. Plain `tempo` is read too, unless something in the song is called that |
| `start`, `stop` with a player's name | A start waits for Play, and for what the first loop gives. A stop is heard at once. It doesn't take back a start that lands later: the reply names it, and says how to take it back |
| `solo: "bass"`, `unsolo: "bass"`, `unsolo: true` | Only soloed tracks are heard, by everyone, with what they send to and what's sent to them. It isn't saved, undone, exported or kept. The reply says who's soloed, whose solo ends with an `unsolo`, and if a soloed track is muted. `look` says the same near the top |
| `cancel: 415` | One edit or cue of the agent's own that's still waiting |
| `stop_agents: true` | Ends everything all agents have waiting or running, in one step: see [core.md](core.md#performing). For when the person asked for that |
| `restart: "bass/phaser"` | A node that failed gets one more try, from nothing. With a track, everything on it that failed |

Anything else is refused.

- **One call has one number,** and all of it happens at one moment, in the order it's written, after the edits that land there.
- **The reply to a `loop` says whether the song jumps,** by where it is when it lands. It also says if other bars go round until then, and whose waiting loop it took the place of. A jump to a place outside says that the loop stays on: the song plays into it, or is past it. If someone else's loop takes the place of an agent's, that agent is told in its next reply. `look` has a line on the loop right after where the song is.
- **While some bars go round,** what waits for a bar after them says that the song doesn't get there, and what's for one that has gone by says "the next time round".
- **What waits for a bar after the song's end** says where the song ends: "#417 waits for bar 70. The song ends before that, at bar 65." In `look` it's "bar 70, after the song's end". See [the engine](core.md#the-engine) for what counts.
- **A launch or a ramp while nothing plays waits for Play,** and the reply says so. `play` in the same call starts both.
- **The reply to a launch says if a clip will stay shifted** against the others: what still goes round after it, the looping bars and launched clips on other tracks, the longest first, as for `loop`. It's shifted if the time since their round began isn't a whole number of its own loops. The line says that `"when": "loop"` brings it in at the top, or for a clip longer than their round, to stop it first and launch it once the stop has landed, because `loop` would go by that clip itself. It goes by what's known when the agent asks, and nothing is refused.
- **A clip whose recording is still loading** waits for it, and gets a new moment by its own `when`. In a row, only that track waits.
- **A restart is one try, and changes nothing in the song.** A node that hasn't failed is refused, or its sound would be cut. The reply to one that lands at once waits up to a second, to say whether the node runs or has failed again, and why. If that isn't known yet, or it's for a later moment, the agent's next reply says it. If the node fails again after that, they're told once. If somebody else has started it by the time a restart lands, it does nothing and says so. While nothing plays there's nothing to do, because the next Play gives every failed node another try.
- **`cancel` happens at once,** so it's refused together with `when` or another action. Someone else's is refused too, and the reply says whose it is.
- **`stop_agents` happens at once too, and always alone.** The help says that it's for when the person asked to stop the agents, and not for clearing the way. The reply counts the players, ramps and changes that ended, gives the number of the change in the song, and says what plays or loops on. The song plays on, whoever started it. It names each change that stays because a later edit or cue builds on it. It also says that it's no lock, so the agent shouldn't ask for more until the person wants that. Every other agent reads in its next reply who stopped them and what of its own ended.
- **The song stops at its end,** by the rules in [core.md](core.md#the-engine). Each agent that's here reads it once, unless somebody has played the song again: "The song came to its end and stands at 65." One whose cue would have played, stopped or moved the song later reads that this won't happen.
- **The reply to `play` says the bar it begins at.** While nothing plays, `look` says where `play` would begin, and that it's the person's play marker if the song stands elsewhere. Agents can't move the marker.
- **While nothing plays, `play` and `stop` don't wait.** `play: true` while it plays already does nothing, and the reply says so. **`stop` while nothing plays does nothing,** and the reply says that nothing was playing, and what ends something that still rings: turning down or switching off what makes it, which is heard at once. It says so each time, because nobody looks whether anything rings. Neither is a refusal.
- **What `play` starts is heard, at once.** The reply says so. If no sound comes out, because dawai was started muted, there's no sound device or Volume is off, it says that instead. After a person's Pause an agent can start the music again, but only does if the person asks: the instructions for agents say so.
- **`play` right after dawai has opened waits for the sound device,** for 3 seconds at most, if that's still being opened (#2146). Everybody else goes on meanwhile. If it isn't open by then, the refusal only says to try again in a moment. Any other reason why it can't play sends the person to the Mac's sound.
- **If a person presses Play or Stop, or goes to another place,** every `play` and `stop` that agents have waiting is taken out. Each agent is told in its next reply.

**A moved tempo is beside the song:** see [core.md](core.md#performing).
- The reply to a ramp says that it isn't saved, and how to go back. `back: true` and `automation_on: true` leave the tempo alone, and say so if it's moved.
- While someone else has a hand on it, `ramp`, `stop` and `back` are refused, and the refusal says who. If someone takes hold of it while an agent's cue waits or its ramp runs, the agent is told in its next reply.
- `look` says in its first lines that the tempo is moved, where it is, by whom, and what the song's own is. So does `at: ["song.tempo"]`. A `look` that waits ends when the agent's own ramp does.
- An `edit` of a tempo in the song says that it isn't heard until the tempo is given back, `hear` with `bars` that it measured at the song's own, and `keep` that a tempo moved in those bars isn't kept.

**If a person takes a ramping knob,** the ramp ends there and the knob stays with them. The agent's next reply says how far it had got, from any tool. `look` gives the bar, how far the ramp had got, and where the knob is now. A ramp that was still waiting ends too. So does one whose node is swapped while it waits, if the setting has another unit there or can't go to that value, and the agent is told in its next reply. Once the person has let go, an agent can ask for a new ramp, which starts from there. The reply says who had been holding it. While they're still moving it, `ramp` is refused, and so are `back` and `automation_on` for that setting. `automation_on: true` leaves it out and says so.

## `hear`

| Accepts | |
|---|---|
| `what` | Tracks, clips, a row, a player, or a node for the sound coming out of it, heard together. Without it, the whole mix. `main` among tracks means all of it, with a line only for the others that are named |
| `bars` | Of the timeline for tracks, of the clip for a clip. Without it, what's playing now for its next four bars, or a clip's whole loop. Tracks and clips together with `bars` are refused |
| `note` | One note through one track: `C2 2 v100` |
| `aim` | A loudness, such as `-9 LUFS`, or `song` for `song.aim`. One more line gives the Push on Master's limiter that reaches it. The song isn't changed. For the whole mix only, with `bars` |
| `try` | A private try, instead of the song |
| `steps` | As in `edit`. It measures the song as if they had been made, and changes nothing. With `try`, on top of that |

**It returns numbers with names, one a line, and never a judgement.** The first line says what was heard: these bars, a clip once round, or what's playing now. **To compare before and after,** ask twice, once with `steps`: with the same `what` the lines and their order are the same.

**Which tracks get a line.** Everything is played and measured the same either way, so the mix's figures and the clashes don't change, unless `main` stands alone.
- With `main` in `what`, only the other tracks named there. `["main"]` alone measures only the mix (#2165). That takes less time, so more bars fit in one call: it's for the shape of a long song. Nothing is then said of any track, not even of one that's silent, goes nowhere or clashes, and a line says so. What's said of the sections is still of all the tracks. `main` goes with `bars`, with what's playing now and with `aim`, and not with `note`, a row or clips of the grid, a sample or a player.
- With `steps` or `try` and no `what`, those with something of their own that they change, those a changed cable goes to or comes from, those a changed macro moves, and those their sound goes into or triggers. If the tempo, a signature, the song's end or anything else that isn't plainly one track's changes, all of them. If in doubt, a track is listed. If only Master changes, none, unless something on Master moves or triggers a track: that one is listed. The last line says how many aren't listed, and gives the call for the song without the steps.
- Either way a track that's silent or goes nowhere has its line, unless it simply has no clip in those bars, or `main` stands alone.

**What devices did** (#2162). Any number that a node has in [`shows`](node-files.md) gets a line: what it usually was, the least and the most. "Usually" is the middle value, and only the time counts in which sound over -60 dB comes into the node or goes out of it, or a voice of its Notes box plays: `Drum bus/Glue, turned down: usually 3.2 dB, from 0 to 7.1 dB`. One that hardly moved is `3 dB throughout`.
- It's told of the tracks that are named, or that a try touches, also inside their Notes boxes, and of Master whenever the whole mix is heard. Without `what`, a sentence says that naming a track shows its devices.
- In the order of the sound, those outside a box first, 12 lines at most. A device that's off says so.

**So far `what` takes whole tracks, and without `bars` also a row or clips of the grid, a sample or a player.** `steps` or `try` can go with it. Clips on the timeline and nodes come later.

- **Without `bars` it's what's playing now, for its next four bars,** from the next bar line on. Paused, it's what Play would give from the person's play marker.
  - What's launched, stopped, soloed, held and on a ramp counts, and so do bars that go round and a moved tempo. The first line names what's launched, stopped, soloed and moved.
  - Edits that wait to land are in it, as with `bars`. A cue that waits isn't, and the reply says which.
  - Without `what`, only what's soloed is measured if anything is. A track that's named is measured even if nobody hears it now, and the reply says so.
  - The loop that a running player plays now is repeated. The player isn't asked for new ones, and the reply says so.
  - Not in it: a sound that somebody tries out, and what still rings from more than about four seconds before.
  - It moves on, so two of them can be of different bars. To compare a change, measure the same `bars` before and after.
- **A row or clips of the grid are played once round,** from silence, as if they had been launched at the song's start, for as long as the longest loop. No other track plays.
- **A sample by itself is measured slice by slice,** straight from its recording: where each starts, its peak and its brightness. Nothing is played.
- **A player on a clip is measured by itself, before anybody hears it:** its first four loops, from silence, whether it runs or not, so that before and after can be compared. Fewer if fewer fit in a clip of the timeline. That one plays at its own bars, with the timeline's automation there. Only its track plays. With `steps`, new code or a new player can be measured too. The settings it moves are in it, and the reply names them.
- **A player on the song or on a setting needs `bars`,** 16 at most. They're played as if it had been started at the first of them, with its loops counted from 1, and all of it is measured, as `bars` alone does. So the same call without `what` is the "before". Everything else plays as written: no other player, nothing launched, and no hand or ramp. A setting that a later loop leaves out stays where it was, and a track that a loop leaves out has the written notes.
- **Everything else with `bars` has the notes that are written.** The reply names each running player on a clip that it plays, and how to measure that. Without `bars` a name means a row or a clip first, then a sample, then a player, and last a track.

| | What it gives | Not there yet |
|---|---|---|
| Each device that shows something | what its numbers usually were, the least and the most, such as how far a compressor turned down | |
| Each track | loudness, peak, brightness, width, balance, where it sits between left and right and how it moves, notes and their range, notes on a kick, why it's silent. By itself also: how far each range goes down and comes back while a note is held, and how often; if it gets clearly brighter or duller along the bars; into how many separate pieces it falls, and how long those are | |
| Together | loudness, peak, clipping, brightness, width, balance, clashes between tracks and at which beats, and with `bars` which notes start late or make no sound, and how loud each section is, or every 8 bars. The mix and each section also say how far the peak is above the loudness, as a number, never as a judgement | |
| One note | the same as for a track, when it's loudest, how long it rings, how far it falls while it's held, pitch, brightness as it starts, at its brightest and once it settles, how far each range moves while it's held | which recording plays |

- **A `hear` that's sent with an edit that's refused isn't measured.** If the agent's newest edit is refused after its `hear` came in, or less than a second before, it can't have read that. Then the `hear` is given up and says that nothing was measured, and the next one measures. Its first line says that the edit isn't in it. That's said once: by the first `hear` that measures within two minutes of the refusal, and never for a refused `drop`, which changes nothing that's measured. While a newer edit is being worked on, nothing is given up.
- **Edits that are still waiting to land are in it,** and the first line says which. So an agent can edit and then hear what it did.
- The kick is any row, box or track with `kick` or `BD` in its name. With none, that line is left out. A note is on a kick if the two begin within a 64th note. A kick's own notes aren't counted. A note still held from before the first bar counts as beginning there.
- **Left and right** are written as `pan` counts them: `sits 30 % left`, `moves between 60 % left and 60 % right (about every 2 s)`, or `goes from … to …`. Nothing is said of a track in the middle that stays there. On a wide sound a small move isn't called one: name the track by itself to see the numbers. For one track named in `what`, with `bars`, one more line says where it is at each beat, or else each bar or group of bars, 16 at most, whenever those differ by 10 points of pan or more. It's measured in windows of 50 ms, taken over up to 0.4 s where the two sides are unlike. **If in doubt nothing is said:** such sides have to differ by up to 8.5 dB more at one time than another, so that a wide reverb isn't said to move. Nor is a chorus or several detuned saws on a bass, which do swing a little, or a wide sound whose pan moves only a little. What's faster than about 5 times a second, or once a second in a wide sound, doesn't show. Under a `Side by` line of a track that isn't said to move it also says that a wide sound wanders by itself.
- **How a track moves** is only told of one track by itself, over bars or as one note. Movement slower than its notes doesn't show, notes shorter than about 1.2 seconds say nothing, and neither does a track that others go into. What's faster than about 10 times a second comes out smaller than it is.
- A track with notes of its own that others go into isn't compared for clashes, and the reply says so.
- A note is late if it begins 10 ms or more after where it's written, and notes less than 30 ms apart count as one. When in doubt it's only said that it isn't clear. A track with nothing wrong gets no line, and one that others go into isn't looked at.
- What's held, ramped, launched and soloed counts when it's what's playing now. With `bars` it's the song alone, and the reply says so while something is launched, stopped or soloed, and how to hear that.
- **Every number comes from `measure`.** A new measurement is a new line, never a new field. The words agents are told describe the finished tool: until then, `hear`'s description names only what it has.
- **Silence says why:** no clip or no notes in those bars, after an end that's set for the song, muted, its level is off, or no Notes box. A reason is only given when it's true all through those bars. A recording that dawai hasn't loaded is named, and the reply says whether it's missing, still loading, can't be read or doesn't fit in memory. If those are all that a track's notes play, that's the reason in its own line. Exporting and recording bars say the same. If all a track plays is recordings, and it has none for these notes, that's said too, with the notes it has some for.
- **A note is played alone,** through its whole track and Master. Every setting is as it's set: automation belongs to the timeline, so it's left out. It's heard until it has rung out, at most 10 seconds after it ends.
- **With `steps` it plays the song as that edit would leave it.** Nothing changes: no number, no line in the log, no sound for anyone. What `edit` would refuse is refused in the same words, but for what others changed since: nothing of theirs is written over. That still doesn't count as seen. Something that's only tried is called by its name and never by an id.
- **It plays on a copy of the song,** on a thread that gives way to what people hear, and one at a time for all agents. The song is only needed for a moment.
- **Some bars that would take over 45 seconds end early,** at the last bar line there's time for (#2165). The first line says so, and with which `bars` to go on. After 1.5 seconds it works that out from how fast this song goes on this Mac, so no number is fixed, and a call that would take nearly all the time ends early too. With an `aim`, one note, a row or a player it's refused as soon as that's clear, because part of those says nothing. So are bars when not even one fits. A line with others before it counts in that time, and then the refusal says dawai was busy.

## `undo`

Takes `change` or `try`, and `when`. An agent can undo only its own.

- **With none of them it takes back the agent's last edit that isn't undone.** So doing it again goes back one more.
- **To bring something back, undo the undo,** by its number.
- **If it changed nodes or cables, the reply ends as one to `edit` does:** where everything goes now on each track it touched, and what's worth knowing about that.
- **To take back only what's still waiting, use `cancel` in `cue`.** It takes that one change.
- A change too old to be in the song's [history](song-format.md#saving) can't be undone, and the reply says so.
- An undone player stops. It's refused, naming who and what, if the same thing has been changed since, by anyone. A later edit that has itself been undone doesn't count, nor does its undo, so going back edit by edit works. Cues aren't edits: they're stopped, or given back.

## `project`

| `do` | Also takes | |
|---|---|---|
| `list` | | Songs, which one is open, folders with songs that may be missing, exports still going, and the last ones that ended. An export that the person put in another folder is only said to be in a folder they chose |
| `open`, `new`, `copy` | `name` | Also while others are here: agents hear of it in their next reply, and the window says so. `open` and `new` are refused while the song plays. `copy` is ["Save as"](song-format.md#save-as): everything comes along, everyone goes on in the new song, and nothing stops |
| `rename` | `name`, `to` | Another name for any song that's closed, where it is. Also while the song plays and with others here: nobody hears it. The open one is renamed with an edit of `song.name`, so this refuses it and says so |
| `version` | `name` | Keeps the song as it is now, as a [version](song-format.md#versions), with what still waits to land. Without `name` it goes by its number. If nothing has changed since the one the song is on, none is made, and the reply says which has it. It works while the song plays and with others here, and needs nobody's yes: it changes nothing anyone hears. `look` has a line with the ten newest and the one the song is on |
| `open version` | `name` | The song becomes what's in this version, older or newer, by [the same rules as when a person opens one](song-format.md#versions): a single change, by this agent, and work that's in no version yet is made one first, with the agent's name on it. `name` is its name or its number: digits are always a number, and two versions with one name are refused, with both numbers. It's heard at the next bar, as any change by an agent, and it's one line in Upcoming changes. It needs nobody's yes, also with others here and while the song plays: nothing is lost by it ([#2365](https://github.com/dawai-app/dawai/issues/2365)). All agents' edits that wait are taken out, and the version made first has them: this agent reads in the reply how many were its own, and the others in their next. Without `name` nothing is opened, and the reply lists the newest 100: who made each, how long ago, and which one the song is on |
| `export` | `name`, `bars`, `as` | The whole mix. `as` is `24-bit` (also without it), `16-bit` or `32-bit float`, at 48 kHz unless `44.1 kHz` comes after it. Files go in `Exports`, inside the songs folder, and a name that's taken gets a number. Refused if there's nothing on the timeline. The reply gives the file, its length, any silent bars, and which settings sounded different from the file when it was asked for, because their automation was off or a hand, a ramp or a player had moved them. It also names the running players, because the file only has what they gave where that was kept |
| `stems` | `name`, `bars`, `as` | A folder in `Exports`, with a file for each track that sends sound straight to Master: what it sends there, after its level, its pan and the send's amount. All are equally long, and together they're what arrives at Master. A track that's silent all through gets none, and the reply says which have none and why. At most 64. The folder only turns up once every file in it is whole, and 1 GB of the disk stays free |
| `cancel` | `name` | An export of its own that's still going. The person can cancel anyone's, and then the reply to whoever asked for it says so, and `list` too |
| `save rack` | `name`, the rack, such as `bass/growl` | A new saved rack, with the agent's name on it |

- **The song that's opened is open for everyone,** and paused. Every window comes back to the new song by itself.
- **Others being here doesn't keep an agent from it** ([#2366](https://github.com/dawai-app/dawai/issues/2366), the owner's decision). It may do so on its own judgement, also without the person having asked for it. Until [#2368](https://github.com/dawai-app/dawai/issues/2368) is built, its words say that `open` and `new` end what was only played and not kept. `copy` keeps it all. `anyway`, which once said so, is taken and does nothing.
- **While the song plays, `open` and `new` are refused,** whoever started it: the music would stop on whoever is listening. The refusal says to ask the person first, and then to stop it with `cue`. A person in the window always may.
- **What's wrong with the name or the folder comes first,** also if several songs are meant, and only then that the song plays. Nothing is opened, saved or stopped before that.
- **Nobody loses anything by it.** Edits, also those that wait for their bar, undo and history are saved with the song before. Everybody's private tries wait there. Cues that wait, running players and what only a hand moved end, as when a person opens another song: they were never in the song.
- **The person can do the same in the window,** by the same rules, but for the one that keeps an agent from it: they may always.
- **The song before is saved first.** If it can't be, it stays open, and the reply says why.
- **`copy` waits no longer than any other call.** If the recordings take longer, such as gigabytes on a slow disk, it's refused, nothing is left of the copy, and the song stays where it was. In the window it can take as long as it takes.
- **`save rack` puts a copy of a rack in the browser,** for every song, by the same code as "Save to browser" in the window ([song-format.md](song-format.md#a-saved-rack)). It isn't an edit: the song doesn't change, and `undo` doesn't take it back. So an agent does it only if the person asked for it or agreed. A name that's taken gets a number, and the reply says which name it got and what stayed behind.
- **The rack is saved first, then its line in History.** Without a rack there's no line. If another song was opened meanwhile, the rack stays without a line, and the reply says so. If only the line can't be written, it shows all the same and is tried again, and the person sees that the disk has trouble. A person's own save gets no line.
- **Which songs there are.** `list` has those in the songs folder and in the open song's folder, which dawai looks in itself, those in the folders under "Folders" in the browser that a person had read, and every song that has been open since dawai started, wherever it is, so there's always a way back. Nothing is read for an agent. A folder that isn't read yet, or whose disk doesn't answer, is named with what the person can do. However long the list gets, the open song and the last ten are in it.
- **What they're called.** One in the songs folder is `Rain`, and any other is `Album/Rain`, with only the folder it's right in, and never a path. Two that would be called the same get their number: `Album/Rain (song 12)`. A name is text from outside, so it's cleaned and cut to 80 characters. Whatever a reply shows can be passed back as it stands.
- **`open` and `rename` also take a name without its folder,** if it's clear. Capitals only matter if they tell two songs apart. If the list has `Rain`, and Album has one too, `open` takes the first and says that there's another. `rename` refuses and names both, because nobody would notice that it was the wrong one.
- **Where an agent may put a song, with `new` and `copy`:** without a folder in its name it goes beside the open one. If that can't be, it's refused, and never made somewhere else. `Album/Snow` goes in Album, if that's the songs folder, the open song's, or one under "Folders" that has a song right in it: people added the others for their sounds. No folder is made, and the one that the person used last stays that.
- **`rename` moves nothing to another folder,** and is refused while another dawai has the song open. It isn't in any history, so `undo` doesn't take it back. The reply says what the song was called, and dawai's log who did it. An agent can't put a song in the Bin or show it in Finder.
- **Nothing is ever written over.** A name that's taken is refused, also when an edit or an undo would give it to the open song (there only within its own folder), and so is one with `/`, `\` or `:` in it, one that begins or ends with a dot or a space, and one of more than 80 characters.
- **What was begun in one song never goes on in the next.** An edit that needed something slow, or a `look` that waits, ends and says so. Every other agent is told in its next reply who opened what. If that reply isn't to `look`, what it asked for isn't done.

## A player's code

JavaScript with one function, `loop`. dawai runs it before each loop. What it returns plays instead of what's written, which isn't changed.

| `to` | Runs | Returns |
|---|---|---|
| a clip | before each of its loops, while it plays | notes, or `{notes, set}` |
| a setting | every four bars | a value, or points |
| `song` | every four bars | `{bass: notes, drums: notes, set}`. If a track is called "set", a list there is its notes. A track it leaves out plays [the next player's notes](core.md#performing), or as written if there's none. An empty list is silence |

To play a track with nothing written, give it an empty clip.

- **It's given** `n`, `bar`, `random()`, `random(k)`, `notes`, `beats`, `key`, `tracks` and `pitch("Ab1")`.
- **`n` counts loops since it was started,** from 1. A jump doesn't set it back, and going back to the first bar of a [loop in the song](core.md#looping-some-bars) is a new one. A loop that's taken away and comes back in the same time round of its clip, as by a keep and its undo, is still the same one.
- **`bar` is the bar of the song in which this loop begins,** a whole number from 1. So it is for a launched clip's player too, and for a loop that begins in the middle of a bar. It goes back when the song does, and `n` never does. It's the place the loop was asked for: if the song jumps after that, a launched clip's next loop still has the old one, once. The two loops it's tried for get the bars where they would really begin.
- **`random()` is 0 to 1,** and the same each time for the same loop. `Math.random()` is the same thing. **`random(k)` is also 0 to 1, and the same in every loop for the same `k`.** It takes several, such as `random(part, i)`: numbers or text. Anything else, or something missing, is an error, because a misspelled name would otherwise give the same luck for ever. It doesn't use up one of `random()`'s numbers. Two players never get the same, from either.
- **Nothing is remembered from one loop to the next,** so a variable starts afresh each time. Use `n`, `bar` and `random(k)`.
- **Beats here are always quarter notes,** whatever the signature: in `at`, `length` and `beats`, which is how long the loop is.
- **A note is** `{at, pitch, length, velocity}`. `at` counts from 0 at the start of the loop, 60 is C4, and velocity is 1 to 127.
- **Odd notes don't stop a player.** What can be played is played: pitch and velocity are rounded, velocity above 127 is 127, velocity between 0 and 1 is 1, and a note from before the loop plays the part that's inside it. What can't be heard is left out: velocity or length of 0 or below, a pitch outside 0 to 127, and a start at the loop's end or later. The reply says how many were changed or left out, and why, except for velocity that's only rounded. A part that's missing or isn't a number is an error.
- **`set` is** `{"bass/filter.cutoff": "400 Hz"}`, or points: `[{at: 0, value: "400 Hz", then: "line"}]`. What a setting is set to by a player comes after a hand and a ramp, and before any curve. **Once a player has moved a setting, its automation is off,** and the value stays where it was when the player leaves it out, is late or stops. `automation_on` returns it, and so does launching a clip that has automation for it.
- **`tracks` has the notes in every track's clip** for the whole of this loop, or its first 256 beats if it's longer, by name, before any player changes them. Capitals don't matter, in `tracks` or in what's returned. A name that isn't a track is an error that lists them. So is using a name that two tracks have. Going through all the tracks leaves those out, and they play as if the player weren't there.
- **It's tried for two loops when it's added or changed.** The reply shows each loop's notes on a clip, and how many each track got on the song. For a setting it's the values. It says if both came out the same, if a track that has notes got none, and which tracks are left out because two have the same name. A name in `set` that isn't a setting, or a value that a setting can't read, refuses the edit. A number that's too high or too low is the nearest it can be, and the reply says so. It also says that the player still has to be started, and how.
- To change it: `{"set": {"restless.code": "..."}}`. The new code takes over at the next loop, and `n` goes on.
- It can't reach files, the network or the clock, so there's no `Date`. A loop can use 50 ms of processor time and 16 MB of memory, on top of what it's given. It can give back 5,000 notes, all tracks together, and 1 MB. **When it's started, its first run decides:** if that fails, or runs out of time or memory, it isn't started. **Once it runs, a loop that isn't ready in time, or runs out of its 50 ms, is late:** the written notes play for that loop, and three in a row stops it ([which ones count](core.md#performing)). An error in its code, running out of memory or too many notes stops it at once. Then the next player's notes or the written ones play again.

**Ready-made players are help pages** with their code as the example. An agent finds one with `find` and adds it with `add: "player"`, so there's nothing else to learn.

**A player never launches or ramps.** A fixed plan, such as "bring the bass in at bar 9", is ordinary cues, each waiting for its bar, so each can be seen and cancelled.

One kind of player does all four of its jobs: [the trial](evidence/players.md) was for notes, and players that move settings came after it.

## Adding to dawai later

| New | What changes here |
|---|---|
| A node, a sound, a note tool | Nothing. `find` has it from its description |
| A measurement | A line in what `hear` returns |
| Something a person can do | A step or an action, never a tool. It has a help page, and a fresh agent tries it |

## The five jobs

The calls that do each one. [jobs.md](evidence/experiments/seven-tools/jobs.md) has them in full, with every reply.

**1. A script that rewrites every part on each loop, and undoes as one thing**
```
edit  {"steps": [{"add": "player", "name": "restless", "to": "song", "code": "function loop({n, random, tracks}) {...}"}]}
      → tried for 2 loops: Drums 35 notes, Bass 16, Chords 12, then Drums 37...
cue   {"do": [{"start": "restless"}]}
look  {"at": ["restless"]}                → the notes in this loop
undo  {}                                  → stopped and gone. The clips never changed
```

**2. A drum kit from samples the agent made**
```
find  {"for": ["how do I make a drum kit"]}
edit  add 4 samples, a track, a Notes box with rows and a sampler inside, and a clip written as a grid: one edit
hear  {"what": ["kit"], "note": "C2 1"}   → plays the recording my kick
hear  {"what": ["kit"], "note": "E2 1"}   → silent. No recording is set for that note
cue   {"do": [{"launch": "kit/Beat"}, {"stop": "drums"}], "when": "4 bars"}
```

**3. A 16-bar ramp, and a person grabs the knob halfway**
```
cue   {"do": [{"ramp": "energy", "to": "90 %", "over": "16 bars"}]}   → from bar 23 to bar 39
look  {"wait": 25, "at": ["energy"]}
      → Robin took energy at bar 31, when Juniper's ramp had reached 62.5 %. The ramp ended there
        Energy 57 % now (held by Robin; 35 % in the song)
```

**4. A new instrument from nodes, then one note of it**
```
edit  {"try": "swirl", "steps": [a track, a Notes box with two saws, a filter and an envelope inside, a phaser, an LFO, two connects]}
hear  {"try": "swirl", "what": ["lead"], "note": "F3 2 v100"}
      → brightness: 500 Hz as it starts, 4000 Hz at 5 ms, 758 Hz once it settles
edit  {"apply": "swirl"}
```

**5. Turning a jam into a song.** The run in jobs.md keeps bars 33–40, then builds 41–48 from them.
```
cue   {"do": [{"launch": "bass/Idea"}, {"stop": "chords"}]}
edit  {"steps": [{"keep": "last 8 bars", "at": "33|1"}]}   → Drums@33, Bass@33. The grid is still playing over the song
cue   {"do": [{"back": true}, {"play": "33|1"}]}
```

## What was tried

A pretend dawai with these tools and no sound ([code](evidence/experiments/seven-tools/)), and twelve fresh Claude Sonnet agents. Each was told only what a connected agent is told. The pretend one is cruder than this page: it knows only 4/4, compares whole clips, and joins nodes in one line.

- **Five agents did one job each. Then the tools were changed, and five more did the same jobs,** with two others sharing one song. Each used 10 to 38 calls. The first five had 8 refusals between them, and the last seven had 6. Everyone got past theirs.
- **The song came out as asked each time,** by its notes and settings. Two things didn't: an export came out too long, because the pretend dawai ignored `bars`, and the first agent with players couldn't see whether they changed anything. Both are fixed.
- **What the first five ran into, now changed:** a new grid clip that wasn't playing, bars that were silent because the music came from the grid, a knob shown as stored and not as it was, a player whose notes couldn't be seen, a copy that came out shorter, `find` refusing `me`, and no help on exporting.
- **Two agents in one song,** one on rhythm and one on harmony, both changing the bass. The second was refused, because the pretend dawai compares whole clips: here, some of that edit would go through. It looked, and wrote its notes to the first one's rhythm. It said that sending the edit again, as the reply offered, would have wiped the other's work. So the reply now shows the notes as they are.
- **What the last seven ran into, now changed:** the refusal above, a `wait` that didn't say what ended it, row names with a space, `energy` refused where `energy.value` worked, a muted track that didn't say so, and a held knob hiding an edit. Only a scripted run has tried these last changes.
- **The reviewer then made 106 calls on jobs this page didn't cover:** automation, 7/8, layers, sends, a long song, and undoing after others. That's where the rules for joining nodes, what's been seen, tries, `keep`, and reading curves come from. **They're worked out on paper, and nothing has run them.**

## Not proven yet

- Whether agents make good music with these numbers. Fresh agents have done a whole example over the real connection, and what was asked for was in the song ([#391](https://github.com/dawai-app/dawai/issues/391)). Whether it's good is for the owner's ears.
- A long session with several agents and a person really playing.
- Models other than Sonnet. A smaller one may need more help.
- How a very large song reads in `look`. One with 24 tracks and 160 clips came to 11,210 characters, which is what the rule for cutting is for.
