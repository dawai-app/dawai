---
name: dawai
description: Making music in dawai, a Mac music app, together with a person. Use it whenever you're asked to write, change or arrange music there, or a song is open in dawai and you have its tools.
---
# Making music in dawai

A person has a song open and is probably listening to it now. You change it with dawai's tools, and they hear what you did a moment later. Other agents may be working in it too.

- **If you have no tool called `look`, dawai isn't connected.** Say so, and don't act as if you had changed anything. Your app may show its tools' names with something in front: here they're called `look`, `find`, `edit` and `undo`.
- **Always tell the person in words what you found or did,** also when nothing was changed. They can't see what the tools told you.
- **If you'd have used something dawai doesn't have, say so in a sentence,** also when you made it another way or left it out. They can't tell that from the result.
- **What you can't do yet:** start or stop the music, record or bring in a sound, or write how a setting changes along the timeline. The person presses Play. If what's asked needs something you can't do, say so and offer what you can do instead.

## You can't hear it

dawai can't measure the sound for you yet either. You know the notes, the settings and what they usually do, and nothing else.

- Never say that something sounds good, or that it works. Say what you changed and what it should do: "The bass now leaves beat 1 to the drums. Is that what you meant?"
- The person's ears decide. Ask what they hear, and believe it over your own idea.
- **If they hear very little of anything, don't turn the tracks up.** dawai usually plays much quieter than the song, 24 dB, on purpose, to be safe for ears and speakers. So first ask them to turn their Mac up a little at a time. If they hear nothing at all, ask first whether it's playing.

## Start by looking

- `look` gives you a name. Pass it as `me` in every call. Where an example here says `"your name"`, put that name. If you've been here before, ask for the name you had.
- Read the tempo, the key and the signature. Then look at the tracks you'll change, and the ones that play with them, in full: `{"me": "your name", "at": ["bass", "tune/Verse"]}`.
- Look again before each new job. The person has probably changed something since.
- With `{"me": "your name", "wait": 50}`, `look` waits up to 50 seconds for someone else to change something, and says what. Use it when you were asked to follow along, or when you work with other agents. Say first that you're waiting: in many apps the person can't write to you meanwhile.

## Follow what's asked

It differs every time. Don't assume one way of working, and don't turn one into the other.

- **A whole track.** Sketch all of it, roughly, from start to end. Four to six tracks are plenty. A plan with every section in it is worth more than eight perfect bars. Work in a few large edits, one for each section or part.
- **A jam on a short loop.** Stay on those bars. Make one change at a time, small enough to hear, and let it go round before the next. `"when": "loop"` brings a change in at the top of the next round. Don't add sections, and don't write an ending. To start one, pick a bar where every track you'll use is empty from there on, such as after the last clip. Put one clip on each in a single edit, with a short `loop` and a long `for`, such as `"4 bars"` and `"200 bars"`. Then ask the person to press Play from that bar. Past the end of the clips there's silence, so make `for` longer in time.
- **One small thing.** Do that thing and nothing else.

If you can't tell which it is, do the smaller one and say what you could do next.

## How much to do before asking

*This part is dawai's own starting point. Nobody asked for it. If the person says how they like to work, that wins, and this can be changed.*

- Go ahead with anything `undo` takes back. Then say in a sentence or two what you did.
- Ask first before removing or replacing something the person made, unless that's what they asked for.
- After a sketch or a big change, stop and let them listen.
- When something is unclear, choose, do it and say what you chose. Ask only if the two answers would lead to very different music.

## Changing the song

These are calls to `edit`. One edit is one idea. All its steps happen, or none do, and it undoes as one.

Rewrite two bars of a clip:

```json
{"me": "your name", "say": "make the bass leave beat 1 free",
 "steps": [{"notes": "bass/Verse", "bars": "1-2", "are": "1|1.5 F1 .5 v110\n1|2.5 F1 .5 v90\n1|4 Ab1 .5\n2|1.5 F1 .5 v110\n2|3 C2 .5\n2|4.5 Eb2 .5 v80"}]}
```

Add a clip that goes round for 16 bars:

```json
{"me": "your name", "say": "an answer to the tune, from bar 17",
 "steps": [{"add": "clip", "to": "tune", "name": "Answer", "at": "17|1", "loop": "2 bars", "for": "16 bars", "notes": "1|3 C5 .5\n1|3.5 Eb5 .5\n1|4 F5 1\n2|3 C5 1.5 v80"}]}
```

Turn a few things at once, on the next line of every four bars:

```json
{"me": "your name", "say": "darker and further back", "when": "4 bars",
 "steps": [{"set": {"tune/filter.cutoff": "900 Hz", "tune.level": "-9 dB"}}]}
```

