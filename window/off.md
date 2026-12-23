What dawai can't do yet now looks off, and the empty places say what they're for. **Part of #414** (points 1 to 5; 6 and 7 are builder-33's).

**What a person sees**
1. **What's off is a plain dim word with no outline,** everywhere, also in panels and menus. It keeps its place and size. Pointing at it still says "dawai can't do this yet." So words that can be pressed, such as Undo, Cancel, the tempo and "Not heard yet", are bright now.
2. **The Ramp box and "Record moves" aren't there until they work.** "Ramp…" in a knob's menu is off. With no macros in the song, the left column says "No macros yet."
3. **The next 8 bars say what they're for:** "What's about to change shows up here, in the bar where it lands." It goes for good the first time something waits there.
4. **"You'll hear this after you pause…" goes** when dawai stops, is lost or has a fault.
5. **A drag is one line in "What's happened",** and undone it's the same line: "undone by you", with Redo. The line says where the whole drag went, from its beginning to its end, once dawai sends those words (`together`, from builder-33). Until then it says the last step, as now.

**Every control, with what the real dawai answers today** (from reading the window and `link`, and builder-33's answers)

| Works | Off, and says so |
|---|---|
| Play, Pause, and jumping on the ruler | Solo |
| Mute | Launching a clip, a row, and Stop in Clips |
| Levels, knobs and macros | "Stop agents" |
| Renaming a macro or a box | "Keep what I'm hearing" |
| Switching a box on and off | "Add a track", "Add a clip", "Find a sound" |
| Undo and Redo, in the list and by keys | "Put in the song" |
| Cancel, on what waits | The note tools: Swing, Humanise, Octave up and down, Reverse, Snap, "Turn into a sample" |
| Views, tabs, Grid, zoom, opening a track or a clip | In a box's menu: Duplicate, "Turn into a sample…", Remove, "Start it again" |
| "Not saved", tempo and names, which open a panel | "Ramp…" in a knob's menu |

- **Not shown at all:** the Ramp box, "Record moves", "Back to the song", "Clear solo", giving a knob back, and starting or stopping a player. Nothing can cause the last four yet.
- **It works, but isn't heard at once:** while the song plays, a change is only heard from the next Play or jump. The window says so.
- **Two keys for what's off say so in a notice:** S, "dawai can't solo tracks yet.", and Cmd ., "dawai can't stop agents yet.", with "To stop the sound, press Pause." while it plays.
- **Still wrong, with a ticket of its own (#424):** a setting that's a recording or a text looks like a knob and does nothing. No song of today's dawai can load a recording yet.

Pictures at 1080 and 1440 px: https://github.com/dawai-app/dawai/tree/shots/303/off

**What was run.** All pass:
- On 30a57cf: the type check, the 103 quick tests of the app, and in the browser the window with a stand-in for dawai (28), the gallery and notes (26), every view in every state (63), the views' own tests (35) and the window as built (7).
- On 29ec4a8, the same with main brought in: the type check, the quick tests, and the five changed browser tests with the browser slowed down four times.
- 21 mistakes made on purpose, one at a time: a test noticed each.

**Not checked:** the real dawai. The Tester tried a drag and its undo with it before this change: the drag's line stayed, "undone by You", with Redo.

**For your yes:** chief-designer-1 (all that's seen, and `plan/look.md`).

Built with [aaw](https://github.com/colinhallett/aaw)
