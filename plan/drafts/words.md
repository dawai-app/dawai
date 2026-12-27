# The words in dawai's window: today and new

**A draft. Nothing in the app or in plan/look.md has changed.** It's read from the code on main at `3b49ac30`.

The tone is settled: plain terms that say what a thing is, nothing unnecessary. A first few renames are [#1708](https://github.com/dawai-app/dawai/issues/1708). The rest isn't built until it's been seen.

## How the new words are chosen

- Words musicians know from other music programs: capture, automation, scene, output, sidechain, quantize, bounce, map.
- A label is one to three words. An explanation goes in the hint on pointing, in one short sentence.
- An empty place says what it is or what to do.
- A notice says what happened, then offers the action.
- Warnings about loudness, lost work and what gets replaced keep their full meaning. So do the words a screen reader reads.
- Names in song files and in the agents' tools don't change. Where the window would then say something else, it's in [the last table](#where-the-window-and-the-agents-would-differ).

In the tables, `{name}` and the like stand for what the app fills in.

## The most seen

| Where | Today | New |
|---|---|---|
| Top bar | Keep what I’m hearing | **Capture** |
| Left, under the macros | Record moves | **Record automation** |
| Left | Ramp | **Fade** |
| A knob’s menu | Ramp… | **Fade to…** |
| Under a macro | Moves 2 things | **2 mappings** |
| Under a macro | Moves nothing yet | **Not mapped** |
| Under a knob | moved by Energy | **Mapped: Energy** |
| Right panel | About to land | **Coming up** |
| Right panel | What’s happened | **History** |
| Right panel | Players | **Generators** |
| Right panel | Add player | **Add generator** |
| Right panel | Keep as notes | **Convert to notes** |
| Next 8 bars, empty | What’s about to change shows up here, in the bar where it lands. | **Upcoming changes** |
| History, empty | Changes to the song show up here, and any of them can be undone. | **Changes show here.** |
| Sound, a compressor | Listens to Break | **Sidechain: Break** |
| Automation turned off | Turn automation back on | **Re-enable automation** |
| Clips | Add a row | **Add scene** |
| Clips | Launch row 3 | **Launch scene 3** |
| Clips menu | Put in the song | **Add to Song** |
| Master tab | Set Push to reach −14 | **Match −14 LUFS** |
| Note tools | Snap to grid | **Quantize** |
| Editor | Turn into a sample | **Bounce to sample** |
| Sound, the Add panel | Find a box | **Find a device** |
| Measurements | Loudness, balance and clashes, in numbers. Agents get the same ones. | **(removed)** |
| Editor, nothing picked | Select a track to see its notes and its sound. | **Select a track.** |
| A track with no clips | No clips yet. Double-click to add one. | **Double-click to add a clip.** |

Hints on pointing:

| On | Hint |
|---|---|
| Capture | Puts the last bars you heard into Song. |
| Record automation (while on: **Recording**) | Records the knobs you turn. |
| Fade to… | Moves this knob over a number of bars. |
| Generators | Writes new notes each time round. |
| Match −14 LUFS | Turns the Limiter’s Push to reach −14 LUFS. |

## Everything, place by place

Only words that change are in the tables. “Kept” lists the rest of that place.

### Top bar

| Today | New | Hint or note |
|---|---|---|
| Keep (narrow window) | Capture | |
| Hear it | Unmute | An agent is playing with sound off. |
| {names} is playing with the sound off. Agents can start it too, and you’ll hear it. | {names}: playing muted | |
| Pause (Space). Shift Space also silences what rings. | Pause (Space) · Stop all sound (Shift Space) | |
| Back to the song | Back to Song | |
| Only {tracks} are heard | Solo: {tracks} | |
| Not heard yet | Restart to hear | Pause, then Play, to hear recent changes. |
| This is you, at this Mac. | You | |
| Here. It used dawai in the last ten minutes, or has something waiting or running. | Active | |
| Quiet. Nothing from it for ten minutes. | Idle | |
| Working now. | Working | |
| Can’t reach dawai since you made a new key. · Connect again | Key changed. Reconnect | |
| Loop {bars} (L) · {who} is about to loop {bars}. Cancel (L) · {who} is looping {bars}. Stop looping (L) | Loop {bars} (L) · {who}: loop queued (L) · {who}: looping {bars} (L) | |

Kept: Play, Pause, Song, Clips, Sound, Stop agents, Clear solo, Loop, Not saved. Kept in full: “{why} If you quit dawai now, your last changes are gone.” and “dawai can’t save yet. When dawai stops, everything you and agents did here is gone. Closing this window doesn’t stop it.”

### Left: macros, Ramp, volume

| Today | New | Hint or note |
|---|---|---|
| Ramp (heading) | Fade | |
| What to ramp | Fade what | Screen reader only. |
| Record moves | Record automation | |
| Press Play to record. | Press Play to record | |
| Moves 1 thing / {n} things | 1 mapping / {n} mappings | |
| Moves nothing yet | Not mapped | |
| What it moves | Mappings | |
| What {name} moves | {name} mappings | |
| + Macro | Add macro | |
| No macros yet. | No macros | |
| Turn automation back on: {what} | Re-enable automation: {what} | |
| moved by {name} | Mapped: {name} | |
| Held | Overridden | |
| Automation back {when} | Automation returns {when} | |
| Starts quiet each time | Starts quiet | |
| Volume. Only what you hear here. It never changes the song, or a file made from it. | Your listening volume. Not exported. | |
| Volume. dawai was started muted, so nothing is heard here. To hear it, start dawai without --muted. | Started muted. Restart dawai without --muted. | |
| Volume. dawai has no sound on this Mac, so there’s nothing to turn up. | No audio output on this Mac. | |

Kept: to, over, bars, Start, Rename, Remove, Volume, Muted, No sound, Automation off.

### A knob’s menu and a knob’s marks

| Today | New |
|---|---|
| Ramp… | Fade to… |
| Show its automation | Show automation |
| Move this with… | Map to… |
| What moves this | Mappings |
| Have {macro} move the tempo | Map {macro} to tempo |
| Only a macro can move the tempo. | Only macros can map to tempo. |
| A new macro | New macro |
| + Move something else… | Add mapping |
| What {source} should move on {effect} | {source} → {effect} |
| Pick what {name} should move | Pick a knob for {name} |
| Pick where {name}’s sound should go | Pick an output for {name} |
| Nothing to move here | No knobs here |
| Only an LFO or envelope can move this. | LFO or envelope only |
| This can be set, but not moved. | Can’t be modulated |
| {who}’s ramp / a ramp | {who}’s fade / a fade |
| Something else is moving it. · Automation is moving it. | Modulated · Automated |
| Held where {who} left it. · Left at {value}. | {who} set {value} |
| Automation off since {who}. | Automation off ({who}) |

Kept: Type a value…, Turn back on, Back to {value}, Clipped, Automation.

### Right panel: Agents

| Today | New |
|---|---|
| About to land | Coming up |
| Nothing is waiting to land. | Nothing queued |
| No longer waiting | No longer queued |
| Paused. These land once you press Play. | Paused. Press Play. |
| It may be heard until its undo lands. | Audible until undone. |
| Waits for | After |
| on Play · next bar · in {n} bars · {n} bars left · when loaded | unchanged |
| Players · No players yet. | Generators · No generators |
| Add player · Open a clip first, then add a player to it. | Add generator · Open a clip first. |
| Vary the notes · Repeat some notes | Vary notes · Repeat notes |
| Keep as notes | Convert to notes |
| Start again | Restart |
| No longer listed | Removed |
| What’s happened | History |
| Changes to the song show up here, and any of them can be undone. | Changes show here. |

Kept: Agents, Sounds, Master, About, Cancel, Stop, Start, Remove, Undo, Redo, Change, Show it.

### Song view: tracks, clips, ruler

| Today | New |
|---|---|
| No tracks yet · Add one, or ask an agent to start something. | No tracks · Add a track or ask an agent. |
| No sound yet. · This track has no sound yet. | No instrument |
| No clips yet. Double-click to add one. | Double-click to add a clip. |
| Add a track after | Add track below |
| Loop these bars | Loop selection |
| Insert empty bars before | Insert bars |
| Remove and close the gap | Delete time |
| Double-click to name a part of the song | Double-click to add a section |
| Name a section here | Add section |
| Select its bars · Remove with its bars | Select bars · Remove with bars |
| Back to the start (Shift ,) · Back to {section} (,) · On to {section} (.) | Start (Shift ,) · Previous: {section} (,) · Next: {section} (.) |
| There’s no section after this one. · There’s nothing more after this. | Last section · End of song |
| Follow the zoom (Grid menu) | Adaptive |
| Where I heard them / From a bar | Original position / From bar |
| Where should this bar go? / these {n} bars | Place captured bar / {n} captured bars |
| The song jumped while you played, so they have no place of their own. | Playback jumped. Pick a bar. |
| Start {name} | Start {name} (unchanged) |
| Use the newest {n} bars | Last {n} bars |
| Keep (that box’s button) · Change what was kept | Capture · Change capture |
| Stutter fills · Drag along a row to repeat the sound in steps of that length, like a stutter. | Stutter · Drag to add stutter. |
| By keyboard, the arrows choose a place on a row, and Return puts a fill there. | Arrows move, Return adds. |

Kept: Add a track, Open, Rename, Duplicate, Move up, Move down, Remove, Copy, Split, Cut, Paste, Mute, Solo, Remove the loop, Grid, 1 bar, Off, Triplets, From bar, How many, Where they go, Selected bars, Clip.

### Clips view

| Today | New |
|---|---|
| Add a row · Row {n} · Row name | Add scene · Scene {n} · Scene name |
| Launch row {n} | Launch scene {n} |
| This row is empty. · This row has no clips. | Empty scene |
| Empty slot on {track} | Empty slot: {track} |
| Open without launching | Open only |
| Put in the song | Add to Song |
| Copy to Clips | Copy to Clips (unchanged) |
| This clip is in Clips already. | Already in Clips |
| dawai can’t launch clips yet. This opens it below. | Can’t launch yet. Opens the clip. |
| The launched clip · {clip}, from Clips | Launched clip |

Kept: Launch, Stop, Stop all, Stopped, Master, Replaces, Goes at bar {n}.

### Sound view

| Today | New |
|---|---|
| To {track} +{n} · To nowhere | To {track} +{n} (unchanged) · No output |
| Where {track} goes | {track} output |
| Where goes | Output |
| Send it to… · + Send it to… | Add send… |
| Move it to… · Move it to another track instead of Master | Output to… |
| Its sound goes to · {name} goes to {place} | Output · {name} → {place} |
| Nowhere, so nobody hears it. Other tracks can still listen to it. | No output: silent |
| Nowhere, so it can’t be heard. | No output: silent |
| {track} can’t go to {other}. … and sound can’t go in a circle. | Can’t route to {other}: feedback loop. |
| {who} removed {name}, so {track} doesn’t go there any more. | {who} removed {name}. Send gone. Undo |
| Coming in: | Inputs: |
| Listens to · Listens to {track} · What {name} listens to | Sidechain · Sidechain: {track} · {name} sidechain |
| Its own sound · Nothing | Internal · None |
| After its level · Before its level / Before · Even when muted / Even when it’s muted | Post-fader · Pre-fader · Ignore mute |
| Where {name} takes it | Tap point |
| muted, but this still hears | Muted, still feeds sidechain |
| Back from | Return from |
| Mixer (the last box) | Mixer (unchanged) |
| The whole track · Goes in | Whole track · Add to |
| Notes box | Voice group |
| In a new Notes box · Beside what’s there, so it gets louder | New voice group · Layered: gets louder |
| One Notes box can’t go in another. | Voice groups can’t nest. |
| {name} works on the whole track, so not in a Notes box. Choose “The whole track” above. | {name}: whole track only |
| Follows notes, so it goes in a Notes box. | Needs a voice group |
| Makes sound · Changes sound · Moves settings (headings) | Instruments · Effects · Modulators |
| Change {name} to · Add to the sound | Replace {name} · Add device |
| Change to… (menu) | Replace… |
| Move earlier / later · It’s first already. / last | Move left / right · Already first / last |
| Two sounds join there. | Signal merges here |
| A copy would move nothing yet. | Copy has no mappings |
| Move out of {group} · Move into {group} | unchanged |
| Connect to… · Drag to connect it | Connect… · Drag to connect |
| It isn’t joined up, so nothing is heard from it. | Not connected: silent |
| Start it again | Restart |
| Fit everything in the window | Zoom to fit |
| Nothing to set here. | No settings |
| {name} isn’t working / is off, so nothing goes back. | {name} failed / is off: no return |
| + Add a recording · Choose a recording | Add sample · Choose sample |
| There are no recordings in this song yet. · Find a sound | No samples yet · Browse sounds |
| Group (drums) · Cuts off · Drums in the same group stop each other, like a closed hat stops an open one. | Choke group · Chokes · Grouped drums choke each other. |
| Add a row for each drum to get a step grid. | Add drums to get steps. |
| This box’s Lowest–Highest has no free note. · This box only plays {low} to {high}. | No free key · Range: {low}–{high} |
| {drum} already plays on {key}. | {key} is used by {drum} |
| Slices of {name} · Cuts change there too. | Slices: {name} · Shared cuts |
| Not cut yet. · Cut into equal parts · Cut at each hit · + Add a cut · Remove cut | No slices · Slice evenly · Slice by hit · Add slice · Remove slice |
| Put on keys · One key each from C2. Replaces the recordings listed here. | Map to keys · From C2. Replaces listed samples. |

Kept: + Add, Open, Rename, Duplicate, Switch on, Switch off, Remove, Zoom in, Zoom out, Master, Tracks, New track, New track with {effect}, Play, Slice.

### Sounds tab

| Today | New |
|---|---|
| Find a sound · Find a sound or effect | Search sounds |
| Recordings (heading and filter) | Samples |
| Effects go at {place} · Effects: select a track first. | Adds to {place} · Select a track |
| Use puts it on {track}. Add makes a new track. | Use: {track} · Add: new track |
| Adds a new track · Adds to {track} | New track · Adds to {track} |
| Select a track first. | Select a track |
| Nothing here fits “{words}”. · Look in everything · Type more to narrow it down. | No matches · Search all · Type to narrow |
| There are no sounds to add yet. | No sounds |
| In this song · Coming into this song | In this song · Importing |
| Import a file… · Not imported. | Import… · Import failed |

Kept: All, Instruments, Effects, Show, Add, Use, Rename, Remove, Waiting, Reading.

What each sound says under its name. Kept: Bright and buzzing, Plain and smooth, Bells to metal, A plucked string, Drum, Hi-hat, Darker or thinner, Warm to broken, Thicker and wider, Sweeping swirl, Bass and treble, Narrower or wider.

| Sound | Today | New |
|---|---|---|
| Noise | Hiss hit | Snare, clap |
| Echo | Repeats in time | Synced delay |
| Room | Reverb, small to huge | Reverb |
| Compressor | Evens loudness | Evens dynamics |
| Sampler | Plays a recording | Plays samples |
| Grains | A cloud of tiny pieces | Granular |
| Notes box | An empty one, for a layer | Empty layer |
| Multiply | One sound times another | Ring modulator |
| Delay | Only the later sound | 100 % wet |
| Level | Louder or quieter | Gain and pan |
| Envelope | Rises and falls with each note | Per note |
| LFO / Free LFO | Back and forth, in time / in Hz | Synced / in Hz |
| Touch | How hard a note is played | Velocity |
| Follow | How loud another sound is | Envelope follower |
| Random | A new value each time | Sample and hold |
| Gate | Cuts what’s quiet | Noise gate |
| Stutter | Repeats while on | Repeats while on |
| Limiter | Holds a ceiling | Sets a ceiling |
| Clap (ready-made) | Three hands, one room | Room clap |
| Snare (ready-made) | Body and rattle | Snare |

Each device also has a longer description, which agents read too. Wherever the window shows one, it should show the line above.

### Knob names

Only those a musician would look for under another name. The others stay.

| Device | Today | New |
|---|---|---|
| Filter | Reso | Resonance |
| Room | Wait | Pre-delay |
| Saw | Copies · Spread | Voices · Detune spread (check both against what each does) |
| LFO, Free LFO | Cycle · Speed | Rate |
| Random | Every · Pace | Sync · Rate |
| Grains | Place · Scatter | Position · Spray |
| Phaser | Dips | Stages |
| FM pair | Bite · Bite decay | FM amount · FM decay |
| Echo | Sides | Ping-pong |
| Echo | Motion | Time change |
| Notes box, the “until” choice | Let go / The end | Gate / One-shot |
| Sampler loop | As recorded | From file |

### Editor: notes, drums, automation

| Today | New |
|---|---|
| Nothing selected · Select a track to see its notes and its sound. | Select a track. |
| Master has no notes. / no fills. | No notes on Master / No stutter on Master |
| Master’s automation is in Song, under “Shared by the whole song”. | Master automation is in Song. |
| This track has nothing that plays notes. · Nothing on this track plays notes | No instrument |
| No clip yet · Add a clip | No clip · Add clip |
| Snap to grid | Quantize |
| Which notes (swing) | Swing notes |
| The grid is off · Turn the Grid on to change hits. · Zoom in to change hits. | Grid off · Turn on Grid · Zoom in |
| Not played: the clip is shorter than its loop. | Outside the clip |
| Make the loop twice as long, with a copy in the second half | Doubles the loop and its notes. |
| Turn into a sample | Bounce to sample |
| Records the clip “{name}” once round, not bars of the song. The effects of {track} are in it | One pass of “{name}”, with effects. |
| Records bars {a}–{b} of {track}, with its effects | Bars {a}–{b} of {track}, with effects |
| Cut at the last bar · Let it ring out · Loop, keeping the ring | Cut tail · Keep tail · Loop with tail |
| Select some bars in Song, or turn on the loop. | Select bars or turn on Loop. |
| Automation tab: No lane is open. · Nothing is automated yet. Add a lane to draw how a knob moves. | No lane open · No automation. Add a lane. |
| Has automation · No line here. · The clip’s line plays here | Automated · No curve · Clip envelope plays |
| Which setting this lane shows · Which {name} line to show | Lane parameter · Song or clip |
| Straight to the next · Hold until the next | Linear · Step |
| Return adds a point at the playhead. | Return adds a point. |
| Master has none of these. | Not on Master |

Kept: Notes, Sound, Automation, Fills tab becomes **Stutter**, Steps, Close, Whole clip, Loop, Double, bars, Humanise, Swing, Transpose, Octave up, Octave down, Reverse, Velocity, Note, Amount, Add a lane, Add drum.

### Tempo, signature and key

| Today | New |
|---|---|
| Make this the song’s tempo | Set as song tempo |
| Song’s tempo · Back to {bpm} | Song tempo · Back to {bpm} |
| How it gets to {bpm} bpm · Jump to it · Glide to it | Change to {bpm} bpm · Jump · Ramp |
| Change from bar {n} on · Remove this change | From bar {n} · Remove change |
| Notes stay where they are. Only the bar lines move. | Notes don’t move. |
| Agents and players go by this. Your notes don’t change. | A guide for agents. Notes don’t change. |
| Agents and players choose their own notes. | Agents pick notes freely. |
| The {tempo} at the start can’t be replaced. Change it in the panel instead. | Change the starting tempo in the panel. |

Kept: Tempo, Signature, Key, No key, Mode, Now, In the song, Beats in a bar, Length of a beat.

### Master tab

The limiter's words move to the Sound tab with [#1707](https://github.com/dawai-app/dawai/issues/1707), so only what stays here is listed.

| Today | New |
|---|---|
| Aim for · Loudness to aim for | Target · Loudness target |
| Another number · A number from −60 to 0. | Custom · −60 to 0 |
| Not measured yet | Not measured |
| {n} below / above the aim · at the aim | {n} under / over target · On target |
| Set Push to reach {n} | Match {n} LUFS (hint: Turns the Limiter’s Push to reach {n} LUFS.) |
| There’s no limiter on Master, so loud moments can clip. · Add a limiter | No limiter: loud parts can clip. · Add limiter |
| Nothing to master yet · Add a track first. | No tracks · Add a track. |
| Master has been over 0 dB, so the loudest moments may crackle. Turn down Master, or the loudest tracks, in Clips. | Master clipped: may crackle. Turn down Master or loud tracks. |

Kept: Loudness, Not set, −14 LUFS streaming, −9 LUFS club, −7 LUFS loud, Whole song, Silent, Too quiet to say.

### Measurements

| Today | New |
|---|---|
| Playing now, 4 bars · What to measure | Last 4 bars · Range |
| It measures the timeline, not the launched clips. | Measures Song, not launched clips. |
| Balance, against the whole mix | Frequency balance |
| Worst clashes · No clashes among the loudest sounds. | Masking · No masking |
| Compare with this from now on · The next ones are compared with this. | Set as reference · Reference set |
| The song has changed since. | Out of date |
| Loudness, balance and clashes, in numbers. Agents get the same ones. | (removed) |
| Couldn’t measure. {name} has failed. Start it again, then measure. | Couldn’t measure: {name} failed. Restart |

Kept: Measurements, Measure, Measured., Waiting, Sub, Bass, Low mids, Mids, High mids, Highs.

### Export

| Today | New |
|---|---|
| Whole song · Some bars | Whole song · Bar range |
| It’s cut at the last bar line, so it loops. | Cut at the bar, loopable. |
| It ends when the last echo has gone. | Includes the tail. |
| Together they make the mix as it is before Master’s level and limiter. | Stems are pre-Master. |
| The song as written. Launched clips and players are left out until you keep them. Solo is ignored. | Exports Song only. Launched clips and generators aren’t included until captured. Solo is ignored. |
| In the folder Exports, with your songs. | Saved in Exports |
| There’s nothing in the song yet. Put clips in the song, or use “Keep what I’m hearing”. Then export. | Nothing in Song. Add clips or Capture. |
| {w} is muted / silent / goes nowhere, so it has none. | No stem: {w} is muted / silent / has no output |
| Automation is off on {x}, but the file follows it. Turn it back on to hear what the file will have. | {x}: automation off here, but on in the file. Re-enable to hear it. |
| {x} was moved while playing, and that isn’t in the song. The file has {y}. | {x}: live changes aren’t exported. |
| {n} players are running. The file only has what they give where you’ve kept it. To have them there, use “Keep what I’m hearing” first. | Generators are only exported where captured. Capture first. |
| {count} samples went over 0 dB and were clipped. | {count} samples clipped (over 0 dB). |
| It never went quiet, so it fades out 30 s after the last clip. | Tail faded out after 30 s. |
| {x} broke on the way, and is missing from there on. | {x} failed: missing from that point. |
| Export failed. {name}: {why}. No file was left behind. | Export failed: {why}. No file made. |

Kept: Export, Export WAV, Export stems, Quality, Bits, Sample rate, File name, Folder name, Cancel, Try again, Done, Show in Finder, Close.

### Songs menu, About, Agents

| Today | New |
|---|---|
| {song}. Open another, or start a new one. ⌘O | Songs (⌘O) |
| Your songs · Looking for your songs… | Songs · Loading… |
| Make a copy of {name} · This opens the copy. “{name}” stays as it is. | Duplicate song · Opens the copy. |
| The music stops when another song opens. | Stops playback |
| Launched clips aren’t in the song. Press “Keep what I’m hearing” first to have them there. | Launched clips aren’t in Song. Capture first. |
| What this song is going for, what was tried and dropped, what to leave alone, what comes next. Agents read this first. | Notes on the song. Agents read them first. |
| {who} changed this while you were typing. · Yours isn’t saved yet. | {who} edited this. Yours isn’t saved. |
| Keep mine · Drop mine | Keep mine · Discard mine |
| Nothing. It was taken away. | Empty (deleted) |
| Too long. Not saved until it’s shorter. | Too long: not saved |
| No agent has used dawai lately. | No recent agents |
| Nobody yet. Start the agent’s app again, then ask it for something in dawai. An app that connects from the internet can’t reach dawai: it only listens on this Mac. | No agents yet. Restart its app, then ask it something. Web apps can’t connect. |
| Keep dawai open, and tell the agent’s app where it is. Once is enough. | Keep dawai open. Add it to the agent’s app once. |
| Give the agent dawai’s instructions. It works without them, but better with them. | Add dawai’s instructions (optional). |
| Ask the agent for something, such as “make the bass line in dawai busier”. It shows up here the first time it uses dawai. | Ask it something, like “make the bass busier”. |
| Agents see what you’ve selected. | Agents see your selection. |
| Do this if someone else may have your key. | Use if your key leaked. |
| Your private key is in both, and Terminal shows it too. Don’t share them, or a picture of them. | Contains your private key. Don’t share or screenshot it. |
| Every agent loses touch with dawai until you connect it again. What they have waiting or running carries on. “Stop agents” ends that. | All agents disconnect until re-added. Queued changes still run; Stop agents ends them. |

Kept: New song, Open, Create, Back, Copy, About this song, {n} left, Connect an agent, Connect another agent, Make a new key, Keep this key, Try again, Close. The setup commands stay as they are.

### Menus and keyboard shortcuts

| Today | New |
|---|---|
| Close without it · Quit without it | Discard and close · Discard and quit |
| Back to the start of this section, and again to the one before | Previous section |
| On to the next section · Back to the start of the song | Next section · Song start |
| Stop, and silence everything that rings | Stop all sound |
| Stop everything agents are doing | Stop agents |
| Open another song, or start a new one | Songs |
| Press what’s focused | Activate |
| Leave a menu, a mode or a drag, or close the editor in Song. Otherwise, take away a notice | Cancel or close |
| Its menu. Right-click does the same | Menu (or right-click) |
| Open its panel. A click does the same | Open |
| Back to where it started. Double-click does the same | Reset (or double-click) |
| Open a clip without launching it. Option-click does the same | Open without launching |
| Boxes, in the Sound tab | Devices |

Kept: Play or pause, Undo, Redo, Mute, Solo, Loop, Add a track, Save, Find a sound, the key names, Cut, Copy, Paste, Select All, Minimise, Close, Keyboard shortcuts, About dawai, Quit dawai, Open…, Show in Finder, the licence pages.

## Notices

The pattern: **what happened**, then the action as a button. About 150 notices follow a handful of shapes:

| Today | New | Button |
|---|---|---|
| Added {name} to {place}. | {name} added to {place} | Undo |
| Removed {name}. · Removed “{clip}”. | {name} removed | Undo |
| Removed {track} and its {n} clips. | {track} and {n} clips removed | Undo |
| Duplicated {name} as {copy}. | {name} duplicated as {copy} | Undo |
| Copied {name}. Both play, so it’s louder. | {name} copied: louder now | Undo |
| {name} goes to {place} as well, so it may be louder. | {name} also to {place}: may be louder | Undo |
| “{new}” took the place of “{old}” at bar {n}. | “{new}” replaced “{old}” at bar {n} | Undo |
| Kept {n} bars as {bars}. It starts {where}… | {n} bars captured to {bars} | Hear it · Change |
| {name} is back, but stopped. | {name} restored, stopped | Start |
| Recorded {name} in {bars}. It now follows the clip’s line. | {name} automation recorded, {bars} | Show it · Undo |
| Recording {what}… · Made “{name}”. It’s in Sounds. | Bouncing {what}… · “{name}” added to Sounds | Show it |
| Kept as notes in “{clip}”. {name} has stopped. | Notes written to “{clip}”. {name} stopped | Undo |
| {who} pressed Play. You won’t hear it until you press “Hear it”. | {who} started playback, muted | Unmute |
| {who} stopped the music. If an agent starts it again, you’ll hear it. | {who} stopped playback | Stay quiet |
| {who} is looping {bars}. | {who} is looping {bars} | Stop looping |
| {who} removed “{name}”. | {who} removed “{name}” | Undo theirs |
| You’ll hear {who}’s change after you pause and press Play again. | {who}’s change: restart to hear | |
| Stopped the song. It was playing with the sound off. Agents had nothing running. Clips keep playing. | Stopped. Clips keep playing | |
| Snapped {n} notes. | {n} notes quantized | Undo |

The words for those buttons, today → new: Hear it → Hear it (unchanged, after a capture), Show it, Undo, Undo theirs, Change.

### Refusals

The pattern: **Can’t {do}: {why}.** Then the action, if there is one.

| Today | New |
|---|---|
| “{name}” wasn’t changed. {why} | Can’t change “{name}”: {why} |
| Too late to cancel “{name}”. It landed at bar {n}. | Too late: “{name}” played at bar {n} |
| Not cancelled. {who}’s change needs it. | Can’t cancel: {who}’s change needs it |
| {name} has been removed. Nothing was changed. | {name} was removed. No change |
| {n} of your changes weren’t made. The connection to dawai broke. | Connection lost: {n} changes not made |
| The connection broke while you were changing {name}. Check whether it happened. | Connection lost. Check {name} |
| It didn’t pause. {why} | Can’t pause: {why} |
| You didn’t hear it. {why} | No preview: {why} |
| “{track}” is muted / still loading, so you don’t hear it. | No preview: “{track}” muted / loading |
| “{clip}” was changed since, drag the clips or their ends instead. | “{clip}” changed since. Drag its ends |
| “{clip}” can only be split somewhere inside it. Put the place or the playhead there. | Put the playhead inside “{clip}” to split |
| Nothing was pasted. The notes would be past the clip’s end. | Nothing pasted: past clip end |
| {who} has hold of {name}. Try again when they let go. | {who} is using {name}. Try again |
| {name} is already at {value}. | Already at {value} |
| Type a bar number, from 1. · Use whole bars, 1 or more. | Bar 1 or higher · Whole bars only |
| Type a value such as {example} | e.g. {example} |
| This isn’t a number | Not a number |
| A fraction needs its unit, such as 1/4 beat | Add a unit: 1/4 beat |
| Late. Its settings stayed where they were. | Generator was late. No change |
| Not heard on {tracks}. “{name}” comes first. | “{name}” takes priority on {tracks} |
| Didn’t start: it took too long. The Mac may be busy. | Didn’t start: Mac too busy |

Many refusals get their reason as a sentence from dawai itself, and agents get the same sentences. There are a few hundred. They aren’t listed here: changing them means a second pass through the Rust code, writing a short one for the window where the full one serves agents.

## Trouble: the whole window

These are about lost work, so what they say stays. Only the wording around it gets shorter.

| Today | New |
|---|---|
| Opening your song… · dawai is taking longer than usual · This window keeps trying. | Opening… · Still opening · Retrying |
| Can’t reach dawai. This window keeps trying. If you still hear music, leave dawai open. | Can’t reach dawai. Retrying. If you hear music, leave dawai open. |
| If it has stopped, everything you and agents did is gone, because this song wasn’t saved. | Kept |
| Your last changes weren’t saved. If dawai has stopped, they’re gone. | Kept |
| The music may still be playing. Until it’s back you can look around, but not change anything. | Music may still play. Read-only until it’s back. |
| Starting the sound again… · Your song is saved. It’ll be paused where it stopped. | Restarting audio… · Song saved. Resumes paused. |
| Something went wrong in the part of dawai that plays. Your song is saved, up to the last second. | Audio engine failed. Song saved up to the last second. |
| dawai was updated while it was running. This window can’t show your song until you quit dawai and open it again. Any music goes on until then. | dawai updated. Quit and reopen. Music plays until then. |
| The last song couldn’t be opened · dawai couldn’t start · Show what’s wrong | Couldn’t open last song · dawai couldn’t start · Details |
| {name} couldn’t be shown. · {name} can’t be opened | Can’t show {name} · Can’t open {name} |
| Part of {track} failed. It’s switched off and makes no sound until it’s started again. The rest plays on. | {device} failed: silent. Restart |
| Your Mac can hardly keep up. · The sound is breaking up, because your Mac can’t keep up. It helps to switch off an effect, or to close other apps. | CPU nearly full · Audio dropouts: CPU full. Turn off an effect or close apps. |
| The disk may be nearly full. Your song is still saved. Make some room soon. | Disk nearly full. Song still saved. |
| This disk can’t tell whether a song is open somewhere else. Don’t open it in two dawais at once, or one of them loses changes. | Don’t open this song twice: changes get lost. |
| Sample missing · Sample can’t be read · Not enough memory | unchanged |

Kept in full: every message about history or changes that can’t be read, and “Quit without saving?”.

## Where the window and the agents would differ

A person may say a new word to an agent, which knows the old one. The agents’ instructions should then give both.

| Window | Agents’ tools and song files |
|---|---|
| Capture | keep |
| Fade, Fade to… | ramp |
| Generator | player |
| Scene | row |
| Device, voice group | node, Notes (box) |
| Sidechain | listens to, trigger |
| Output, send | cable, connect |
| Mappings | what a macro moves |
| Quantize | snap |
| Bounce to sample | sample |
| Coming up | waiting changes, “lands” |
| Knob names above (Resonance, Pre-delay and the rest) | resonance, wait and the rest |

## To settle

1. **Fade** can sound like volume only, and it also moves knobs and tempo. No shorter musician’s word was clearly better.
2. **Generators**, **Voice group** and **Map** are new proposals.
3. **Glide to it** in the tempo box becomes “Ramp”, a tempo word musicians know. Say if “ramp” should be gone everywhere.
4. **Fills** becomes **Stutter**, which is what it does.

## Not covered

- The sentences dawai writes in History (“changed {x} from {a} to {b}”) are already plain. Not listed one by one.
- The reasons dawai sends with a refusal, and the long device and setting descriptions: see Refusals.
- Words that only a screen reader reads are kept, except where a shown name changes: they follow it.
- Read from the code and four drawings in plan/look/. Nothing was built or run, so some words may be seen more or less often than the order here says.
