# What joins the instructions later

For [dawai/SKILL.md](../dawai/SKILL.md), which is what ships. Each part goes in with the step of #102 that makes it true, in the same pull request, and is then deleted here. This page is never shipped.

## When a change is heard while the music plays (#97)

Whoever switches that on changes four places in SKILL.md, in the same pull request:

1. **The opening** becomes: "A person has a song open and is probably listening to it now. You change it with dawai's tools, and they hear what you did a moment later. Other agents may be working in it too."
2. **"A jam on a short loop"** becomes:

> - **A jam on a short loop.** Stay on those bars. Make one change at a time, small enough to hear, and let it go round before the next. `"when": "loop"` brings a change in at the top of the next round. Don't add sections, and don't write an ending. To start one, pick a bar where every track you'll use is empty from there on, such as after the last clip. Put one clip on each in a single edit, with a short `loop` and a long `for`, such as `"4 bars"` and `"200 bars"`. Then ask the person to press Play from that bar. Past the end of the clips there's silence, so make `for` longer in time.

3. **The third example,** "Turn a few things at once", is introduced with "Turn a few things at once, on the next line of every four bars:", and gets `"when": "4 bars",` after its `say`.
4. **The last line of "Changing the song"** becomes these two:

> - While music plays, an edit lands on the next bar. `"when": "4 bars"` suits a change that should feel like a new section, and `"now"` a small correction.
> - The reply says when it will be heard. If it says nothing is playing, ask the person to press Play.

## With step 2: `add: "track"`, `add: "node"` and `find`

**Near the top, "What you can't do yet"** becomes: "start and stop the music, or add a recording. The person does the first." The sentences about working with the tracks that are there go.

**In "Follow what's asked",** "on the tracks the song has" goes from "A whole track", and this joins the end of it: "Four to six tracks are plenty for a sketch."

**New section, after "Changing the song":**

> ## A new sound
>
> An empty track is silent. Add the track, something that makes sound, and its notes in one edit:
>
> ```json
> {"me": "your name", "say": "a soft pad under the chorus",
>  "steps": [{"add": "track", "name": "Pad"},
>            {"add": "node", "is": "notes", "name": "voice", "to": "pad", "set": {"attack": "400 ms", "release": "900 ms"},
>             "inside": [{"is": "saw", "name": "low", "set": {"tune": "-0.08 st", "level": "-18 dB"}},
>                        {"is": "saw", "name": "high", "set": {"tune": "0.08 st", "level": "-18 dB"}},
>                        {"is": "filter", "set": {"cutoff": "700 Hz"}}]},
>            {"add": "clip", "to": "pad", "name": "Chorus", "at": "17|1", "loop": "2 bars", "for": "8 bars", "notes": "1|1 F3 8 v80\n1|1 Ab3 8 v80\n1|1 C4 8 v80"}]}
> ```
>
> - `find` with a node's name gives its settings. Look one up before you use it for the first time.
> - What makes sound from notes goes inside a Notes box, and so does what should happen to each note by itself. Effects for the whole track go after the box.
> - Start a new sound quiet, at a level of -18 to -12 dB. Several at once add up, and so do the notes of a chord.
> - The sampler and the grains need a recording, and you can't add one yet. Without one they're silent.

**Kick and Noise are in main,** so the section gets a small drum kit: a Notes box for each drum, so that a later `connect` can take the kick by itself. Their settings have to be read from the code then. Noise takes no notes: outside a Notes box it sounds all the time, so the text says to put it inside one.

## With step 3: `connect`

**New section, after "A new sound":**

> ## Movement
>
> A sound that never changes gets tiring. A control can move a setting:
>
> ```json
> {"me": "your name", "say": "the pad slowly opens and closes",
>  "steps": [{"add": "node", "is": "lfo", "name": "slow", "to": "pad", "set": {"cycle": "32 beats"}},
>            {"connect": "pad/slow", "to": "pad/filter.cutoff", "by": "+9 st"}]}
> ```
>
> - An `lfo` goes round by itself, in time with the song. An `envelope` follows each note, and goes inside the Notes box with it.
> - Move one or two things, slowly. A long cycle, such as 32 beats, is felt more than heard.
> - To leave room for the kick, put a `compressor` on the bass and connect the kick to its `trigger`.

**In the table, "more energy":** add "or connect a macro to several cutoffs, so the person can turn one knob".

## Later still

- **`hear`:** replaces most of "You can't hear it".
- **`cue`, once #366 is in:** launching a clip can bring back automation that a person had turned off by moving the knob. Say so before launching. `automation_on` turns it on again without launching anything.
- **An agent's own Play, with `cue`** (decided by botgod for the owner, 23 December 2026). In the instructions: "Play works once the person has pressed Play themselves since dawai was opened. If they were the last to pause or stop, yours stays silent until they press Play again, and the reply says so. Then ask them to press Play, and don't keep trying." In the introduction, shorter: "If your Play is silent, ask the person to press Play, and don't keep trying."
- **Once songs are kept (#326),** this goes back into "When an edit is refused", after "Someone else changed the same thing": "**After dawai has restarted,** you may be refused once for something you had already seen. The reply shows it to you, so go on from there."
- **Looping some bars while they're edited (#365, #374), once #97 is in too:** in "A jam on a short loop", the long `for` and the last sentence go. The person loops the bars instead.
