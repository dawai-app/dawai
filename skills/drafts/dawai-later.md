# What joins the instructions later

For [dawai/SKILL.md](../dawai/SKILL.md), which is what ships. Each part goes in with the step of #102 that makes it true, in the same pull request, and is then deleted here. This page is never shipped.

## Once a new tempo no longer cuts echoes (the last part of #97, or #429)

In "Changing the song", the line "Change the tempo while it's paused, or when little is ringing" goes.

## Later

- **`cue`, once an agent can launch clips (#129):** launching a clip can bring back automation that a person had turned off by moving the knob. Say so before launching. `automation_on` turns it on again without launching anything.
- **Once an agent's own Play can be heard** (the small pull request on #104, decided by botgod for the owner, 23 December 2026). In "Changing the song", the second and third sentence on `cue` become: "Your Play is heard once the person has pressed Play themselves since dawai was opened. If they were the last to pause or stop, it stays silent until they press Play again, and the reply says so. Then ask them to, and don't keep trying." In the introduction: "If your Play is silent, ask the person to press Play, and don't keep trying." The help page `cue` and the tool's description change with it.
- **Once dawai also keeps what each agent has seen (the second part of #60, not #326),** this goes back into "When an edit is refused", after "Someone else changed the same thing": "**After dawai has restarted,** you may be refused once for something you had already seen. The reply shows it to you, so go on from there."
- **Once the plain oscillator, Tone, is in (#398),** in "Movement", at "As fast as a tone": "To make a new tone that stays in tune, connect one Tone to another's `phase`, both at the same pitch or whole octaves apart. Other distances sound like bells or metal."
- **Once sound can feed back through a Delay,** a new point in "Movement": "**Feedback:** connect a node back to a Delay that comes before it, and the sound goes round. There has to be a Delay on the way. A `level` on the way sets how much comes back, and whatever else is on the way works on it again each time round. If more comes back than went in, it grows and howls, until you turn it down." The owner wants that to be possible, so nothing here may warn agents off it.
- **Looping some bars while they're edited (#365, #374), once #97 is in too:** in "A jam on a short loop", the long `for` and the last sentence go. The person loops the bars instead.
