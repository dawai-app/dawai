# The five jobs, on the pretend dawai

Written by `jobs.py`. The notes, names, values and refusals are worked out. Loudness, peaks and tails are made up.

## 1. A script that rewrites every part on each loop, and undoes as one thing

```
→ find {"for": ["how do players work"]}
how do players work:
help player: A player is a small piece of JavaScript that dawai runs before each loop. What it returns plays instead of the clip's own notes, and the clip isn't changed.
{"add": "player", "name": "hat variations", "to": "hats/Sixteens", "code": "function loop({n, random, notes}) { return notes.filter(x => random() > 0.2) }"}
It's given: n, which loop, from 1. random(), from 0 to 1, the same each time for the same loop. notes, the clip's: each is {at, pitch, length, velocity}, where at counts beats from 0 at the clip's start, pitch is a number (60 is C4) and velocity is 1 to 127. beats, how long the loop is. key, such as "F minor". tracks, the notes in every track's clip for the whole of this loop by name, before any player changes them, so parts can fit together. Two players never get the same random numbers. pitch("Ab1") gives a number.
Return notes, or {"set": {"filter.cutoff": "400 Hz"}}. With "to": "song" it's run every 4 bars and returns {"bass": notes, "hats": notes}.
Start and stop it with `cue`. look {"at": ["hat variations"]} shows what it played last. `keep` turns what it played into clips. Undoing the edit that added it stops and removes it.

→ edit {"say": "every part changes each time round", "steps": [{"add": "player", "name": "restless", "to": "song", "code": "function loop({n, random, tracks}) { const busy = n % 4 == 0; return { Drums: tracks.Drums.filter(x => x.pitch != 42 || random() > 0.25), Bass: tracks.Bass.map(x => ({...x, pitch: x.pitch + (busy && random() > 0.5 ? 12 : 0), velocity: x.velocity - Math.floor(random() * 15)})), Chords: tracks.Chords.map(x => ({...x, at: x.at + (n % 2) * 0.5, length: x.length - 0.5})) } }"}]}
#412 lands at bar 24, in 1.967 s.
added player restless on song, stopped. Tried for 2 loops: Drums 35 notes, Bass 16 notes, Chords 12 notes, then Drums 37 notes, Bass 16 notes, Chords 12 notes. Start it with cue {"start": "restless"}

→ cue {"do": [{"start": "restless"}]}
#413 lands at bar 24, in 0.984 s.
started the player restless

→ look {"wait": 8, "at": ["players"]}
Waited 8 s. Nobody changed anything.
restless on song, by Juniper, running
  Drums in loop 7: 36 notes
  Bass in loop 7: 16 notes
  Chords in loop 7: 12 notes

→ look {"wait": 8, "at": ["players"]}
Waited 8 s. Nobody changed anything.
restless on song, by Juniper, running
  Drums in loop 8: 35 notes
  Bass in loop 8: 16 notes
  Chords in loop 8: 12 notes

→ undo {}
#414 lands at bar 33, in 1.705 s. Undid 1 change: #412 every part changes each time round. added player restless on song, stopped

→ look {"at": ["players", "log"]}
None.

#412 Juniper: every part changes each time round. added player restless on song, stopped (undone)
#413 Juniper: started the player restless
#414 Juniper: undid #412
```

## 2. A drum kit from samples the agent made

