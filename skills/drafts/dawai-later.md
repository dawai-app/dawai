# What joins the instructions later

For [dawai/SKILL.md](../dawai/SKILL.md), which is what ships. Each part goes in with the step of #102 that makes it true, in the same pull request, and is then deleted here. This page is never shipped.

## Later

- **Once launching brings back a clip's own automation (#453),** after the point "A clip in the grid plays only when it's launched": "Launching can move a knob that someone has set by hand, if the clip has automation for it. Say so first." The same sentence joins the help page `cue`. `automation_on` turns it on again without launching anything.
- **Once sound can feed back through a Delay,** a new point in "Movement": "**Feedback:** connect a node back to a Delay that comes before it, and the sound goes round. There has to be a Delay on the way. A `level` on the way sets how much comes back, and whatever else is on the way works on it again each time round." It goes right before the point on howling, which then says "A Delay does that with `feedback` past 100 %, or below -100 %, and so does a `level` on the way round that's too high." The owner wants howling to be possible, so nothing here may warn agents off it.
