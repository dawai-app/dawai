# The core

The parts, what each may know, how a change reaches the sound, and what's performing rather than editing. The chief architect settled this. The song itself is in [song-format.md](song-format.md).

## The parts

Each is a crate in `crates/`. A check fails if one uses something that isn't in its row.

| Crate | What it is | May use |
|---|---|---|
| `time` | Bars, beats and seconds | – |
| `kit` | Everything a node file may use, and how a node is described | – |
| `nodes` | One file per node | kit |
| `measure` | Numbers about sound, from plain audio and plain notes | – |
| `sound-files` | Reads and writes sound files | – |
| `players` | Runs a player's code within its limits | time |
| `song` | Records, one kind of change, undo, saving, what's valid | time |
| `note-tools` | Swing, transpose and so on, one file each | song, time |
| `engine` | Plays a plan | kit, time |
| `translator` | Turns the song into a plan, and speaks to the engine in the song's words | song, engine, kit, time |
| `stage` | Who is here, when changes land, private tries, performing, hearing | song, translator, measure, sound-files, players, note-tools, time |
| `tools` | The seven tools: text in, text out | stage, song, measure, time |
| `link` | The window's connection | stage, song, time, and kit for what nodes say about themselves |
| `mac` | The Mac's sound device | engine, kit, time |
| `dawai` | The program, which joins them up | anything |

**What "the core" means when a builder is chosen:** `src` in `time`, `kit`, `song`, `engine`, `translator`, `stage`, `players`, `sound-files`, `mac` and `dawai`, and the doors: `door.rs` in `tools` and `link`, and `key.rs`. It's always written on opus, however small the change.

- **Only `translator` knows both the song and the engine.** `song` learns which nodes exist through a list the translator hands it.
- **`tools` and `link` both stand on `stage`,** so agents and the window have the same actions.
- **A new feature should land at an edge:** a node file, a note tool, a record kind, a measurement, a panel. If it has to change `song`, `engine` or `stage`, ask the chief architect first.

## Two copies

**The song** has every edit at once. **The sounding copy** has only what has landed. Both follow the same rules, so the sound is always a valid song. Once everything has landed and nothing is being performed, the two are the same.

## When changes land

**Asked for.** A person's edits land now, an agent's on the next bar. Either can ask for `now`, `beat`, `bar`, `4 bars` (the next line of every four), `loop` (the top of the round, below) or `bar 33`.

- Both what was asked and the moment it works out to are kept. The moment is worked out again after a jump, when playback starts, and when tempo or a signature changes, and whoever asked is told.
- `bar 33` means the first time the song is at or past bar 33. The others keep their number of bars to go.
- Asking for a bar that has already gone by is refused, and the reply offers the next one. While some bars go round and it's one of them, it lands the next time round.
- An edit that touches nothing sounding, or is made while playback is paused, lands at once. **"Nothing sounding" means nothing it touches is heard between now and its moment,** as things stand when it's asked for: names, colours, orders, and clips that don't play before then, with their notes and curves. If one part of an edit can be heard, all of it waits. So does what isn't certain: nodes, cables, tempo, the arrangement's curves, and a clip that a waiting cue is about.
- **`loop` is the next time the longest thing that's going round comes back to its start:** the bars that loop, or a launched clip that repeats, whatever the change touches. With nothing going round it's `4 bars`, so it's never refused. The looping bars' start counts if the song is right on it. A clip launched right then has to come back first. If two are equally long, the looping bars count, and then the clip that was launched first. It's worked out again when what's launched or what loops changes, too.
- **After a jump,** `beat` is the next beat. `bar` and `4 bars` keep the number of bar lines still to go, and landing right on a line counts as the first. `loop` is the next start of what goes round then, and otherwise keeps its bar lines to go.
- **While the song goes round a stretch that never reaches it,** `bar 33` has no moment, and the list says so. If there's no bar line in the stretch at all, going back counts as one.
- **Cues while paused:** a person's launch starts the music, from a bar line. The log has it as their jump to the bar line, the launch, and their Play. An agent's launch, and any ramp, waits for Play. Stopping, giving back and moving the position happen at once.
- **A person's Play, Pause or jump takes out every `play` and `stop` that agents have waiting,** and those agents are told. So does another loop with a loop of theirs: see [looping some bars](#looping-some-bars). Otherwise the music would stop or jump a bar later, because of something asked before. Edits and launches go on waiting.
- **One cue can do several things.** It has one number, and all of it happens at one moment, after the edits that land there. The stage starts, stops and moves the song itself, so what comes after goes by the new place, and what plays the song follows: at a jump every note is let go and echoes ring on, and a stop is on the exact sample. **Tracks that are launched, stopped or given back begin afresh** at their own moment, and if there's no room for a plan of their own, an edit from just before waits for them.
- **What someone asks for is answered and lands first. What the held edits wait for is worked out after that,** one edit at a time, whenever nothing else is asked. The list always shows what's waiting now, and what each held one needed when that was last worked out as a whole. One that hasn't been worked out yet says so. Edits that keep coming can't hold the list back for long: it begins again only twice in a row. Recordings that have loaded are told last, all together.
- **Launching a clip whose recordings are still loading** waits for them, and says so. In a row, only that track waits.

### Looping some bars

