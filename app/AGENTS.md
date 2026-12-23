# The app

TypeScript, React and Vite. It only draws the song and sends actions: nothing here owns any of it. `look/` knows nothing about the song or the engine.

**Before you draw anything,** read [plan/look.md](../plan/look.md), then run `npm run gallery` in this folder. Port 5310 shows every shared control. `?view=Song`, `Clips` or `Sound` shows a view, and `&state=clips`, `live`, `trouble`, `full`, `empty`, `sevens`, `stopped`, `lost`, `opening` or `newer` a state of it. `?patch` and `?patch=many` show a patch.

- **Folders:** `look/` is the shared controls, `views/` the window and its three views, `gallery/` shows them with made-up songs and tests them, `time/` turns ticks, bars and beats, and seconds into each other, the same way as `crates/time`.
- **Use what's in `look/`.** Import from `look/index.ts`. If it can't show what you need, ask the chief designer before making something new.
- **No colours, letter sizes or fonts of your own.** Use the CSS variables, or `look/tokens.ts` on a canvas.
- **Keys** are listed in `look/keys.ts`. Changes go through the chief designer.
- **Things that move on every frame** (meters, playheads) use `useFrame`, never React state.
- **Where a beat is** comes from the timeline object in `views/timeline.ts`, for everything along the song: `x`, `beatAt`, `view` and `bars()`. Read it while drawing. The window keeps the one for Song.
- **To add a tab, a lane, a drawing over a track or a note tool,** add one file to `views/tabs/`, `lanes/`, `over/` or `tools/`. It's found by its name. `views/slot.ts` says what each is given and gives back, and `gallery/examples/` has a small one of each: `?view=Song&examples&open=bass` shows them.
<<<<<<< HEAD
- **Draw only what changed.** Give a `Drawing` a `moves` list of what it reads that no render changes, such as the playhead. A costly one gets `when` too: it keeps its picture until something in that list changes, and what moves goes in `over`. A lot of notes go in `notes`. `npm run speed` times the largest songs, `state=big` in Song and `state=long` in Clips.
- **Each screen has a test** that calls `problems(page)` from `look/check-screen.ts` in every state: empty, loading, very full, failed, and an agent changing it. Use `settled(page)` between doing something and looking, never a fixed wait. Close its pages when it's done, or they go on drawing under the next one.
=======
- **Draw only what changed.** A `Drawing` with `when` keeps its picture until something in that list changes. What moves goes in `over`, and a lot of notes in `notes`. `npm run speed` times the largest songs, `state=big` in Song and `state=long` in Clips.
- **Each screen has a test** that calls `problems(page)` from `look/check-screen.ts` in every state: empty, loading, very full, failed, and an agent changing it. Use `settled(page)` between doing something and looking, never a fixed wait. Open its pages with `theGallery()` from `gallery/open.ts`, which uses a browser window again when a test is done with it. A test that changes the window for good, such as its clock, asks for its `own`. One with tests inside it calls `done` in each.
>>>>>>> aaw/builder-26-152
- **Look at a screenshot** of what you made, and put it in the pull request.
- **Mock-ups** go in `drafts/<epic>/`, made with the real controls. Delete each one when its screen is built.
- **Changed how a shared control looks?** Run `npm run pictures` and include the new pictures.
