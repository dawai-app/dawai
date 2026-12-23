# The ideas dawai is built on

These are the ideas to keep. **How each one is done is for the architects to work out.** Where the research points to an answer, it's in [evidence/suggestions.md](evidence/suggestions.md).

## The picture

```
   Person                                Agents
     │                                      │
 Mac app window                      MCP: seven tools
     └──────────────┬───────────────────────┘
                    │  the same actions for both
 ┌──────────────────▼──── one Rust program ─────────────────────┐
 │ STAGE       who is here, when changes land, private tries    │
 │ PROJECT     the song: one kind of change, undo, saving       │
 │ TRANSLATOR  turns the song into a plan the engine plays      │
 │ ENGINE      plays plans: sound, signals, notes, time         │
 │ NODES       one file each: settings and sound code           │
 └──────────────────────────────────────────────────────────────┘
```

Each part knows as little as possible about the others. The engine has never heard of tracks or clips. The song has never heard of phasers. Only the translator knows both. A check fails if anyone breaks this.

## The ideas

**1. The song is plain data, changed in one way.** Every edit works the same way underneath, so undo, saving and copying are written once and no feature can forget them. One set of rules says what's valid, for edits, undo and opened files alike. So whatever saves will open.

**2. Everything that makes or shapes sound is a node.** Instruments, effects and channel strips are patches of nodes, which people and agents can build while the music plays. A node is one file, and everything else is made from it: its panel, help, automation and most of its tests. [node-files.md](node-files.md) has two examples.

**3. Every setting is an input, and every control is a node.** Automation, LFOs, envelopes and macros all connect in the same way.
- **Setting** a value replaces it. A person's hand comes first, then a ramp, then a player, then the playing clip's automation, then the arrangement's.
- **Once a hand, a ramp or a player has moved a setting, its written automation is off,** the clip's and the arrangement's. It stays off when that hand, ramp or player is done, and the setting stays where it is. It never comes back by itself: someone turns it back on, or launches a clip that has automation for that setting, as in Ableton. Agents can do both too.
- **Adding** pushes it up or down, in musical amounts such as "+7 semitones". Any number of things can add at once.
- Turning a knob is an edit that can be undone. If automation is moving that knob, the hand takes over without changing the automation, unless recording is on.

**4. Macros are ordinary nodes.** So a macro can move a macro, which moves an LFO, which moves a filter, with no special code. Loops are refused, unless they go through a Delay. The message says where the loop is.

```
automation ──sets──▶ energy ──adds──▶ dirt ──adds──▶ filter cutoff
                                        └───adds──▶ LFO speed ──▶ phaser centre
```

**5. Any node can listen to another track.** A sidechain is only a compressor with its trigger connected to one.

**6. The song and what's sounding are two copies.** An edit is in the song at once, and reaches the sound at its musical moment. Changes still to land are a list everyone can see and cancel from.

**7. A person's hand never waits.** Moving something that's already sounding is heard at once, whatever agents have waiting.

**8. Performing isn't editing.** Launching a clip or running a ramp leaves the song alone until someone keeps it. What was performed is remembered, so it can be kept afterwards.

**9. Views own nothing.** Song, Clips and Sound only draw the song, and send the same actions agents send. A new view changes nothing else.

**10. The music doesn't stop.** An edit elsewhere is never heard. A node that fails is switched off, and the rest plays on. The window can close or crash without stopping the sound.

## What it's made with

- **Rust** for the song, the engine and the nodes, playing straight to Mac audio.
- **Electron, TypeScript and React** for the window, with GPU drawing for the timeline, notes and meters.

## The core must allow these from the start

They're painful to add later:
- any time signature, and tempo changes within a song
- moving and gliding the tempo while the song plays, by a person, a macro, a ramp or an agent. Notes, clips and automation stay on the beat, and echoes and reverbs carry on through it, with no restart, cut or click
- keeping every track in time around a node that delays the sound, such as a limiter
- turning a performance into part of the song
- low delay, so a MIDI keyboard can be added

dawai needs its own data folder and ports. `~/.dawai`, 8787 and 4173 are already used by another app on this Mac.
