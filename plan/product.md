# What dawai does

A fairly standard DAW that agents can play as well as a person can.

## Building

**Playing live**
- Changes from agents land on a beat, bar or loop. They wait in a visible list, and can be cancelled from it.
- A person's own knob moves and jumps are heard at once. Clips they launch wait for the next bar.
- An agent can start and stop the music, and it's heard, also right after dawai opens and after your own pause. Your pause stops it at once and cancels plays that agents have waiting. The owner, on 29 December 2026: "I don't like how it starts muted and the agent can't unmute. That shouldn't be a feature."
- Clip launching, and fades: a setting that moves over a number of bars.
- **Players:** small generators that keep the music changing while agents think.
- Capture: the last bars, as performed, become part of the song.
- One button that stops everything agents have running.

**Notes and arranging**
- Piano roll, step grid and a timeline.
- A small set of note tools, such as swing, humanise and transpose.
- Any time signature, and tempo changes within a song.
- Looping a stretch of the song while you work on it: the same few bars go round while you change things.

**Sound and mixing**
- Instruments and effects made of nodes, with a few open starter sounds.
- Editing patches by hand as well as through agents.
- **The graph:** a track's sound drawn as devices with cables between them, or the whole song with every track and where it goes. You zoom, and drag devices and cables.
- **Racks:** devices next to each other on a track or on Master, grouped under one name with a few knobs of their own. A rack folds up to those knobs. It can hold an instrument, effects or both; on Master, effects only. A rack can't hold another rack yet. Grouping devices, and ungrouping them, changes nothing you hear. The whole rack can be switched off.
- A sampler, granular sounds and sample import. Any part can be rendered to a new sample.
- Stutter, drawn on a timeline.
- A mixer where any track can feed any other. Master is a track like the others, and its limiter is an effect like any other: effects there go in any order, also after the limiter, or without one. A new song starts with a limiter last. The owner, on 27 December 2026: "Someone making music can add whatever they want to the master in any order, some might not want a limiter."
- Sidechain. This is only a compressor whose trigger comes from another track, not a special feature. Other effects can have a trigger too.
- One system for automation, LFOs, envelopes and macros.
- **Macros:** one knob that moves several settings. A rack has its own, for what's inside it. The song can have some too, which can move anything: any track, the tempo, and other macros. You can pin a rack's knobs, so they stand in one row with the song's. You show or hide that row from the top bar, in every view. Agents can make and turn macros too.
- Recording knob moves as automation.
- Measurements: loudness, balance, clashes, before and after.
- Mastering: a limiter and a loudness target.
- Export as WAV and as stems.

**Working together**
- Several named agents, a log of who changed what, and undo for each person and agent.
- Undo that survives a restart.
- A short text about each song, saved in it: what it's going for, what was tried and dropped, what to leave alone, what's next. You and agents both write it, and every agent reads it first.

**The app**
- Song, Clips and Sound views of one song.
- Keyboard control and readable contrast, checked automatically.
- **The browser:** sounds, samples, instruments, effects and racks in one list. You listen to a sound before you use it, and drag it onto a track, between two devices, or to a new track. There's a library for the whole app and one for the song. First what comes with dawai, then folders of your own, which dawai looks through for sounds, then what you save yourself. What you save in one song can be used in any other. ([#1508](https://github.com/dawai-app/dawai/issues/1508))
- **Coming in the browser:** two halves, Devices and Files. Files has the open song and your folders, and a song opens up there like a folder, to its sounds and its versions. ([#2251](https://github.com/dawai-app/dawai/issues/2251))
- **Coming: songs as projects.** ([#2161](https://github.com/dawai-app/dawai/issues/2161)) The owner said yes on 2 January 2027, to be built after copy 36.
  - A song is kept wherever you save it. A folder can hold several, such as an album.
  - Versions of a song: you keep one whenever you like, open any of them and work on from there. None is lost or rewound. The owner: "a version is just a version".
  - Save as makes a song of its own and brings everything along.
  - A File menu, with Open Recent.
  - Agents may rename any song, make versions and open them ([the owner's words](https://github.com/dawai-app/dawai/issues/2365)).

## Not building

- No live view or performance screen.
- No view for working with what you want rather than with notes.
- No Hold button for keeping agents' changes back.
- No light theme.
- No listening in a browser. Sound comes only from the Mac app.
- No third-party plug-ins.
- No fixed limits on tracks, sends or effects. A CPU and memory budget is used instead.

The first two may come back some day. Don't build anything for them now.

**Possible later, so the core must leave room:** MIDI keyboards and pads, and audio recording.

## The three views

They show the same song in different ways. Keys 1, 2 and 3 switch between them. The selected track, the playhead and the pinned knobs, when they're open, stay in place. Upcoming changes stand above the song and the clips while something is waiting.

| View | What it shows |
|---|---|
| **Song** | Tracks along a timeline, each with its level and sends. A track's name opens it in the panel below: notes, sound, automation, stutter. Automation and stutter can also be unfolded under the track itself. |
| **Clips** | A grid of clips to launch, with the mixer under it, Master at the right, and the chosen track in the panel below. |
| **Sound** | The chosen track's graph at full size, with the list of tracks beside it, or the whole song. |

In Song and Sound, the mixer opens in the panel below.

Beside them: the browser at the left, and agents, their upcoming changes and the history at the right. Both open and close. Loudness, export and measuring open from the loudness reading beside Master.

**Clips work as they do in Ableton.**
- A clip on the timeline is its own copy. Changing it doesn't change the one in the grid.
- Clips can be copied either way between Song and Clips.
- A launched clip takes over its track until someone presses "Back to Song".
- Once a hand, a fade or a player has moved a setting, its automation is off and the setting stays where it is. There's a way to turn automation back on, for people and for agents. Launching a clip also turns on the automation that clip has.

**What the design settles.** [The clickable design](design/index.html) settles the layout and where each feature lives. It doesn't settle colours, lettering or spacing: the chief designer does that. It uses a made-up song and makes no sound.
