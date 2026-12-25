# The app

TypeScript, React and Vite. It only draws the song and sends actions: nothing here owns any of it. `look/` knows nothing about the song or the engine.

**Before you draw anything,** read [plan/look.md](../plan/look.md), then run `npm run gallery` in this folder. Port 5310 shows every shared control. `?view=Song`, `Clips` or `Sound` shows a view, and `&state=clips`, `full`, `empty` and the like a state of it. The other states, `&loop=` and `&said=` are in `gallery/views.tsx`. `?view=Song&pretend` shows the window on a song that a program sends it, and `&pretend=slow`, `lost` and the like what can happen then: see `SCENES` in `gallery/pretend.tsx`, and `gallery/stuck.ts` for when dawai has stopped. `?patch` and `?patch=many` show a patch.

- **Folders:** `look/` is the shared controls, `views/` the window and its three views, `gallery/` shows them with made-up songs and tests them, `link/` holds the song that dawai sends and turns what a person does into requests, `time/` turns ticks, bars and beats, and seconds into each other, the same way as `crates/time`.
- **Use what's in `look/`.** Import from `look/index.ts`. If it can't show what you need, ask the chief designer before making something new.
- **The window a person opens** is the page in `window/`. `npm run window` builds it into `dist/window/`. Whoever hands it out answers `/where` with `{"port":…,"secret":"…"}` from dawai's `running.json`, or 503 while there's none, and starts dawai with `--window-page` and the page's exact address. The page asks again for each connection. Never write a port into the app, and never show or log the secret.
- **What goes over the connection** is in `link/messages.ts`, with an example of each in `crates/link/messages/`. Change one only with the chief architect. In tests `link/pretend.ts` stands in for dawai: it does as it's asked and knows no music. Keep it so.
- **What dawai can't do yet** is in `NOT_YET` in `link/act.ts`. Its button says so with `cannot={notYet(act, "…")}`. Take it out of the list once it works.
- **No colours, letter sizes or fonts of your own.** Use the CSS variables, or `look/tokens.ts` on a canvas.
- **Keys** are listed in `look/keys.ts`. Changes go through the chief designer.
- **Things that move on every frame** (meters, playheads) use `useFrame`, never React state.
- **Where a beat is** comes from the timeline object in `views/timeline.ts`, for everything along the song: `x`, `beatAt`, `view` and `bars()`. Read it while drawing. The window keeps the one for Song.
- **To add a tab, a lane, a drawing over a track or a note tool,** add one file to `views/tabs/`, `lanes/`, `over/` or `tools/`. It's found by its name. `views/slot.ts` says what each is given and gives back, and `gallery/examples/` has a small one of each: `?view=Song&examples&open=bass` shows them.
- **Draw only what changed.** Give a `Drawing` a `moves` list of what it reads that no render changes, such as the playhead. A costly one gets `when` too: it keeps its picture until something in that list changes, and what moves goes in `over`. A lot of notes go in `notes`. `npm run speed` times the largest songs, `state=big` in Song and `state=long` in Clips.
- **Each screen has a test** that calls `problems(page)` from `look/check-screen.ts` in every state: empty, loading, very full, failed, and an agent changing it. Use `settled(page)` between doing something and looking, never a fixed wait. Open its pages with `theGallery()` from `gallery/open.ts`, which uses a browser window again when a test is done with it. A test that changes the window for good, such as its clock, asks for its `own`. One with tests inside it calls `done` in each.
- **After any change in `look/`,** run `gallery/states.test.ts` too.
- **A stand-in song that's simpler than a real one hides faults.**
- **Trying a screen by hand:** [gallery/AGENTS.md](gallery/AGENTS.md).
- **Look at a screenshot** of what you made, and put it in the pull request.
- **Mock-ups** go in `drafts/<epic>/`, made with the real controls. Delete each one when its screen is built.
- **Changed how a shared control looks?** Run `npm run pictures` and include the new pictures.
- **A button newly switched on, or new words on a screen:** grep `gallery/*.test.ts` for it and run those files.
- **Grep the CSS before naming a class:** it may be taken.
- **"Background color could not be determined due to a pseudo element"** can come from an ancestor's small `::after`: draw the mark from an element that isn't an ancestor.
- **`problems(page)` takes the keyboard's focus,** so typing after it goes nowhere, and digits 1 to 3 switch views.
- **The pretend song is paused at beat 40.5,** and `pretend.place` doesn't change that. Its settings have no way back (`back`), so test words that need one by themselves, as `look/dial.test.ts` does.
- **Set `pretend.acts` only once the last action is answered** (`!pretend.unanswered`), and await that before looking at `faults`.
- **Wait in a page with `page.waitForFunction`:** a promise on `requestAnimationFrame` hangs the file when it fails.
- **In Playwright,** `Shift+Space` sends Shift first, so a `once` listener is used up on it. Escape in an automation lane with nothing selected closes the track, so a Delete after it deletes the track.
- **A screen test that's slow** goes in a short file, with the parts that only wait side by side.
- **The window on the real program:** `npm run window`, hand out `dist/window/`, and start dawai with `--first-song --stepped --window-page <address>`, with no slash at the end. Write `{"do":"go on","samples":1584}` to its input every 33 ms: each answer's `loudest` shows whether there was sound. First song has no automation, and its Chord and Echo tracks are silent in the first bars. Without a build, take dawai from a draft release `rehearsal-<commit>` (`gh release download`).
- **After joining main into your branch,** `./check quick` may compile Rust for an app-only change: commit the join first, or run `./checks/quick/app`.
- **Trying Undo on a knob:** each arrow or PageUp press is its own edit, so drag once. A refusal line quotes other rows' titles, so press Cancel by its full name, `Cancel: <title>`.
- **Compare what a screen reader gets with what's drawn,** above all in 7/8.
- **Make a scrolling box lower and drag back near its top:** the browser can move it.
- **What's read through `useSyncExternalStore` can flicker** when the object it watches is replaced.
- **Don't key what can be held by its place in a list:** when an agent removes one, a held knob turns another.