Some bars can go round while people and agents work on them: [#365](https://github.com/dawai-app/dawai/issues/365) has why, and what's seen. The stage has the rules, so that windows, agents and cues all keep to them.

- **There's one loop for everybody,** with who chose it and who last switched it. It's kept beside the song, also while it's off, and is gone when dawai closes. It's never in the song, in undo, in what `hear` plays or in an export.
- **While it's on, the song's place is always inside it.** Turned on with the song inside, it starts at once or at its moment, and nothing jumps. With the song outside, it's a jump to the first bar, on the next bar line unless something else is asked for. While paused the place moves there at once.
- **A jump to a place outside turns it off,** in the moment the jump lands. A jump inside leaves it on, and wins if the song would go back right then. Pause and stop leave it on.
- **Turned off, the song plays on** through the end of the last bar, also right where it was about to go back.
- **One loop at most is waiting to start.** A newer one takes its place, whoever asked for it. A newer "off" or "remove" only takes out what lands at its own moment or later. If a person's and an agent's are for the same moment, the person's wins and the agent's is refused. Whoever loses one is told.
- **The place that was chosen is kept in ticks, and the whole bars are worked out from it each time.** So 4/4 to 7/8 and back gives the same bars. If a new signature moves them away from under the song, what went round still does until the next bar line, and there the song goes to the first of them. That's a cue like any other: take it back, and the loop goes off.
- **What's too short to go round is refused,** and if a new tempo makes it so, it goes off.
- **A bar inside that has gone by comes again,** so what's for it lands the next time round. If the loop goes off first, it lands on the next bar line, and whoever asked is told. Nothing waits for ever.
- **A bar outside has no moment** while they go round, and the list says so. It gets one when the loop goes off.
- **The window is told the next 8 bars as they'll be heard,** with every loop, jump and stop that's waiting. It works nothing out itself.
- **Going back starts a new loop for players,** and their `n` goes up. A player that's late only because someone has just moved an end isn't counted as late.

**Moments are on the running clock,** which counts ticks played. It goes back only when a player stops before all it was given was heard, and only by that bit, together with the song. That's at a pause, when the sound device changes its rate, and at a jump that needs another player. The song position is worked out from it, so loops and jumps never fire something twice or skip it.

**It runs ahead of the sound,** so that what lands is with the engine before its moment: by 30 ms for making a plan, by the longest piece the sound device asks for, and by the 6 ms or so that a plan is taken before its moment. What the nodes delay comes on top, because the engine plays ahead by that. People and agents are told where the song is as it's heard, and how long it is until something is heard.

**One queue** holds edits, launches, ramps and other cues. What's due together lands together, on the exact sample, before that beat's notes. If a person and an agent launch, stop or give back the same track for the same moment, the person's wins, whoever asked first, and the agent is told. On that track the agent's does nothing at all, and the rest of its cue happens. An agent's launch whose clip isn't ready yet also gives way to what a person does to that track while it waits. A person's launch that waits like that keeps nobody away, and takes the track over once it's ready. Otherwise the latest wins.

**Landing works field by field.** These rules were tried with a million landings. The first is the one that matters most:

1. **A person's change never waits.** If an agent's waiting change is in its way, that comes forward with it, and only what's needed. The agent is told. For example, a person drags a note to a place that an agent's change is about to clear.
2. A change leaves alone any field that a later change has already landed. So an agent's change can't put back a knob a person has moved since.
3. A change made on a record waits for that record, and for that copy of it if it was removed and brought back. A node's setting also waits for a swap that's still to land, if it was made after it: the new node can have a setting of the same name that means something else. And a cut that leaves two parts of a clip (a split, a cleared bar, or a clip put over its middle) waits for what's waiting on that clip, because the second part is a new clip that has it already. So a person's cut brings that forward (rule 1), and an agent's lands with it or after it. If that change is cancelled, an agent's cut that was due gets a new moment, as in rule 6. Keep isn't such a cut.
4. What's due lands one change at a time where it can. **What's left lands together, checked once at the end.** Two changes can each need the other gone first, and would otherwise wait for ever.
5. If that still isn't valid, they need something that isn't due yet, so they wait for it. The list says for what. For example, adding B→A waits if removing A→B hasn't landed.
6. A change that uses a new sample waits until it's loaded, and says so. This one can hold up a person too: there's nothing to hear yet. If its recording can't come, it lands without it, and says so.
   - **Loaded late:** an agent's change then lands on the next line of the kind it asked for, never partway through a bar. `now` means once it's loaded, and a bar that has gone by becomes the next bar. A person's lands once it's loaded. Whoever asked is told the new moment.
   - A person's change that needs an agent's, whose sample isn't loaded, waits too if nothing else makes room. The list names the sample.
   - What else makes room is looked for among everything that's waiting, but only so many ways (100), as trying all of them could take for ever. In a rare tangle a person's change then waits for its sample, as the list says, although a few others could have let it land.

**Undo can bring an agent's change forward too.** An agent's value for a knob is waiting, a person turns the same knob, and then undoes that. Undo gives back what the song had, which is the agent's value, so it's heard before its moment. Both are told, with the number of the agent's change.

**Cancelling a waiting edit is undoing it,** recorded as done by whoever cancelled. It takes back that one edit, even if it's in a group, so nothing already heard changes. If a later waiting edit needs it, cancelling is refused, and says which. Cancelling a cue just removes it.

- The edit and its undo both leave the queue, and neither ever lands. So the copy that's sounding is still the right one for later changes: remove a note, cancel that, and the note can be moved.
- If the same thing was changed again in between, and that was undone, the two land together at the edit's own moment instead.
- **What's undone before it lands is never heard,** so nobody is told to wait for it. In a person's list neither it nor its undo is there, and What's happened has it at once, undone, with Redo. An agent's `look` keeps the line of the undo, because agents work with the numbers of what's waiting.
  - An undo stays in the list if it changes what's sounding, or if something else that will be heard is going to change the same thing first.
  - An edit that waits for a recording stays, because it may be heard before its undo.
  - A change can't land before what it builds on is there: a node it sets, a node it runs a cable to, or the removal of what it puts back. So it counts as landing with the last of those.
  - If a rule could still refuse an undo, such as a clip going back to where another is now, or if an older waiting change is still to move the same clip, nobody knows yet when it lands. So what it undoes stays in the list.
  - When a new signature or tempo lands, every moment is worked out again. The bars are somewhere else after a new signature, and with a new tempo `loop` is looked up again. So if one lands before an undo, what was undone may still come first, and stays in the list.
- **What has nothing left to do isn't in the list either,** although it still lands at its moment. Its values were heard early, such as after a person's Redo, or someone has changed the same things since. If any part is still to come, it's listed.

**Launching a clip that a waiting change is still making** brings that whole change forward to the launch.

## Performing

This is beside the song, never saved in it, undone or exported:

- what's launched or stopped on each track, and what's soloed, with who did it
- settings that a hand, a ramp or a player is moving, or has left where they are
- which players are running, stopped, late or failed
- nodes that failed and were switched off

Each says who did it. If a player did, it also says who started that player, so Stop agents finds it.

**Solo** is a list of tracks, each with who soloed it. Anyone can take a track off it. With nothing playing it's done at once, and it stays through a pause, a jump and another player. A sound cable between tracks stays open if it comes from a soloed track, directly or through others, or leads into one, and the rest are shut: the translator says which, and triggers are never among them. A soloed track that's removed doesn't count until it's back. Master can't be soloed. The window is told the list, and the tracks that can't be heard because of it.

**What's performed is handed to the translator:** for each track the timeline, a clip and when it began, or nothing, and for each setting that was taken from the song the value or the line it's set to. It never works out itself who wins. So playing live, `hear` and export are the same code with a different list, and an empty one is the song.

- **The stage keeps the running tick a clip was launched on,** not a place in the song. Going round and a jump leave that as it is. The engine plays the clip by the running clock too, its notes and its curves: a clip of three bars plays evenly while four bars go round, and a held note is held on over it. The tempo is always the song's at that place.
- **A clip that's deleted while it plays leaves its track silent,** and the list says so. If that's undone, it plays on in step.

**What a setting is set to,** first that applies: a hand, a ramp, a running player, what a player left there, the playing clip's curve, the arrangement's curve, the stored value. Then everything that adds to it is added, and the result is kept in range.

**For each setting that's moved or held, the list says** what did it (a hand, a ramp or a player), who, if it's still moving, and what it would go back to: a curve or the stored value. For each running player it says which settings have been taken back from it, and which it gives a value for that a hand or a ramp holds, with whose that is. The window is also told where each such number is, about 30 times a second while the song plays, so that a hand begins from there and not from the stored value.

**Nothing goes back by itself.** Once a hand, a ramp or a player has moved a setting, its curves are off, the clip's and the arrangement's, and stay off when that hand, ramp or player is done. The value stays where it was, also where there's no curve. There are two ways back: someone gives the setting back, or launches a clip that has a curve for it.

- **A hand's number is for the node the windows show,** which is the one in the song. While a swap waits, another one still sounds. If that has the setting in another unit, it doesn't hear the hand, because 90 % would be 90 dB there. The new node has the number once the hand lets go. If the swap comes while the hand holds still, the new node keeps its own value.
- Turning a knob is an edit to the stored value. The hand also holds the setting if it has a curve anywhere, in a clip or the arrangement, even one that isn't playing now, or if a ramp or a player is moving it or has left it where it is. It holds it until the setting goes back in one of those ways. Undoing the edit takes the hand's hold back to its turn before that, if one still stands since the hand took the knob, and otherwise gives the setting back to what a ramp or a player had left there. If there was nothing, the hold ends. Then the setting goes to a player that's still running and moves it, or else to its curve or the stored value. A ramp that has taken over since carries on.
- What sets a value can be a line from one moment to another, not only a number. It follows the unit's scale, as automation does. A ramp goes by the running clock, as a launched clip's curve does, so the song going round or elsewhere doesn't touch it.
- Grabbing a ramp ends it there, with no jump. A finished or stopped ramp holds its value, and taking a knob ends that too, and what a player had left there.
- **A player has moved a setting from the first value of it that's heard.** From then on, when it leaves the setting out, is stopped, failed or taken out, by undo too, or its clip stops, the value stays where it was. If an older player that's still running gives one, that's heard, and the change slides so it doesn't click. When it's only late, the value stays and no other steps in. It leaves a value only where it was the one being heard: if a hand had the setting when the player stopped, there's nothing of the player's to go back to.
- **Giving a setting back returns it to its curve, and that's called turning its automation back on.** It's done for one setting, for a track's, or for everything that's off. A setting that has no curve goes back to its stored value. That's only done one at a time, because there's no automation to turn on.
  - A ramp on it ends, also one still running. Every running player leaves that setting alone until it's started again, and goes on with the rest. A setting's own player has nothing else to do, so it stops. Players' notes play on.
  - **"Back to the song" is only about clips:** it gives tracks back, and leaves every setting where it is. The reply says which settings' automation is off.
- **Starting a player that's running starts it again:** it has all its settings back, `n` is 1 again, and it's the newest. To hand a knob back to a player that's running, undo the hand's edit, or give the setting back and start the player again, in the same `cue`.
- **Starting a player doesn't take a setting that a hand or a ramp holds,** also one that's done. The reply says what's held and by whom. Giving the setting back first, in the same `cue`, lets the player have it.
- **Launching a clip gives back the settings it has a curve for, and no others,** as in Ableton, whoever launches it. It's the same as turning those settings' automation on, so ramps on them end and running players leave them alone. In a row, each clip does that for its own.
  - It happens when the clip starts, not when it's asked for, and also when a clip that's already playing is launched again.
  - What starts at the same moment comes after it. So a launch and a ramp on the same setting, in one `cue`, is a ramp. The clip's own player counts as starting with it, so it keeps its settings.
  - Nothing else counts as a launch: not a clip on the timeline beginning, a loop going round, or a jump.
  - When the clip stops, the arrangement's curve plays, unless something has moved the setting since.
- **Taking a knob ends every ramp already asked for on that setting,** waiting ones too, and whoever asked is told. So a ramp never pulls a knob away from someone who took it later. A ramp asked for after the hand has let go takes over. One asked for while the hand is still on the knob is refused. A ramp always starts from where the setting is at that moment, so one that's waiting still comes if the setting is given back first.
- Taking a knob also takes that setting out of anything still waiting that would give it back, a launch too. So the knob stays where it was put.
- While a hand is on a knob, only that person can give it back. Someone else naming it is refused. Turning everything on, or launching a clip, leaves it out and says so.
- An agent's edit to a setting that a curve moves, or that a hand, a ramp or a player is moving or has left where it is, changes the stored value and doesn't take over. The reply says what's hiding it.
- While dragging, values are heard at once and the edit is made on release. If the window dies, another song is opened or dawai stops, the last value becomes the edit. If dawai crashes, that one drag is lost.
- **Recording writes what a knob is set to, from the moment it's taken,** never what LFOs and macros add, or that would count twice. A recorded turn changes only the curve, not the stored value.
  - **While it's held, writing goes on,** round a loop and through a jump. Only turning recording off ends it, or the clip it's written into stopping.
  - **Let go, the setting stays where it is, and that's written too,** until playing comes to a place where that knob was taken during this recording, in this turn or an earlier one. So letting go never snaps, and a sweep isn't wiped on the next time round. It also ends when someone jumps, or something else takes the setting or gives it back.
  - After a turn longer than the loop, what's between letting go and that place is written over with the last value.
- **It's written into the curve that moves that setting, or would if it weren't off.** If there's none, it's the launched clip's, for a setting on its track, and otherwise the arrangement's. A new curve keeps the old value before the first point and the last recorded one after it. An old curve carries on after what was recorded. One pass, from record on to off, is one group, and undoing it ends the hand's hold too.
- **Recording into a curve turns it on again,** also if it was off before. Once the knob is let go, the curve plays when playing comes to a place where it was taken during that recording, or at the next jump or Play. Until then the setting stays where it is, so nothing snaps when recording is turned off.
  - Players that were already running then leave the setting alone, as when it's given back.
  - If a hand, a ramp or a newly started player has taken the setting since, the curve stays off, as always.
  - A knob nobody takes while recording stays as it was, off or on.
- **Keep doesn't turn anything on.** Settings it writes automation for stay where they are until they're given back. That goes for one that had no curve too, if a hand, a ramp or a player set it last: it's held from then on. Undoing the keep takes away the automation and that hold.

**Stop agents** ends everything agents have waiting or running, including what their players started, and leaves a person's things alone. It cancels the newest first, so none is refused for a later one of the agents' own. One that a person's edit needs stays, and the message says so. What's launched, stopped or soloed stays as it is, and what a stopped ramp or player had moved stays where it is, so the music carries on.

**Players.** One runs for each clip or setting, and starting another there stops the first. Any number can run on the whole song: for each track or setting, the newest that gives something for it is the one that's heard. A clip's own player wins over the song's, and a setting's own over both. If two clips' players set the same setting, the newest wins. Newest means started last: changing a running player's code doesn't move it up.

- **One that isn't ready in time is late.** The written notes play for that loop, its settings stay where they were, and no player behind it steps in. For a player on the whole song, that's only the tracks and settings where it was the one heard, in the last loop it was ready for. So a late drum player never silences someone else's bass player, or one that's ahead of it. If it hasn't been ready yet, there are none. Three in a row stops it.
- **One that fails is stopped at once,** and so is one that hits its limit on time or memory, such as code that never ends.
- **When a player leaves something out, or is stopped or failed,** the next one in that order is heard. If there's none, the written notes play again, but a setting stays where it was ("Nothing goes back by itself", above).

**Players run in a helper,** a process of its own, because some of JavaScript's own functions can't be stopped from inside. Only `players` starts it and speaks to it. It's dawai's own program, started with one extra word, which is looked at before anything else. So it never opens a song, a port or a sound device.

- **Three things stop a player,** in this order: the JavaScript engine's own limits, at 50 ms or 16 MB; a second thread in the helper, which ends the helper at 100 ms; and dawai, which kills the helper if there's still no answer long after that. The first two count processor time, so a busy Mac never fails a good player. The third goes by the clock, so it only makes one late. The first two begin with the player's own code, on top of what it's given, so a big song never stops a small player. Getting ready and clearing up have a count of their own, and running out of that only makes it late.
- **One player runs at a time,** so it's always known which one went wrong. Those about to play go before one that's being tried out. After any failure the helper is thrown away, and the rest run in a new one.
- **Each loop has a JavaScript engine of its own,** so nothing is remembered from one to the next.
- **What comes back can't be over 1 MB,** which dawai checks while reading it.
- **Nothing that asks ever waits for a helper.** If one can't be started, every player is late, and dawai says why.
- When dawai is gone, so is its helper, even one that's stuck.

**Trying something out,** such as clicking a piano key or a sound that isn't in the song, plays it once: through its track if it has one, and always through the final mix. It's never in the song, the log or undo.

**Exporting plays the song,** without launched clips or players, until they're kept.

## Private tries

A try is a list of edits on top of the current song, not a copy. It belongs to whoever made it. When the song moves on, the try is worked out again on the new one, and any edit that no longer fits is reported. Applying it is one change, and one undo.

## The log

One numbered stream of edits, performing and landings, which the window, `look` and "Keep" all read. It's as agreed in [the live playing plan](https://github.com/dawai-app/dawai/issues/5#issuecomment-7971793785), besides what's here.

- **Numbers never repeat,** and come from the song's own count. Edits last as [song-format.md](song-format.md#saving) says, performing lasts until dawai closes. Only beyond 10,000 entries the oldest of it go, once they're older than ten minutes of playing.
- **Every entry says what was there before and what's there now,** for what each track plays, for what's soloed, for the song's course and for what landed. So any of the last ten minutes of playing is found again by walking back from now, and no picture of what was sounding is kept.
- **It's read by number first, and by the running clock second,** because that clock goes back by what nobody heard. Walk back to the first entry that isn't later than the moment.
- **An edit or a cue that has to wait has its landing in an entry of its own.** What lands right when it's asked for is in the same one. A landing says what it really changed, if that isn't just what its edits say.
- **One press of Play, Pause or a jump is one entry,** with who pressed it and which waiting cues it took out. One that changes nothing has no entry. Cutting what rings while the song plays is a Pause here. If something lands in the middle of a press, that has an entry of its own, and what the press does after it is in a second one.
- **What's only worked out ahead is never in it.** What has landed stays landed, so nothing is taken out again.
- **A ramp that arrives has no entry:** its line says when and where.

**Two records are beside it,** on the same clock and without numbers, for ten minutes of playing, so a pause doesn't use them up: what hands did, and players' notes, 64 MB of those at most. They say how far back they reach. "Keep" never reaches further back.

## The engine

- One audio thread, blocks of 32 samples. The plan keeps tracks apart, so more threads can come later.
- A new plan is built away from the audio thread and swapped in. A node that's in both plans keeps what it remembers.
- **When a plan is swapped in, notes and settings change on the exact sample.** Sound cables come and go so that it's done by the start of that block, up to 0.7 ms early, and what's already sounding fades over 5 ms so nothing clicks. Something new that starts from silence doesn't fade, so a new drum track's first hit is whole. If it sounds by itself, it's heard from that block on. When something inside a Notes box changes, notes already sounding finish as they were, and new ones use the new patch.
- **What makes another patch in a Notes box:** a node, a cable or an entry in a list comes or goes, a node in it is switched on or off, or a list gets another recording. So does a cable that makes the box run later or earlier, because what moves it is delayed. Then the old box rings on until its notes are over. At most four old ones do. After that the oldest fades in 5 ms. In `Mono` and `Legato`, and in a choke group, new notes also end what sounds in the old ones.
- **Numbers aren't another patch,** also those in lists and how far a cable moves a setting. Held notes follow them. Nor is a recording that arrives where there was none yet.
- **A deleted or moved note ends when the plan takes over,** even with `until` at "The end", and also when it's over and only its tail rings. It fades in 5 ms, as a choked note does. A note that's only behind us, or was played in an earlier time round, isn't deleted and rings on. So does one that a launch let go, whatever plan comes next. One that only gets shorter or longer ends where it's written to end now.
- **A plan can come early and wait for its exact sample.** One that comes late is taken at the next block. A new note that has begun since the moment it was meant for then begins at once if that's no more than 50 ms ago, on top of what the nodes delay. It ends where it's written to, but sounds at least as long as it's written, up to 50 ms. No later plan cuts that short unless it deletes the note. A knob never waits: it counts at once, and also for the plans still waiting.
- **How dawai hands plans over:** each moment that something lands on gets a plan of its own, for exactly that sample. The player takes them one after another, and each only once the one before is heard everywhere. If the next would have to wait for that, two at most are on their way, and what lands meanwhile shares the plan after them. So quick edits never queue up. How often a plan comes late is counted, and `how are you` says it.
- **Every plan brings along where the song has to be:** from this sample on, on this exact place in a tick, going round from here to here. The stage knows that and the player follows it. So the two are never apart for good, also after a plan that was refused, or two new tempos in one plan. It's a thing of its own that a plan happens to carry, so a tempo that moves needn't come with a plan (#429).
- **A new tempo that comes late is taken as if it had come on time.** If that puts the song forward, notes that began in the bit that's left out begin at once, by the same 50 ms. If it would put it back, the song waits: no tick is played twice. Nothing that rings is cut.
- **A jump comes along in a plan like that,** a cue's and a person's alike. The player goes there right on the sample the cue lands on, and by hand as soon as an edit by hand is heard: what sounds is let go, except a launched clip's notes, echoes ring on over it, and what's held there plays the rest. If the player can't take that plan, the song stands still, and `how are you` says why.
- **A cue's stop tells the player its exact sample.** Nothing that's due on it is played, and everything before it is.
- **A person's hand comes first here too.** If they press Pause in the few hundredths of a second between a cue landing and being heard, the song goes on from what they heard, and that cue is gone. If they jump then, the song ends up where they want it, also if they press Pause before that jump is heard. The cue's place may be heard until then, for as long as an edit by hand takes.
- **Another stretch to go round comes along in the same way,** or none any more. That isn't a jump: the song stays where it is, to the exact sample, and nothing is let go. A note that sounds is let go where the song goes back, except a launched clip's, or where it's written to end if it doesn't. What rang on from before the song last went back rings out, whatever plan comes.
- **Play after a pause or a stop goes the same way:** the same player begins again where the song stands, as soon as a jump by hand is heard, and echoes ring on over it. The plan says that the song begins there, because the running clock can be a little behind what the player had played. **A stop takes back every start asked for before it.** So a Pause right after Play leaves the song still, for good.
- **Everything that rings can be cut with one action,** whatever makes it, such as an echo that gets louder by itself. The player is let go: it fades in 5 ms, and the next Play makes another, which has nothing in it. The song, its undo and its history stay as they are. The window has a request of its own for it, `silence`, which also pauses if the song plays, and like Pause takes the sound away until the person presses Play. **A person's Pause never cuts,** because an agent can have stopped the song just before. An agent does it with a `stop` that's asked for while the song stands still already. Two stops that land at one moment are one stop. It also cuts what rings on of a song that was open before. It doesn't go through the song's thread, so it works while that's busy or hangs. Quitting does the same after a second.
- **Another player is only made** for the first Play, for another rate, for a Play that's heard after one that wasn't or the other way round, after a node has failed, after what rang was cut, and where the one there can't follow: it has refused a plan, or there's no sound device that runs. Then what still rings fades in 5 ms.
- **What goes round lasts at least 5 ms.** If a new tempo makes it shorter, the song plays on through its end.
- **A plan says which tracks begin afresh,** as with a launch. There the rest of a held note plays from the moment on. An edit never does that.
- **A node that failed stays off when plans change.** Switched off and on again, or by `restart`, it gets another try: as a new node, with nothing in it. In a Notes box that's the whole box, and what sounds rings out in the old one.
- **Every position is worked out from ticks,** never by adding up. So a loop is as exact after ten hours as at the start.
- **The tempo must be able to move while the song plays,** smoothly and many times a second. That isn't built yet (#429), but nothing may make it harder. So a changed tempo never needs another player, or the engine to start again. And nothing that comes from beats or bars is worked out in samples once and then kept: it follows the tempo of now.
- Nothing is reserved or freed on the audio thread, and nothing there waits.
- **Delay is evened out wherever sounds meet:** inside a patch, at sends, at the final mix and at triggers. A node is as late as the latest thing that reaches it, be it a sound, a trigger or a control, and everything else that reaches it waits.
- **So each node runs in its own time.** After a limiter that makes the sound 3 ms late, a level's curve, its switches, the LFO that moves it and where it thinks the song is are all 3 ms later too. What's asked for at a beat then lands on that beat of the sound. The engine says how late the whole mix is, and a render leaves that much off its start.
- Adding or removing a node that delays moves other tracks by a few milliseconds. That's the one case where an edit elsewhere touches them, so they slide to the new timing, always at the same speed: 1.2 ms in a second, which changes the pitch by 2 cents. A limiter's 3 ms take 2.5 seconds. What's further than 4.8 ms would be out of time for too long, so it fades over in 20 ms instead, and every cable that changes does so at the same moment. Another change on the way goes on from where it is. The mixing architect tried a quick crossfade for 3 ms, and it was audible. Nobody has heard the 20 ms yet.
- **When a loop goes round in the middle of a block,** switches change on the exact sample, and numbers slide so as to be there by then, as they do for any step seen coming. The song's place, as nodes see it, jumps at the start of that block. It's then the loop's start less the samples still to go, so it's exact from the jump on. Each time round starts on the sample nearest to where it should, worked out from how many times it has gone round.
- **Whatever would click slides or fades for 5 ms instead.** One rule holds for all of it:
  - **Seen coming: it arrives on its moment.** That's a point in a curve that holds, a loop going round to another value, or whatever an edit changes on a moment: a number, a mute, a cable that comes, goes, opens or shuts. The slide is over by the start of the block the point falls in, up to 0.7 ms early. So a drum that starts right on that beat is whole, and one that starts as the level goes off is silent. If the point before is less than 5 ms away, it slides over what there is.
  - **Not seen coming: it begins when it comes.** That's a knob, an edit that comes late, a jump by hand, a cable that someone shuts at once, or a node that fails. If one comes during a slide, it goes on from where that has got to. **A setting that's changed again within 40 ms slides for as long as the time between changes,** so a knob turned by hand moves evenly and not in stairs. Where a curve sets it, it's 5 ms as ever, so as to be on time at the next point.
  - **So the engine takes a plan some 6 ms before its moment.** Until then, notes, switches and curves are still the plan before's. Only what's joined up in another way changes when the plan is taken: which notes choke each other, and cables that move a setting. A new timing begins to slide then too.
  - **The engine only takes a plan once the one before is over everywhere.** So what lands closer than that before something else waits and goes in one plan with it. An edit for now, just before a bar on which something lands, is then heard on that bar, up to about 10 ms late, plus what the nodes delay. What's asked for on the bar is right. A jump never waits.
  - Switches, choices, `Count` and `Pitch` don't slide. They change on their exact sample.
  - **A node can ask for a switch's fade as well:** a number from 0 to 1 that follows this same rule. That's how `mute` works, so a track un-muted on a beat has that beat's kick whole.
- A switch changes at most once in a block. If it's asked to change twice, the second is what's heard.
- A node that gives something that isn't a number, or is over 120 dB, or fails, is switched off, and sound passes round it, just as late as before. What it was giving fades out over 5 ms. `cue` turns it back on.
- **Every sound cable that leaves a track for another can be shut and opened at once,** without a new plan, fading over 5 ms from when it's asked for. One that's shut before playing starts is silent from the first sample. That's how soloing works. The engine isn't told why.
  - **Every plan says all the cables that are shut,** and so does a new player. A cable that's new begins like that, with no fade. One that goes on is as open as it is, and is where the plan wants it by the plan's moment. So nothing has to be asked for after a plan, and a late plan is never half right.
  - **A solo that changes with nothing else** asks for just the cables that change, to be there on the sample it lands on. What's asked for counts for the plans that wait, too. Only cables of the newest plan can be asked for, and the next plan says the rest. If there isn't room to ask for all of them, none is asked for and a plan says everything.
  - **A cable that goes elsewhere and keeps its id** is a new cable there. What's left of it where it was stays as open as it was while it fades.
- It gives each track's peak and energy at its `out`, with the time in the sound they belong to, about 60 times a second. The window draws meters from them, and any can be dropped. **Today** it's the peak on each side of each track's `out`, for Master after its limiter, about 30 times a second, sent with the place and without a time of its own. The player is ahead of what's heard by what the sound device has asked for. The song's thread only asks while a window is connected, and after a pause until nothing has been heard for 12.5 seconds, for a slow echo. Muted, it still tells how loud the song is.
- **At the end of the song** it plays on in silence until someone stops it, so launched clips and later edits carry on. An export ends with the last timeline clip, and what's still ringing.
- A note that's sounding ends when an edit removes it, moves it, or shortens it to before now. One that's shortened gets its box's ordinary release, and one that's removed or moved fades in 5 ms.
- Notes end at the end of their clip or loop. Starting partway through a held note plays the rest of it. On stop or a jump, notes are let go and echoes ring out. A launched clip's are only let go on stop. Once stopped, the song stands still and the engine goes on running, so whatever still rings is heard.
- **There's one offline render,** through the same code. It takes the song or a try, what plays, where to listen (many places in one pass), the sample rate, a run-in and what to do with the tail. It hands sound over in pieces, gives the notes each track played, reports progress and can be cancelled. Export, stems, `hear` and "turn into a sample" all use it.
- A source that's switched off is silent. An effect that's switched off lets the sound through.
- **Recordings are held in memory,** up to a quarter of the Mac's. Slices count too, because each is a copy. One that won't fit is refused, and the message says how much is used. The processor only gets a warning: nothing is refused for it.
- **Recordings come from WAV, AIFF, FLAC, MP3 and M4A files,** whatever the file is called. A damaged or cut-off file is refused, with the reason. One channel goes to both sides, and of more than two only the first two are used. Once songs exist, how a file is read can't change where its sound starts or how long it is: slices and loop points are stored in frames, and would all move.
- Anything random is worked out from the node, the note and the position, so a render is the same every time.

## Built so it can be tested

- The program runs with no window and no sound device, on a clock a test can step as fast as it likes.
- The data folder and ports are given at launch, and none has a built-in value: `dawai --data <folder> --agents-port 0 --window-port 0 --songs <folder>`. Port 0 means any free one. It refuses `~/.dawai`, `dawai-safe-copies`, 8787 and 4173, and a window port that's taken. Without the agents' port, or its files for agents, it starts without agents. The check on folders is in `song`, so it also holds for songs.
- **It opens the song that was open last,** which it keeps in `last-song.json` in its data folder. The first time, it makes "First song" in the folder after `--songs`: an ordinary song of the person's own, made whole or not at all, with an empty history. If the last song can't be opened, it says which and why in words for a person, with where it is and exactly what's wrong on the line before, ends with 3 where any other refusal ends with 2, and opens nothing else. `--first-song` then opens First song. If that's the one that can't be opened, it's left as it is and a fresh "First song 2" is made beside it. One that's only open in another dawai is left alone too, and dawai says so. `--song <folder>` opens or makes a certain one.
- **The song is saved all the time,** and nobody has to say that they changed it: the one thread that has the song hands on what's new after everything it does. Windows are told when saving fails and when it works again. A window that asks for everything to be saved is answered once the disk has it, or after a second that the disk is slow. Nothing else waits for that answer. When dawai is asked to stop it hands the last changes to the disk, fades out what plays, waits until they're written and only then ends, with 4 if that fails. It waits 20 seconds at most, and 2 for a song that's kept nowhere. On a nearly full disk there can be room for each change and none for the song's own file. Everything is saved then, so nobody is told that it isn't. **After a fault in that thread nothing more is saved,** because the song may be half changed. What was handed on before is written, so it opens as it was just before. What plays goes on until a person presses Pause or silences it. Then the sound device is closed, and nothing plays again until dawai is opened anew.
- **There are two ports,** one for agents and one for the window, each with a secret of its own. The `dawai` crate opens both and hands them on. Secrets never go on the command line, where any program can read them, and are never printed, because that can end up in a log.
- **The window finds its secret in `running.json`,** as `window_secret`. It's new each time dawai starts. A web page also has to be one that dawai was started with, by its exact address: `--window-page http://127.0.0.1:5000`. Any page can come as `null` or `file://`, so those can never be given.
- **What the window and dawai say to each other** is in app/link/messages.ts, with an example of each message in crates/link/messages/ that both sides' tests read. An edit is a list of steps, and a step can also be one of the larger actions, by the same functions in `song` that agents use. The window never works out what one comes to: it shows it once dawai has answered. The answer also says what the edit did that isn't plain from the change, such as a track that lost its trigger. A window gets the whole song, then each change in order, and the whole song again whenever it has fallen too far behind.
- **One dawai uses a folder at a time.** It holds the system's lock on `running.json` in that folder, which the system lets go of even after a crash. When it's ready, it puts one line in that file and on standard output: `{"ready":true,"agents_port":40123,"window_port":40124,"song":"/songs/First song.dawai","notes":[]}`. `notes` is what was wrong with the song when it was opened, for a person. If another program has the port for agents, dawai starts anyway: `agents_port` is then `null`, and `no_agents` says why and what to do. In the file it has the window's secret as well. The file is how a window that's opened again finds the dawai that's still playing. It's only true while the lock is held, and only this user can read it.
- **It stops when the system asks it to,** not when whoever started it goes away, so closing the terminal it was started from doesn't stop it. Once they're gone nobody reads what it prints, and that never ends it.
- **For tests, `--stepped` stops the song's clock,** and it only goes on when it's told to. dawai then takes one JSON request a line on standard input, after the ready line, and answers each with one line: play, pause, silence, go on by so many samples, render to a file, what's sounding, has everything landed, how are you. There are no edits: those come from agents and the window. A line it doesn't understand changes nothing. When standard input closes it runs on. With `--muted` it plays on the Mac's sound device, which only gets silence, and takes the same requests, and one more: keep what plays, which writes the sound to a file just as the device would have been given it. With neither it never reads standard input, and it plays 24 dB quieter than the song, so that the first Play is never loud wherever the Mac's volume was left. `--louder` makes that 12 dB, and `--full-level` is the song's own level. With no sound device it refuses to play, and says so.
- **What isn't known is never 0.** Without a sound device the answer to "how are you" says that dropouts, the longest wait and memory reserved are not known. It also says whether everything is on disk, and if not, why.
- **One command makes a sound file and stops:** `dawai render --test-song 1 --to song.wav`. It opens no folder or port, and refuses a file that's there already or a place in another app's folders. It ends once nothing has been above -60 dB for 2 seconds after the last clip on the timeline. It listens for 12.5 seconds, because the slowest echo repeats every 12, and what comes after the end is only written if something is heard there. What never goes quiet is faded out 30 seconds after that clip, and the answer says it was still sounding. An export of the whole song ends the same way. `--test-song <number>` is a small built-in song for tests, a different one for each number, that nobody saves. dawai also starts with one if it's given in place of `--songs`. `--first-song` renders our own first song (#380).
- **The song has one owner:** a struct with the stage, the translator and the player, on a thread of its own. Agents, the window, the clock and tests ask it in turn. After each request, and while nobody asks, it does a piece of working out what held edits wait for. Rendering is the same as playing, sample for sample.
- On the Mac there's a muted mode: the real sound callback runs, and silence comes out. What's measured is the sound before the mute.
- **Whether what plays is heard is up to the person.** Once they press Play or "Hear it", what plays is heard until they pause, also when an agent stops it and starts it again. Before that, after a pause, and after another song is opened, what an agent starts plays with the sound off. "Hear it" turns the sound on for what's playing, and counts as their Play (the owner, 24 December 2026). So the first sound, and the first after a pause, is always the person's. With no window open, what plays goes on being heard, but once it stops, what an agent starts is silent. So it is when dawai has to stop the song by itself, because the player can't go where the song went. While the sound is off, the song plays as usual and only the last step before the device is silent. The agent and the window are told so, and "Hear it" doesn't start the song again. None of this is saved.
- **The sound device is open on silence before anyone presses Play,** so the first Play is heard with the next samples it asks for. One after a pause is heard as soon as a jump. The song's thread makes each player, and plays its first block before handing it over. The one before fades out in 5 ms. A minute after the last sound of a paused song the device is closed, until the next Play. **The first second that's heard on a device is quieter:** it begins 20 dB under its level and rises evenly to it, because nobody knows yet how loud that device is turned up. Only what can be heard counts, and only another device does it again. Every other Play is at its level from its first sample. While a song plays, its thread looks every 10 ms how far the sound has got, before anything else.
- **When the sound device or its rate changes, or it stops because the Mac slept,** dawai goes on from the same place in the song. The same player moves to the other device, with its echoes. Only for another rate is the plan made again. It looks ten times a second. A device that has played counts as stopped after a second. One that hasn't begun yet gets five, because Bluetooth headphones are slow, and longer each time it fails. With no device, it waits for one.
- **A device that's just been opened gets silence first,** and the song waits, until it has run for a quarter of a second without a fault, or for 2 seconds at most. On the Mac, sound sometimes came late in the first half second (#318). The song then begins whole. If one was playing on another device, it fades in again. Faults before it are counted apart. A device that can't say how it runs gets the song at once.
- **dawai never changes the Mac's own sound settings:** not the volume, the device, or the device's rate or format. It asks for 128 samples at a time, for itself only, and takes whatever number comes.
- **What goes to the device is never louder than the song's own level,** and never over what a device can play, whatever a node gives. It's held there before it's turned down, so a quiet setting stays quiet.
- It counts dropouts, the longest callback against what's allowed, nodes switched off, and memory reserved on the audio thread, and these can be read while it plays.
- A random valid edit, and a random one that must be refused, can be made from the descriptions alone.
- Two songs can be compared exactly. "Has everything landed?" and "what's sounding now?" can be asked.
- The same edits, seed and clock give the same sound, sample for sample, on one build and one kind of processor. Between the sandbox and the Mac, compare with a tolerance.

**On the Mac:** songs are in `~/Music/dawai`, and dawai's own files in `~/Library/Application Support/org.dawai.app`. Agents connect at `http://127.0.0.1:7373/mcp/<key>`, and the port and key stay the same after a restart. dawai answers only this Mac, and refuses web pages it doesn't know.

**Agents:** the key and the list of agents are two files in dawai's own folder, `agents-key` and `agents.json`, which only this user can read. The key never appears in a log or an error. An agent's permanent id is random, because songs are copied between Macs, and it's on disk before its first answer. The person's own id and name are beside them, in `person.json`. A wrong key gets 410 with a sentence for the person: some apps take 401 or 403 for "sign in". Any request that says it's from a web page is refused, even with the key.

## Not proven yet

- Sound on a real Mac when headphones are pulled out, the sample rate changes, the Mac sleeps and wakes, Bluetooth headphones are slow to begin, or there's no sound device. All five were only tried with a pretend device (#99).
- Landing with real sound: the test had no engine.
- Whether a quarter of the Mac's memory is a good limit for recordings.
- Fading nodes and cables in and out, and old notes finishing beside new ones.
- Whether another app ever uses port 7373 on the owner's Mac. Nothing did when the Tester looked, on 23 December 2026, and neither folder existed yet.
- Speed with a full-sized song, in the real engine. Without Notes boxes, one core plays about 700 tracks of seven simple nodes, on a busy Mac.