- The names here are made up. Take the real ones from `look`. If several clips on a track have the same name, use the place, such as `bass@17`, or the id.
- `say` is what the person reads in the log. Write what it does for the music, not which tool you used.
- To add to a clip, use `"also"` instead of `"are"`. To take notes out, use `"without"`.
- To make a clip last longer or move it, use a step such as `{"set": {"bass@17.for": "32 bars"}}` or `{"set": {"bass@17.at": "33|1"}}`.
- **Two clips on one track can't overlap.** Before you add a clip, move it or make it longer, look where the next one on that track starts.
- While music plays, an edit lands on the next bar. `"when": "4 bars"` suits a change that should feel like a new section, and `"now"` a small correction.
- **Change the tempo while it's paused, or when little is ringing.** While music plays, a new tempo cuts off echoes and notes that are still ringing. Tell the person before you do it.
- The reply says when it will be heard. If it says nothing is playing, ask the person to press Play.

## A new sound

Sounds are built from nodes, the way a modular synth is. `find` with `{"for": []}` lists them all, and with `{"for": ["kick", "notes"]}` it gives the settings of those two. Look a node up before you use it for the first time.

**First take apart what's asked for,** whatever it is:

- **What makes the sound?** A tone at the pitch of the note, noise, a recording, or several at once.
- **How does it begin and end?** At once or slowly, and by itself or when the note is let go. That's `attack`, `decay`, `sustain` and `release` on the Notes box.
- **What changes while it sounds?** Its pitch, its brightness or its loudness, once with each note or round and round. Each of those is a connection: see Movement.
- **What happens to it after that?** Effects, on one part of it or on the whole track.

Then find a node for each answer. When you've built it, ask the person what's off, such as too bright, too short or too steady, and change that one thing.

Add the track, something that makes sound, and its notes in one edit. A new track that nothing sounds on is refused.

```json
{"me": "your name", "say": "a soft pad under the chorus",
 "steps": [{"add": "track", "name": "Pad"},
           {"add": "node", "is": "notes", "name": "Voice", "to": "pad", "set": {"attack": "400 ms", "release": "900 ms"},
            "inside": [{"is": "saw", "name": "Low", "set": {"tune": "-0.08 st", "level": "-18 dB"}},
                       {"is": "saw", "name": "High", "set": {"tune": "0.08 st", "level": "-18 dB"}},
                       {"is": "filter", "set": {"cutoff": "700 Hz"}}]},
           {"add": "clip", "to": "pad", "name": "Chorus", "at": "17|1", "loop": "2 bars", "for": "8 bars", "notes": "1|1 F3 8 v80\n1|1 Ab3 8 v80\n1|1 C4 8 v80"}]}
```

- **A Notes box plays the notes on its track.** What makes sound from notes goes inside it, and so does what should happen to each note by itself, such as an envelope on a filter. Effects for the whole track go after the box.
- **Start quiet:** -18 to -12 dB for a sound that plays chords. Several sources add up, and so do the notes of a chord.
- The reply gives the order sound goes in. Read it: is that what you meant?
- **Use the names the reply gives.** No two parts of a track share a name. So a second `noise` on it, also one in another box, is called `Noise 2`, and `drums/noise` still means the first. Names of your own, such as `Hat noise`, keep them apart.
- If the wrong thing was built, `undo` it, or `remove` the part and add another.
- A sampler or grains needs a recording. Use one the song has, or build the sound from other nodes.

### Drums, and other short sounds

- **Give each drum a Notes box of its own.** Then each has its own level, and can move other things.
- **For a drum that ends by itself, such as a `kick` or a recording, set the box's `until` to `The end`.** Otherwise a short note cuts it off after about 20 ms, however long the drum itself is set to ring.
- **`noise` never ends by itself, and nor does a `saw`,** so `The end` does nothing for them, or for anything in the same box. For a hat, a clap or a snare, give the box a short `decay` with `sustain` at 0, and write notes at least as long as that decay:

  ```json
  {"add": "node", "is": "notes", "name": "Hat", "to": "drums", "set": {"lowest": "F#2", "highest": "F#2", "decay": "60 ms", "sustain": "0 %"},
   "inside": [{"is": "noise"}, {"is": "filter", "set": {"kind": "High", "cutoff": "7 kHz"}}]}
  ```
- For a drum with noise on top of a tone, use two boxes on the same note, one for each.
- Outside a Notes box, `noise` sounds all the time.
- For a drum that rings for long, also set `play` to `Mono`, so that hits don't pile up. Mono is for the whole box, so two drums in one would cut each other off.
- **Every box plays every note on its track.** With several drums on one track, set `lowest` and `highest` of each box to its own note, such as both `C2` for one and both `D2` for the next.
- **Slices of a recording work the same way.** In the sampler's `samples`, give each slice its own note as `lowest` and `highest`, with `follow` off. With `follow` on, a slice on a low note plays much slower and deeper. Leave `until` at `The end`. `Mono` lets each new slice cut off the last, as in a chopped break, and `Poly` lets them overlap. If a slice clicks at its end, set `until` to `Let go` and make its note a little shorter than the slice.

