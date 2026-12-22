# Suggestions for the architects and designers

A starting point from the research, so nobody begins from nothing. **None of this is decided.** Change or ignore any of it if you find something better.

## The song and edits

- Give each thing in a song a fixed id. Store an edit as "this was X, now it's Y".
- Undo setting by setting. Refuse it, with a reason, if someone has changed the same setting since or the result wouldn't be valid.
- Count time finely enough for loose playing. The tests used 480 steps per beat.
- Don't copy or rescan the whole song for each edit. The test code did, and got slow at 5,000 records.
- A change waits longer than asked only if it needs something that isn't sounding yet, its samples haven't loaded, or landing now would leave the sound invalid.

## The engine

- Mac audio directly, from the one Rust program. One audio thread to start with, and a plan that keeps tracks independent so more can be added.
- Fixed blocks of 32 samples. Controls change once per block and slide smoothly between. Pitch, level and filter cutoff can also be moved at full audio rate. Notes start on the exact sample.
- Voices of the same patch run eight at a time, with a separate path for parts that play one note.
- Edits build a new plan away from the audio thread, then swap it in. Nodes that are still there keep their state, so an unrelated edit is never heard. Nothing is allocated or freed on the audio thread.
- When an instrument is changed, ringing notes finish on the old version.
- Nodes that delay the sound, such as a limiter, declare it, and every track is kept in time around them.
- A node that fails is switched off and the rest keeps playing. A project can be opened with suspect nodes disabled.
- `hear` renders in the background at low priority, through the same code as live sound.
- The next note is always found from musical time, never from a position in a list.
- The engine has to survive headphones being unplugged, the Mac sleeping and the sample rate changing.
- Tempo changes and time signatures are there from the start. All times are stored in beats.
- Low delay from the start, so a MIDI keyboard can be added.

## The app

- **Electron, kept thin:** windows, menus, file dialogs, and starting the Rust program. No project logic. The window can crash or reload while music plays.
- **TypeScript and React** for ordinary controls. **WebGL2** for anything that grows with the song or moves every frame: timeline, clips, notes, automation, meters.
- Drawn content also has a hidden list of what's on screen, for screen readers and tests.
- The same app runs in plain Chromium for tests.

**Talking to the Rust program**
- A WebSocket on this Mac only. It checks where the page came from and needs a token made at each launch, because any web page can try to reach a local port.
- On connecting, the app gets the whole project, then each change in order. If it misses one, it asks for the whole project again.
- The app shows the confirmed project, plus its own changes that aren't confirmed yet, plus whatever is being dragged.
- While dragging something that should be heard, it sends temporary values up to 60 times a second, then one real edit on release.
- Meters and the playhead are sent separately. They can be dropped, and never go into the project or React. They carry the audio clock's time, and the app works out the playhead for each frame.
- If two people or agents change the same setting, the last to arrive wins. Agents' edits are also checked against what they last saw: see [agents.md](../agents.md).

## The tools

- Work out the five jobs in [agents.md](../agents.md) as full transcripts first. They show what's missing faster than a list of fields does.
- Compare the seven tools with a set of about twelve, on hard tasks: 32 bars, four parts, vague requests, and a clip someone changed since the last look.
- Keep all the descriptions together under 3,000 tokens.
- Let an edit name things it's creating, so a new instrument and its connections fit in one call.
- MCP connections don't last, so who an agent is can't depend on one. Give each agent its own address, or a handle from its first `look`.
- If the moment an agent asked for has passed, refuse and offer the next one.

**Notes as text.** One note per line. `2|3.5 Ab1 .5 v96` means bar 2, beat 3.5, A♭1, half a beat long, velocity 96.

- Bars and beats count from 1. C4 is MIDI note 60.
- Small timing shifts are added in ticks: `2|3-10t`.
- Nothing carries over from the line before, and order doesn't matter.
- Drums can also be written as a grid, `kick 1 |x..x ..x. .... x...|`, and JSON is accepted.
- dawai always writes notes back in one standard form.

**What `hear` reports.** A report is under 400 tokens:

1. Loudness, clipping, and tracks that are silent when they shouldn't be.
2. Balance across about six frequency bands.
3. The worst three clashes between tracks, with where and how big.
4. Rhythm: sounds that are late or missing.
5. What changed compared with before, also at matched loudness, so louder isn't mistaken for better.

It can also play one test note through an instrument that has no clip.

## Fast checks

- Count processor time, not the clock, so a busy Mac doesn't fail good changes.
- Run the music clock as fast as the computer can, and refuse real-time sleeps with a check.
- Keep browser tests few, 40 at most to start with. Share one open browser, and give each test its own copy of dawai.
- Keep nodes independent of each other, so changing one doesn't rebuild the rest.
- aaw's sandbox image has no Rust. `.aaw/setup.sh` runs by itself for each new worker, has 10 minutes, runs as the `agent` user, and must be safe to run twice. Leave Mac audio code out of sandbox builds.
