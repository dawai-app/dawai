# What joins the instructions later

For [dawai/SKILL.md](../dawai/SKILL.md), which is what ships. Each part goes in with the step of #102 that makes it true, in the same pull request, and is then deleted here. This page is never shipped.

## Once a new tempo no longer cuts echoes (the last part of #97, or #429)

In "Changing the song", the line "Change the tempo while it's paused, or when little is ringing" goes.

## With `add: "macro"`, right after the step with nodes (#102)

**In "Movement":** "**A macro is one knob for the person to play with.** Connect it to a few settings that change the sound clearly together: `{"add": "macro", "name": "Bite"}`. At 0 it changes nothing."

**In the table, "more energy":** add "or a macro on several cutoffs, for the person to turn".

## Later

- **`hear`:** replaces most of "You can't hear it".
- **`cue`, once an agent can launch clips (#129):** launching a clip can bring back automation that a person had turned off by moving the knob. Say so before launching. `automation_on` turns it on again without launching anything.
- **An agent's own Play, with `cue`** (decided by botgod for the owner, 23 December 2026). In the instructions: "Play works once the person has pressed Play themselves since dawai was opened. If they were the last to pause or stop, yours stays silent until they press Play again, and the reply says so. Then ask them to press Play, and don't keep trying." In the introduction, shorter: "If your Play is silent, ask the person to press Play, and don't keep trying."
- **`wait` in `look` (#101),** a new line in "Start by looking": "`{"me": "your name", "wait": 50}` waits until someone else changes something, and says what. Use it when you were asked to follow along, or when you work with other agents. Say first that you're waiting: in many apps the person can't write to you meanwhile."
- **Once dawai also keeps what each agent has seen (the second part of #60, not #326),** this goes back into "When an edit is refused", after "Someone else changed the same thing": "**After dawai has restarted,** you may be refused once for something you had already seen. The reply shows it to you, so go on from there."
- **Looping some bars while they're edited (#365, #374), once #97 is in too:** in "A jam on a short loop", the long `for` and the last sentence go. The person loops the bars instead.
