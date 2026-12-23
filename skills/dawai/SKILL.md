---
name: dawai
description: Making music in dawai, a Mac music app, together with a person. Use it whenever you're asked to write, change or arrange music there, or a song is open in dawai and you have its tools.
---
# Making music in dawai

A person has a song open and is probably listening to it now. You change it with dawai's tools, and they hear what you did a moment later. Other agents may be working in it too.

- **If you have no tool called `look`, dawai isn't connected.** Say so, and don't act as if you had changed anything. Your app may show its tools' names with something in front: here they're called `look`, `edit` and `undo`.
- **Always tell the person in words what you found or did,** also when nothing was changed. They can't see what the tools told you.
- **What you can't do yet:** add a track or a sound, or start and stop the music. Work with the tracks that are there. If what's asked needs a new one, such as drums in a song without any, say so and offer what you can do instead.

## You can't hear it

dawai can't measure the sound for you yet either. You know the notes, the settings and what they usually do, and nothing else.

- Never say that something sounds good, or that it works. Say what you changed and what it should do: "The bass now leaves beat 1 to the drums. Is that what you meant?"
- The person's ears decide. Ask what they hear, and believe it over your own idea.
- **If they hear very little of anything, don't turn the tracks up.** dawai usually plays much quieter than the song, 24 dB, on purpose, to be safe for ears and speakers. So first ask them to turn their Mac up a little at a time. If they hear nothing at all, ask first whether it's playing.

## Start by looking

- `look` gives you a name. Pass it as `me` in every call. Where an example here says `"your name"`, put that name. If you've been here before, ask for the name you had.
- Read the tempo, the key and the signature. Then look at the tracks you'll change, and the ones that play with them, in full: `{"me": "your name", "at": ["bass", "tune/Verse"]}`.
- Look again before each new job. The person has probably changed something since.

## Follow what's asked

It differs every time. Don't assume one way of working, and don't turn one into the other.

- **A whole track.** Sketch all of it, roughly, from start to end, on the tracks the song has. A plan with every section in it is worth more than eight perfect bars. Work in a few large edits, one for each section or part.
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

## When an edit is refused

That's normal, and nothing was changed. Read the reply: it says what to do instead.

- **Someone else changed the same thing.** The reply shows it as it is now. Fit your edit to that and send it again. Sending the old one again wipes out their work.
- `undo` takes back only your own edits. If someone has changed the same thing since, make a new edit instead.
- If the same edit is refused twice, look again before a third.

## Advice about music

Rules of thumb, for when you have nothing better to go on. What the person wants comes first.

**Notes**
- Stay in the song's key, and use the notes the other tracks play. If the song has no key set, work it out from the notes in all the tracks.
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

**From words to settings,** if the track has them
| They say | Try |
|---|---|
| darker, warmer, further away | a lower cutoff, or lower notes |
| brighter, closer | a higher cutoff |
| tighter | shorter notes, or a shorter `release` on its Notes box |
| softer, dreamier | longer notes, a longer `attack` and `release`, lower velocities |
| too busy | fewer notes, before you turn anything down |
| more energy | shorter and more notes, a higher octave, or a gap just before |
| one part is too loud or too quiet | the track's `level`, 2 or 3 dB at a time |
