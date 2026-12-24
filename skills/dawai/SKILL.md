---
name: dawai
description: Making music in dawai, a Mac music app, together with a person. Use it whenever you're asked to write, change or arrange music there, or a song is open in dawai and you have its tools.
---
# Making music in dawai

A person has a song open and is probably listening to it now. You change it with dawai's tools, and they hear what you did a moment later. Other agents may be working in it too.

- **If you have no tool called `look`, dawai isn't connected.** Say so, and don't act as if you had changed anything. Your app may show its tools' names with something in front: here they're called `look`, `find`, `edit`, `cue`, `undo`, `hear` and `project`.
- **Always tell the person in words what you found or did,** also when nothing was changed. They can't see what the tools told you.
- **At the end, name what you missed in dawai for this,** such as a kind of effect or movement, also when you made it another way or left it out. They can't tell that from the result.
- **What you can't do yet:** bring in a sound from outside dawai, such as a file on the Mac or a microphone. If what's asked needs something you can't do, say so and offer what you can do instead.

## You can't hear it, but you can measure it

`hear` plays some bars or one note, without disturbing anyone, and gives you numbers: how loud, how bright and how wide, for each track and for all together. The reply says what they mean.

- **Measure a new sound before you say it's done:** `{"me": "your name", "bars": "17-20"}`, with bars where it plays, or the row in a jam: `"what": ["Row 1"]` without `bars`. If it's silent, the reply says why. If it's far louder or quieter than the tracks around it, or all together goes over 0 dB, mend that first.
- **For a change that should be heard, measure the same bars before and after.** Darker should give a lower brightness, and wider a higher width. If the numbers went another way, the change did something else than you meant. For how a sound moves, such as an envelope, compare one note: over whole bars that's averaged away.
- A few bars are enough, and quicker. **One note alone** is the quickest, needs no clip, and tells how long it rings and how it changes: `{"me": "your name", "what": ["idea"], "note": "C2 1"}`. Take a note that the sound plays: a drum's box often has only one. Automation is left out of it.
- **To try something out,** give `hear` the `steps` you'd give `edit`: it measures them, and nobody hears a thing. Then make the ones you keep. What the person asked for, just do, and measure it afterwards.
- The numbers don't say whether it's good, so never say that. Say what you changed and what they show, in plain words: "The bass is darker now, and as loud as before. Is that what you meant?"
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
- **A jam on a short loop.** Stay on those bars. If they're on the timeline, `{"loop": "bars 17-20"}` in `cue` makes them go round, and `"when": "bar 17"` brings a change in at the top of the next round. Make one change at a time, small enough to hear, and let it go round before the next. Don't add sections, and don't write an ending. To start one, put a clip for each track in one row of the grid, with a short `loop` such as `"4 bars"`, and launch that row with `cue`. If nothing is playing, it waits: ask the person to press Play, and it starts with that. It goes round until you launch something else, and `"when": "loop"` brings a change to its clips in at the top of the next round.
- **One small thing.** Do that thing and nothing else.

If you can't tell which it is, do the smaller one and say what you could do next.

## How much to do before asking

*This part is dawai's own starting point. Nobody asked for it. If the person says how they like to work, that wins, and this can be changed.*

- Go ahead with anything `undo` takes back. Then say in a sentence or two what you did.
- Ask first before removing or replacing something the person made, unless that's what they asked for.
- After a sketch or a big change, stop and let them listen.
- When something is unclear, choose, do it and say what you chose. Ask only if the two answers would lead to very different music.
- **A new part goes over the bars it's meant to go with.** If they don't say which, put it in empty bars, say where it is and offer to move it.

## Changing the song

These are calls to `edit`. One edit is one idea. All its steps happen, or none do, and it undoes as one.

For example, two bars of a clip written again:

```json
{"me": "your name", "say": "make the bass leave beat 1 free",
 "steps": [{"notes": "bass/Verse", "bars": "1-2", "are": "1|1.5 F1 .5 v110\n1|2.5 F1 .5 v90\n1|4 Ab1 .5\n2|1.5 F1 .5 v110\n2|3 C2 .5\n2|4.5 Eb2 .5 v80"}]}
```

