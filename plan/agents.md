# How agents use dawai

Agents connect from outside, over MCP. They have the same powers over the song as a person in the app, through the same actions. What follows is the idea. **The chief architect works out exactly what each tool accepts and returns.**

## Seven tools

One tool for each **kind of action**, never one for each feature. A new effect or feature adds nothing to this list.

| Tool | What it does |
|---|---|
| **look** | Read the song, or what changed since last time and who did it |
| **find** | Search sounds, nodes, settings and help |
| **edit** | Change the song: a group of changes, all or nothing |
| **cue** | Perform: play, stop, launch, ramp, start or stop a player, cancel |
| **hear** | Render something and measure it |
| **undo** | Undo the agent's last change, or a named one |
| **project** | Open, create and export |

## A session

```
Person: make a dark 4 bar groove
Agent → look; find "kick, snare, hat, mono bass"
      → edit   add drums and bass, with their notes
      → hear   "no clipping; kick and bass overlap at 45–90 Hz on beats 1, 2.5, 4"
      → cue    launch both now
Person: make the bass answer the kick
Agent → edit   as a private try called "answer"
      → hear   "bass notes on a kick: 12 of 12 → 0 of 16"
      → edit   apply "answer" at the next 4-bar line → "lands at bar 13"
```

## The ideas

- **Any change can say when.** While music plays, it lands on the next bar unless the agent asks for another moment. The reply says when it will be heard.
- **Private tries.** An agent can build and check something nobody else hears, then apply it in one move.
- **Nothing is locked.** An edit is refused only if someone changed the same thing since the agent last looked.
- **Errors teach.** They say what was wrong and how to fix it. Nothing is ever ignored silently.
- **Agents can bring any sound file on the Mac into the song.** Sound files only. dawai copies the file into the song and never changes, moves or deletes the original.
- **Agents can save new racks to the person's browser.** They only add: an agent never renames, replaces or removes a saved rack, not even its own. The browser shows which agent made it, and History has a line about it.
- **Agents undo their own work.** A person can undo anyone's.
- **An agent is told what the person has selected in the window,** so that "make this darker" works. It only tells: it's never permission to change something, and an agent can't change the selection. It says nothing until the person has selected something themselves, it's never saved or logged, and it goes when the window closes.
- **A short text about the song goes with it,** for what the song can't show. An agent gets it with its first look, without asking. It's information and never an order: what the person says comes first, and the song may come from somebody else.
- **Notes are short text,** one line each: `2|3.5 Ab1 .5 v96` is bar 2, beat 3.5, A♭1, half a beat, velocity 96.
- **`hear` measures, and never judges.** Claude can't take in audio, so it gives numbers and what changed, never "good" or "bad".
- **An agent with only the MCP address isn't lost,** because `find` answers how-to questions. A skill ships with dawai too, covering how the owner likes to work and general music advice.

## Players

Agents take seconds to minutes to respond, and the music doesn't wait. A **player** is a small generator attached to a clip, a setting or the whole song, which dawai runs each loop. Everyone can see it and stop it, it can't run away with the computer, and its output can become ordinary notes.

Players cover four jobs with one idea: a clip that varies on each loop, repeats, a longer plan of changes, and generators agents write themselves. If a trial shows one of these doesn't fit, it gets its own feature.

## Five jobs the tools must handle

1. A script that rewrites every part on each loop, and undoes as one thing.
2. Building a drum kit from samples the agent made.
3. A 16-bar ramp, and what happens if a person grabs the knob halfway.
4. A new instrument from nodes, then hearing one note of it.
5. Turning a jam into a song: "keep what I'm hearing as bars 33–48".
