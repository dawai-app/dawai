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

## With `add: "macro"`, right after the step with nodes (#102)

**In "Movement":** "**A macro is one knob for the person to play with.** Connect it to a few settings that change the sound clearly together: `{"add": "macro", "name": "Bite"}`. At 0 it changes nothing."

**In the table, "more energy":** add "or a macro on several cutoffs, for the person to turn".

## Later

- **`hear`:** replaces most of "You can't hear it".
- **`cue`, once #366 is in:** launching a clip can bring back automation that a person had turned off by moving the knob. Say so before launching. `automation_on` turns it on again without launching anything.
- **An agent's own Play, with `cue`** (decided by botgod for the owner, 23 December 2026). In the instructions: "Play works once the person has pressed Play themselves since dawai was opened. If they were the last to pause or stop, yours stays silent until they press Play again, and the reply says so. Then ask them to press Play, and don't keep trying." In the introduction, shorter: "If your Play is silent, ask the person to press Play, and don't keep trying."
- **`wait` in `look` (#101),** a new line in "Start by looking": "`{"me": "your name", "wait": 50}` waits until someone else changes something, and says what. Use it when you were asked to follow along, or when you work with other agents. Say first that you're waiting: in many apps the person can't write to you meanwhile."
- **Once songs are kept (#326),** this goes back into "When an edit is refused", after "Someone else changed the same thing": "**After dawai has restarted,** you may be refused once for something you had already seen. The reply shows it to you, so go on from there."
- **Looping some bars while they're edited (#365, #374), once #97 is in too:** in "A jam on a short loop", the long `for` and the last sentence go. The person loops the bars instead.