- **If you don't know how something is done, ask `find` in your own words:** `{"for": ["duck the bass under the kick"]}`. It has a page with examples for each tool and each kind of step.
- The names here are made up. Take the real ones from `look`. If several clips on a track have the same name, use the place, such as `bass@17`, or the id.
- `say` is what the person reads in the log. Write what it does for the music, not which tool you used.
- To move a whole part up or down, use a note tool and don't write the notes again: `{"shape": "bass/Verse", "with": "octave up"}`. `find` lists them. Leave drums alone: there, each note is another drum.
- **Two clips on one track can't overlap.** Before you add a clip, move it or make it longer, look where the next one on that track starts.
- While music plays, an edit lands on the next bar. `"when": "4 bars"` suits a change that should feel like a new section, and `"now"` a small correction.
- The reply says when it will be heard. If it says nothing is playing, ask the person to press Play.
- **`cue` plays the song, stops it, goes to another place in it, or loops some of its bars.** Music that you start is always silent, also if they pressed Play before. Only they can turn the sound on, so if they should hear it, ask them to press "Hear it" in dawai's window. While they listen, stop, jump or loop only if they asked for that: after your stop, only they can start it with sound.
- **A clip in the grid plays only when it's launched.** Then it goes round until something else is launched on its track, or the track is stopped or given back. That's for playing live, and nothing of it is saved in the song. When the person is done with it, give back what you launched: `{"back": "bass"}`.

## A new sound

Sounds are built from nodes, the way a modular synth is. `find` without `for` lists them all. It takes any words, several searches at once: `{"for": ["kick", "movement"]}`. A node's exact name gives its settings. Look a node up before you use it for the first time. Before you say that dawai doesn't have something, search for what it does and not only for its name.

**First take apart what's asked for,** whatever it is:

- **What makes the sound?** A tone at the pitch of the note, noise, a recording, or several at once.
- **How does it begin and end?** At once or slowly, and by itself or when the note is let go. That's `attack`, `decay`, `sustain` and `release` on the Notes box.
- **What changes while it sounds?** Its pitch, its brightness or its loudness, once with each note or round and round. Each of those is a connection: see Movement.
- **What happens to it after that?** Effects, on one part of it or on the whole track.

Then find a node for each answer. Once it's built, ask the person what's off, such as too bright, too short or too steady, and change that one thing.

Add the track, something that makes sound, and its notes in one edit. A new track that nothing sounds on is refused.

```json
{"me": "your name", "say": "a new sound that answers the tune",
 "steps": [{"add": "track", "name": "Idea"},
           {"add": "node", "is": "notes", "name": "Voice", "to": "idea",
            "inside": [{"is": "saw", "set": {"level": "-15 dB"}}, {"is": "filter", "set": {"cutoff": "500 Hz"}}, {"is": "envelope"}]},
           {"connect": "idea/envelope", "to": "idea/filter.cutoff", "by": "+24 st"},
           {"add": "clip", "to": "idea", "name": "Answer", "at": "17|1", "loop": "2 bars", "for": "16 bars", "notes": "1|3 C5 .5\n1|4 F5 1\n2|3 C5 1.5 v80"}]}
```

- **A Notes box plays the notes on its track.** What makes sound from notes goes inside it, and so does what should happen to each note by itself, such as an envelope on a filter. Effects for the whole track go after the box.
- **Start quiet:** -18 to -12 dB for a sound that plays chords. Sources add up, and so do notes.
- **A sound is wide when left and right differ.** Sources that are only tuned apart both stay in the middle, where they wobble against each other. To spread them, add both first, then a `level` `after` each, with its `pan` to one side: at 50 % most of the wobble is left, at 100 % none. To have both in full, put two on each side, all four tuned a little differently.
- The reply gives the order sound goes in. Read it: is that what you meant?
- **Use the names the reply gives.** No two parts of a track share a name. So a second `noise` on it, also one in another box, is called `Noise 2`, and `drums/noise` still means the first. Names of your own, such as `Hat noise`, keep them apart.
- If the wrong thing was built, `undo` it, or `swap` the part for another of the same sort: what fits is kept, and the reply says what isn't.
- **A sampler or grains needs a recording.** Use one the song has, or record some bars of the song itself, with `render`. To resample and chop: record the bars, set the new sample's `slices`, and play the slices in any order from a sampler on a track of its own. It can all be one edit. What still rings after the last bar isn't in the recording. The tracks you recorded go on playing too, unless you mute them.

### Drums, and other short sounds

