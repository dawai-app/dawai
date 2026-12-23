Designer: what's seen when bars loop. Settled with architect-2, designer-5 and the chief designer. By reading and writing only: no picture yet, nothing measured. The chief architect still has to say yes to the core's part, so what's marked (core) could change.

**Choosing the bars**
- **Drag along the bar numbers** in the ruler, also inside a band that's there. It takes whole bars, whatever the Grid says, and at least one. A draft shows while you drag, Escape drops it, and letting go starts the loop. Moving less than 6 px is still a click, which jumps as today. The sections' row above keeps its own drags.
- **Drag an end** to move it. Each can be grabbed for 24 px, most of it outside the band. It counts on letting go.
- **L, anywhere:** loop on or off. With no band yet, it loops the section you're in. The last section goes to the end of the last clip. With no section, or nothing after the playhead, it's four bars from the playhead's bar.
- **On the ruler, by keyboard:** Option Left/Right moves the band a bar, Shift Option Left/Right moves its end.
- **The ruler's menu,** by right-click or Cmd Enter: "Loop “Drop”, bars 17–32", "Loop" (ticked when on, L), "Remove the loop".
- **Once bars can be selected (#153):** L loops those, and their menu has "Loop these bars". Nothing here waits for that.

**The ruler**
- **On:** a band over the bar numbers, a little lighter, its numbers bright, with a solid bright line at its foot. Its ends are 4 px thick and only as high as the row of numbers, so they aren't taken for the playhead. No track's colour and no red.
- **Off:** the same band, dim and thin, without the fill. It stays until it's removed or another is dragged. Everybody sees the same one, and it's gone when dawai closes.
- **Waiting:** dashed. The old loop goes on until the new one starts, so a solid and a dashed band can show together for up to a bar. Only one can wait, and a newer one takes its place.
- The way back to the playhead and the landing flags lie over the band.
- A band may be in the empty bars or past the end of the song. The timeline is always long enough to show it.
- Nothing outside the band is dimmed, because dim means silent.

**The top bar: one button for as long as there's a band,** in all three views, after "Back to the song"
- **On:** "Looping 17–20", with a bright outline and no fill, like "Muted". **Off:** "Loop 17–20", an ordinary button. Pressing it switches between the two. **Waiting to start:** a dashed edge, and pressing it cancels.
- Pointing at it says the key, and who set it if it wasn't you: "Moss is looping bars 17–20. Stop looping (L)".
- It goes when the band is removed, and while the sound is lost, starting or stopped.
- **What gives way:** the names first, as always. Under 1320 px it's "Looping" when on and "Loop" when off, and pointing at it says the bars. It never goes away because there's little room: the owner was told one click turns the loop back on. Under 1200 px the tempo button goes for as long as there's a band, on or off. If "Not saved" or "Not heard yet" are still there by then, ask the chief designer.

**The next 8 bars** show the bars as they'll be heard: 19, 20, 17, 18… (core: it sends them, so nothing is worked out twice)
- Where it goes round, the line is no brighter than where a section starts, and beside it, in bright letters, "Back to 17" in place of the bar's number and section. It's dashed while the loop is waiting. A ramp is drawn straight across.
- What's waiting sits where it'll be heard, and "in 3 bars" counts bars as heard. "4 bars" is the song's own line of every four bars (17, 21, 25…), or the going back if the band has no such line. So in a one-bar loop it's the next time round.
- A change that asked for a bar outside the band isn't on the strip and has no flag. Its row comes last, says "bar 33, not while looping", and keeps Cancel. When the loop goes off it says "in 13 bars" again.

**What happens**
- **Turned on with the playhead inside:** at once, without a jump. **Outside, playing:** it jumps there on the next bar, and waits in About to land as "loop bars 17–20", with Cancel. **Outside, paused:** the playhead goes to the first bar at once. So a loop that's on always has the playhead in it.
- **Paused while it waits to start:** it goes on waiting. Play starts where the playhead is, and jumps on the next bar.
- **Turned off:** at once, and the song plays on.
- **Clicking the ruler outside the band:** jumps on the next bar, and the loop goes off when it does. Cancel the jump and the loop stays. **Inside:** it jumps and stays on.
- **An end moved so the playhead is outside:** it jumps to the band on the next bar.
- **Pause or stop:** the loop stays on.
- **A clip launched from Clips** plays over its track with its own length, and nothing new shows. "Back to the song" gives the track back and leaves the loop on.
- **Stop agents** leaves the loop on too. If an agent turned it on, it says so: "Clips keep playing, and bars 17–20 keep looping."
- **A signature change** (core): the band goes out to whole bars from the place you chose, so changing back gives the band you had. A tempo change moves nothing.

**Words**
- When an agent does it, a notice: "▲ Moss is looping bars 17–20." [Stop looping]. In What's happened it's one dim line, without Undo.
- VoiceOver: "Looping bars 17 to 20", "Loop off". The ruler says "Bar 18, Drop, in the loop".
- **"Keep what I'm hearing",** if the song went round: "The song went round while you played, so they have no place of their own." While bars loop, its box has one more choice, never the one that's filled in: "The last time round, bars 17–20". It puts the last full time round back over those bars, and says what it replaces. It isn't there before the first full time round. architect-6 has said yes, and designer-5 has the words: https://github.com/dawai-app/dawai/issues/365#issuecomment-7984123960

**`app/look/keys.ts`:** Anywhere: "L", "Loop on or off". The ruler: "Option Left, Right", "Move the loop a bar"; "Shift Option Left, Right", "Move its end"; "Cmd Enter", "Its menu. Right-click does the same".

**In the pull request, for the chief designer's yes and mine**
- Song with the band on, off, waiting and one bar long, with the whole song showing and zoomed in. The way back lying over it. Clips with "Looping 17–20". The top bar at 1080 px with everything at once.
- That top bar as a case in the width test in `app/gallery/states.test.ts`.
- Two or three lines in `plan/look.md`.