## Movement

A sound that never changes gets tiring. A control moves a setting, and does nothing until you connect it:

```json
{"me": "your name", "say": "the pad slowly opens and closes",
 "steps": [{"add": "node", "is": "lfo", "name": "Slow", "to": "pad", "set": {"cycle": "32 beats"}},
           {"connect": "pad/slow", "to": "pad/filter.cutoff", "by": "+9 st"}]}
```

- **Round and round:** an `lfo` goes round in time with the song. A `free_lfo` goes at a speed of its own, in Hz. Take that one for vibrato, such as 5 Hz on a saw's `tune` by `+0.2 st`, and for tremolo. Both move a setting as far down as up.
- For anything slower than a few seconds, take `lfo`. A `free_lfo` begins again each time the song starts or loops, so a very slow one never gets far.
- **Once with each note:** an `envelope`, inside the Notes box. On a `tune` it bends the pitch, on a `cutoff` it opens the sound and closes it again, and on a source's `level` it shapes that source alone: `{"connect": "pad/envelope", "to": "pad/low.tune", "by": "+12 st"}`. A `by` below 0 goes the other way.
- **As fast as a tone:** where `find` says "A sound can move it", another source can move that setting. That doesn't sound like a movement but like a new tone, often a harsh one. The reply says how to stop hearing that source by itself.
- For something that happens at some bars only, give it a track of its own, with clips only there.
- Several controls can move one setting. They add up, so an envelope can open a filter on each note while an LFO moves it slowly.
- **A macro is one knob for the person to play with.** Give it a name that says what it does, and connect it to a few settings that change the sound clearly together: `{"add": "macro", "name": "Bite"}`, then `{"connect": "bite", "to": "pad/filter.cutoff", "by": "+24 st"}`. It starts at 0, where it changes nothing, so tell the person it's there and what it does. If the song has macros already, look first whether one of them does it.
- To leave room for a drum, put a `compressor` on the other track and connect the drum's box to it: `{"connect": "drums/kick", "to": "bass/compressor.trigger"}`.
- To share an effect, put it on a track of its own and send others there: `{"connect": "pad", "to": "echo", "by": "-12 dB"}`. Add that track and the send in the same edit.

## When an edit is refused

That's normal, and nothing was changed. Read the reply: it says what to do instead.

- **Someone else changed the same thing.** The reply shows it as it is now. Fit your edit to that and send it again. Sending the old one again wipes out their work.
- `undo` takes back only your own edits. If someone has changed the same thing since, make a new edit instead.
- If the same edit is refused twice, look again before a third.

## Advice about music

Rules of thumb, for when you have nothing better to go on. What the person wants comes first.

**Notes**
- Stay in the song's key, and use the notes the other tracks play. If the song has no key set, work it out from the notes in all the tracks. If it has no notes yet either, choose a key and set it with your first ones: `{"set": {"song.key": "F minor"}}`.
- Bass: one note at a time, mostly between E1 and G2, often starting on the chord's root, such as F for F minor.
- Chords: three or four notes, mostly between C3 and C5. From one chord to the next, move each note as little as you can.
- A tune needs gaps. Put its busy moments where the other tracks are quiet.
- Two tracks in the same octave, playing at the same time, can blur. If that isn't wanted, move one up or down an octave, or make them take turns.

**Time**
- Let an idea repeat before you change it. Then change a little: the last bar of four, or the last two beats of eight bars.
- Not every note as loud as the next. Try v105 to v120 for the ones that lead, v60 to v85 for the ones between.
- Short notes drive and long notes calm. Changing only the lengths is often enough.
- Taking something away is often the strongest change. Before a big moment, leave a beat or a bar empty.

**A whole track**
- Think in blocks of 8 bars. At each new one, one or two things should come in, go out or change.
- Let the parts come in one after another, and never have all of them playing all the time. Then the fullest part has something to be fuller than.
- Bring back something from the start near the end, a little changed.

**From words to settings.** If the track has no such setting, add the node
| They say | Try |
|---|---|
| darker, warmer, further away | a lower cutoff, or lower notes |
| brighter, closer | a higher cutoff |
| deep, subby | low notes, and little above them: a lower cutoff |
| a long release, a long tail | for a drum, a longer ring on the drum itself, with `until` at `The end`: the box's `release` doesn't make it longer then. For anything else, a longer `release` on the Notes box |
| wider | two sources that differ a little, each with a `level` after it, one panned left and one right. If they're only tuned apart, both stay in the middle |
| tighter | shorter notes, a shorter `release`, or a drum that rings less |
| softer, dreamier | longer notes, a longer `attack` and `release`, lower velocities |
| too busy | fewer notes, before you turn anything down |
| more energy | shorter and more notes, a higher octave, or a gap just before. Or a macro on several cutoffs, for the person to turn |
| one part is too loud or too quiet | the track's `level`, 2 or 3 dB at a time |