```
→ find {"for": ["how do I make a drum kit"]}
how do I make a drum kit:
help drum kit: To make a drum kit from samples: add each sample, add an empty track, then add one Notes box with a sampler inside.
{"add": "node", "is": "notes", "name": "kit", "to": "drums", "set": {"until": "the end", "rows": [{"name": "kick", "note": "C2"}]}, "inside": [{"is": "sampler", "set": {"samples": [{"sample": "thud", "lowest": "C2", "highest": "C2", "follow": "off"}]}}]}
Rows give the names used in notes and grids. Rows with the same choke number cut each other off.
sound small drum kit: instrument with rows kick, snare, closed hat, open hat, clap

→ edit {"say": "a kit from my own sounds", "steps": [{"add": "sample", "name": "my kick", "file": "~/sounds/thud.wav"}, {"add": "sample", "name": "my snare", "file": "~/sounds/crack.wav"}, {"add": "sample", "name": "my hat", "file": "~/sounds/tick.wav"}, {"add": "sample", "name": "my open hat", "file": "~/sounds/tshh.wav"}, {"add": "track", "name": "Kit"}, {"add": "node", "is": "notes", "name": "voices", "to": "kit", "set": {"until": "the end", "rows": [{"name": "kick", "note": "C2"}, {"name": "snare", "note": "D2"}, {"name": "hat", "note": "F#2", "choke": 1}, {"name": "open hat", "note": "Bb2", "choke": 1}]}, "inside": [{"is": "sampler", "set": {"samples": [{"sample": "my kick", "lowest": "C2", "highest": "C2", "follow": "off"}, {"sample": "my snare", "lowest": "D2", "highest": "D2", "follow": "off"}, {"sample": "my hat", "lowest": "F#2", "highest": "F#2", "follow": "off"}, {"sample": "my open hat", "lowest": "Bb2", "highest": "Bb2", "follow": "off"}]}}]}, {"add": "clip", "to": "kit", "name": "Beat", "loop": "2 bars", "row": "Row 1", "notes": "kick     |x.....x.x.......|x.....x...x.....|\nsnare    |....X.......X...|....X.......X..o|\nhat      |x.x.x.x.x.x.x...|x.x.x.x.x.x.x...|\nopen hat |..............x.|..............x.|"}]}
#412 lands at bar 24, in 1.967 s.
added sample my kick: thud.wav, 25 KB
added sample my snare: crack.wav, 12 KB
added sample my hat: tick.wav, 4 KB
added sample my open hat: tshh.wav, 39 KB
added track Kit (t79), empty
added Kit/voices (n80) with sampler inside. Sound goes voices
added Kit/Beat (c82), loop 2 bars, 27 notes, in Row 1. It isn't playing: launch it with cue {"launch": "Kit/Beat"}

→ hear {"what": ["kit"], "note": "C2 1"}
Kit, C2 for 1 beats:
peak -8.4 dBTP; loudest at 2 ms; 20 ms of tail after the note ends
brightness: 6000 Hz all through
plays the recording my kick

→ hear {"what": ["kit"], "note": "E2 1"}
Kit, E2: silent. No recording is set for that note. There are ones for C2, D2, F#2, Bb2.

→ cue {"do": [{"launch": "kit/Beat"}, {"stop": "drums"}], "when": "4 bars"}
#413 lands at bar 25, in 0.984 s.
launched Kit/Beat
stopped Drums, until something is launched on it or it goes back to the timeline
```

## 3. A 16-bar ramp, and a person grabs the knob halfway

```
→ cue {"do": [{"ramp": "energy", "to": "90 %", "over": "16 bars"}]}
#412 lands at bar 23, in 0.984 s.
energy goes from 35 % to 90 %, from bar 23 to bar 39. If a person takes the knob, it stays with them, and `look` tells you

→ look {"wait": 12, "at": ["energy"]}
Waited 12 s. Nobody changed anything.
Energy (n77) 54.2 % now (on a ramp; 35 % in the song): moves Dirt.value +45 %
Dirt (n78) 44.4 % now (moved by Energy; 20 % in the song): moves Bass/filter.cutoff +18 st

→ look {"wait": 25, "at": ["energy"]}
Waited 25 s. Something changed.
  #413 Robin: took energy at bar 31, when Juniper's ramp had reached 62.5 %. The ramp ended there, and Robin has it at 57 %
Energy (n77) 57 % now (held by Robin; 35 % in the song): moves Dirt.value +45 %
Dirt (n78) 45.6 % now (moved by Energy; 20 % in the song): moves Bass/filter.cutoff +18 st
```

## 4. A new instrument from nodes, then one note of it