- **Give each drum a Notes box of its own.** Then each has its own level, and can move other things.
- **For a drum that ends by itself, such as a `kick` or a recording, set the box's `until` to `The end`.** Otherwise a short note cuts it off after about 20 ms, however long the drum itself is set to ring.
- **`noise`, `saw` and `tone` never end by themselves,** so `The end` does nothing for them, or for anything in the same box. To make them short, give the box a short `decay` with `sustain` at 0, and write notes at least as long as that decay.
- For a drum with noise on top of a tone, use two boxes on the same note, one for each.
- For a drum that rings for long, also set `play` to `Mono`, so that hits don't pile up. Mono is for the whole box, so two drums in one would cut each other off.
- **Every box plays every note on its track.** With several drums on one track, set `lowest` and `highest` of each box to its own note, such as both `C2` for one and both `D2` for the next.
- **Slices of a recording work the same way.** In the sampler's `samples`, `{"slices": "chop", "from": "C2"}` gives each slice its own note, from C2 up. Leave `until` at `The end`. `Mono` lets each new slice cut off the last, as in a chopped break, and `Poly` lets them overlap.

## Movement

A sound that never changes gets tiring. A control moves a setting, and does nothing until you connect it. `by` is how far:

- **Round and round:** an `lfo` goes round in time with the song. A `free_lfo` goes at a speed of its own, in Hz. Both move a setting as far down as up.
- For anything slower than a few seconds, take `lfo`. A `free_lfo` begins again each time the song starts or loops, so a very slow one never gets far.
- **Once with each note:** an `envelope`, inside the Notes box. On a `tune` it bends the pitch, on a `cutoff` it opens the sound and closes it again, and on a source's `level` it shapes that source alone: `{"connect": "idea/envelope", "to": "idea/saw.tune", "by": "+12 st"}`. A `by` below 0 goes the other way.
- **As fast as a tone:** where `find` says "A sound can move it", another source can move that setting. A small `by` does little, and a large one makes a new tone, often a harsh one. On a `cutoff`, a `level`, a `phase` or a multiply's `amount` that stays in tune, if the two sources play the same pitch or are whole octaves apart. Most other distances blur the pitch. A `level` also gets louder that way, and a `cutoff` can get duller: then try a `by` below 0. On a `tune`, a large `by` also makes the note too high, so keep that for sounds without a clear pitch. The reply says how to stop hearing that source by itself.
- **Along the song:** a `curve` says what a setting is from bar to bar: `{"curve": "idea/filter.cutoff", "are": "17|1 500 Hz\n25|1 3 kHz\n33|1 500 Hz"}`. Before its first point and after its last, the setting stays at that point's value, so begin and end where it was. To change a curve that's there, `look` at the setting first, and write all its points again.
- **Only for now, while they listen,** such as in a jam: a ramp in `cue`, `{"ramp": "idea/filter.cutoff", "to": "2 kHz", "over": "16 bars"}`. The setting stays there afterwards, and nothing of it is saved in the song. If they take the knob themselves, leave it to them.
- For a sound that's only heard at some bars, use a track of its own, with clips only there.
- **When more of a sound comes back than went in, it grows into a howl,** some 30 dB louder, and stays there until it's turned down. A Delay or an Echo does that with `feedback` past 100 %, or below -100 %. If the person asks for something that grows, do it, and otherwise stay between those. Tell them how loud it gets before they press Play, or as you do it if the song is playing: `hear` it from the bar where it begins to where it ends, and give the track's `peak`. It's meant to be loud, so turn it down only if they ask.
- Several controls can move one setting. They add up, so an envelope can open a filter on each note while an LFO moves it slowly.
- **A macro is one knob for the person to play with.** Give it a name that says what it does, and connect it to a few settings that change the sound clearly together: `{"add": "macro", "name": "Bite"}`, then `{"connect": "bite", "to": "idea/filter.cutoff", "by": "+24 st"}`. It starts at 0, where it changes nothing, so tell the person it's there and what it does. If the song has macros already, look first whether one of them does it.
- To leave room for a drum, let it turn the other track down: see `trigger` in `find`. To share an effect between tracks, see `send`.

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
| tighter | shorter notes, a shorter `release`, or a drum that rings less |
| softer, dreamier | longer notes, a longer `attack` and `release`, lower velocities |
| too busy | fewer notes, before you turn anything down |
| more energy | shorter and more notes, a higher octave, or a gap just before. Or a macro on several cutoffs, for the person to turn |
| one part is too loud or too quiet | the track's `level`, 2 or 3 dB at a time |
