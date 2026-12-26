# What dawai does

A fairly standard DAW that agents can play as well as a person can.

## Building

**Playing live**
- Changes from agents land on a beat, bar or loop. They wait in a visible list, and can be cancelled from it.
- A person's own knob moves and jumps are heard at once. Clips they launch wait for the next bar.
- An agent can stop the music and start it again, and you hear it, once you've pressed Play or "Hear it" and until you pause. The first sound after dawai opens, and the first after your pause, is always yours. The owner, on 24 December 2026: "Yes, once I've pressed Play". And the same day, asked whether agents may also start music with sound after "Hear it", as after your own Play: "yes to your one question no rush above."
- Clip launching, and ramps over a number of bars.
- **Players:** small generators that keep the music changing while agents think.
- Keep what I'm hearing: the last bars, as performed, become part of the song.
- One button that stops everything agents have running.

**Notes and arranging**
- Piano roll, step grid and a timeline.
- A small set of note tools, such as swing, humanise and transpose.
- Any time signature, and tempo changes within a song.
- Looping a stretch of the song while you work on it: the same few bars go round while you change things.

**Sound and mixing**
- Instruments and effects made of nodes, with a few open starter sounds.
- Editing patches by hand as well as through agents.
- A sampler, granular sounds and sample import. Any part can be rendered to a new sample.
- Stutter fills, drawn on a timeline.
- A mixer where any track can feed any other.
- Sidechain. This is only a compressor whose trigger comes from another track, not a special feature. Other effects can have a trigger too.
- One system for automation, LFOs, envelopes and macros. Macros can move other macros.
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

## After everything else

**One browser for everything you can put in a song:** sounds, samples, instruments, effect chains and so on, your own as well as those that come with dawai. You add folders of your own, and dawai looks through them for sounds. There's a library for the whole app and one for the song, with samples, bounces and so on, and you can listen to a sound before you use it. What you save in one song can be used in any other.
- It's an epic of its own ([#1508](https://github.com/dawai-app/dawai/issues/1508)), and it starts once everything under "Building" is in. It isn't designed yet.
- Until then, nothing we build may stand in its way.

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

They show the same song in different ways. Keys 1, 2 and 3 switch between them. The selected track, the playhead, the macros and the next 8 bars stay in place.

| View | What it shows |
|---|---|
| **Song** | Tracks along a timeline. A track opens where it is, showing its notes, automation, fills and patch on the same timeline. |
| **Clips** | A grid of clips to launch, with a mixer strip under each track and an editor below. |
| **Sound** | Each track's sound flowing through its nodes to the mixer. Cables show what macros move and which track triggers a compressor. |

Beside them: the agents' log and waiting changes, the sound browser, and mastering.

**Clips work as they do in Ableton.**
- A clip on the timeline is its own copy. Changing it doesn't change the one in the grid.
- Clips can be copied either way between Song and Clips.
- A launched clip takes over its track until someone presses "Back to the song".
- Once a hand, a ramp or a player has moved a setting, its automation is off and the setting stays where it is. There's a way to turn automation back on, for people and for agents. Launching a clip also turns on the automation that clip has.

**What the design settles.** [The clickable design](design/index.html) settles the layout and where each feature lives. It doesn't settle colours, lettering or spacing: the chief designer does that. It uses a made-up song and makes no sound.