```
→ edit {"try": "swirl", "steps": [{"add": "track", "name": "Lead"}, {"add": "node", "is": "notes", "name": "voice", "to": "lead", "set": {"release": "250 ms"}, "inside": [{"is": "saw", "name": "low", "set": {"tune": "-0.08 st"}}, {"is": "saw", "name": "high", "set": {"tune": "0.08 st"}}, {"is": "filter", "set": {"cutoff": "500 Hz"}}, {"is": "envelope", "set": {"decay": "600 ms", "sustain": "20 %"}}]}, {"add": "node", "is": "phaser", "to": "lead"}, {"add": "node", "is": "lfo", "name": "slow", "to": "lead", "set": {"cycle": "16 beats"}}, {"connect": "lead/envelope", "to": "lead/filter.cutoff", "by": "+36 st"}, {"connect": "lead/slow", "to": "lead/phaser.centre", "by": "+12 st"}]}
In your try 'swirl', which nobody else hears:
added track Lead (t79), empty
added Lead/voice (n80) with low, high, filter, envelope inside. Sound goes voice
added Lead/phaser (n85). Sound goes voice → phaser
added Lead/slow (n86). It moves nothing until you connect it
envelope moves lead/filter.cutoff by +36 st at full
slow moves lead/phaser.centre by +12 st at full
Hear it with hear {"try": "swirl", "against": "song"}. Put it in the song with edit {"apply": "swirl"}.

→ hear {"try": "swirl", "what": ["lead"], "note": "F3 2 v100"}
Lead, F3 for 2 beats:
peak -8.4 dBTP; loudest at 2 ms; 250 ms of tail after the note ends
strongest at 174.6 Hz (F3)
brightness: 500 Hz as it starts, 4000 Hz at 5 ms, 758 Hz once it settles, 500 Hz after it's let go

→ edit {"apply": "swirl", "say": "a swirling two-saw lead"}
#412 lands at bar 24, in 0.984 s.
added track Lead (t79), empty
added Lead/voice (n80) with low, high, filter, envelope inside. Sound goes voice
added Lead/phaser (n85). Sound goes voice → phaser
added Lead/slow (n86). It moves nothing until you connect it
envelope moves lead/filter.cutoff by +36 st at full
slow moves lead/phaser.centre by +12 st at full

→ look {"at": ["lead"]}
Lead (t79): level 0 dB, pan 0 %, mute off
Lead/voice (n80), notes: voices 8, play poly, glide 0 ms, lowest C-1, highest G9, until let go, velocity 100 %, attack 2 ms, decay 300 ms, sustain 100 %, release 250 ms, rows []
Lead/low (n81), saw: tune -0.08 st, level -6 dB
Lead/high (n82), saw: tune 0.08 st, level -6 dB
Lead/filter (n83), filter: kind low, cutoff 500 Hz [envelope +36 st], resonance 10 %
Lead/envelope (n84), envelope: attack 5 ms, decay 600 ms, sustain 20 %, release 200 ms, depth 100 %
Lead/phaser (n85), phaser: centre 800 Hz [slow +12 st], depth 50 %, feedback 30 %
Lead/slow (n86), lfo: shape sine, cycle 16 beats, start 0 %, depth 100 %
Clips: none
```

## 5. Turning a jam into a song: "keep what I'm hearing as bars 33-40"

```
→ edit {"say": "a new bass idea", "steps": [{"add": "clip", "to": "bass", "name": "Idea", "row": "Row 2", "loop": "2 bars", "notes": "1|1 F1 .75 v110\n1|2.5 F1 .5\n1|4 Ab1 .5\n2|1 F1 .75 v110\n2|3 C2 .5\n2|4.5 Eb2 .5"}]}
#412 lands at bar 23, in 0.984 s.
added Bass/Idea (c79), loop 2 bars, 6 notes, in Row 2. It isn't playing: launch it with cue {"launch": "Bass/Idea"}

→ cue {"do": [{"launch": "bass/Idea"}, {"stop": "chords"}]}
#413 lands at bar 24, in 1.967 s.
launched Bass/Idea
stopped Chords, until something is launched on it or it goes back to the timeline

→ look {"wait": 17, "at": ["log"]}
Waited 17 s. Nobody changed anything.
#412 Juniper: a new bass idea. added Bass/Idea (c79), loop 2 bars, 6 notes, in Row 2
#413 Juniper: launched Bass/Idea; stopped Chords, until something is launched on it or it goes back to the timeline

→ edit {"say": "keep the jam", "steps": [{"keep": "last 8 bars", "at": "33|1"}]}
#414 lands at bar 33, in 1.689 s.
kept 8 bars at bars 33-40: Drums@33 (80 notes), Bass@33 (24 notes). The grid is still playing over the song: cue {"back": true} to hear these bars when the song gets there

→ edit {"say": "lift: chords back, bass up", "steps": [{"add": "section", "name": "Lift", "at": "41|1"}, {"copy": "drums@33", "at": "41|1"}, {"copy": "bass@33", "at": "41|1"}, {"copy": "chords/Loop", "at": "41|1", "for": "8 bars"}, {"shape": "bass@41", "with": "octave up"}]}
#415 lands at bar 33, in 0.705 s.
added section Lift at 41|1
copied Drums/Loop to Drums, bars 41-48 (c82)
copied Bass/Idea to Bass, bars 41-48 (c83)
copied Chords/Loop to Chords, bars 41-48 (c84)
Bass/Idea: octave up, 6 notes

→ hear {"what": ["bass", "chords"], "bars": "41-48"}
bars 41-48:
Bass loudness: -21.2 LUFS
Bass brightness: 870 Hz
Bass notes: 24, F2 to Eb3
Chords loudness: -21.2 LUFS
Chords brightness: 1500 Hz
Chords notes: 24, Ab3 to Eb4
together: -18.2 LUFS, peak -6.2 dBTP, no clipping

→ cue {"do": [{"back": true}, {"play": "33|1"}]}
#416 is heard now.
everything is back with the song
play from 33|1

→ project {"do": "export", "bars": "33-48"}
Exported ~/Music/dawai/Night Bus.wav: bars 33-48, 31.475 s, 24-bit, 48 kHz. Launched clips and players aren't in it, only what's on the timeline.
```
