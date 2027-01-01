# The app

TypeScript, React and Vite. It only draws the song and sends actions: nothing here owns any of it. `look/` knows nothing about the song or the engine.

**Before you draw anything,** read [plan/look.md](../plan/look.md), then run `npm run gallery` in this folder. Port 5310 shows every shared control. `?view=Song`, `Clips` or `Sound` shows a view, and `&state=clips`, `full`, `empty` and the like a state of it. The other states, `&loop=` and `&said=` are in `gallery/views.tsx`. `?view=Song&pretend` shows the window on a song that a program sends it, and `&pretend=slow`, `lost` and the like what can happen then: see `SCENES` in `gallery/pretend.tsx`, and `gallery/stuck.ts` for when dawai has stopped. `?patch` and `?patch=many` show a patch.

- **Folders:** `look/` is the shared controls, `views/` the window and its three views, `gallery/` shows them with made-up songs and tests them, `link/` holds the song that dawai sends and turns what a person does into requests, `shell/` is the Mac app, `time/` turns ticks, bars and beats, and seconds into each other, the same way as `crates/time`.
- **One part, one place,** so changes side by side don't meet: `views/mixer/`, `graph/`, `racks/` and `browser/`; a CSS file for each part, which `views.css` loads; the types in `views/model/` (taken from `views/model.ts`); what `window.tsx` keeps and does in `views/window/`; and the requests in `link/mixer.ts`, `graph.ts` and `boxes.ts`, `macros.ts` (racks) and `browser.ts`.
- **Use what's in `look/`.** Import from `look/index.ts`. If it can't show what you need, ask the chief designer before making something new.
- **The window a person opens** is the page in `window/`. `npm run window` builds it into `dist/window/`. Whoever hands it out answers `/where` with `{"port":…,"secret":"…"}` from dawai's `running.json`, or 503 while there's none, and starts dawai with `--window-page` and the page's exact address. The page asks again for each connection. Never write a port into the app, and never show or log the secret.
- **The Mac app** around that page is in `shell/`: [shell/AGENTS.md](shell/AGENTS.md).
- **The window takes nothing from `crates` but the code of the two ready-made players,** in one file (`ready.ts`). Anything else comes from dawai over the connection, or needs the chief architect's yes.
- **What goes over the connection** is in `link/messages.ts`, with an example of each in `crates/link/messages/`. Change one only with the chief architect. In tests `link/pretend.ts` stands in for dawai: it does as it's asked and knows no music. Keep it so.
- **What dawai can't do yet** is in `NOT_YET` in `link/act.ts`. Its button says so with `cannot={notYet(act, "…")}`. Take it out of the list once it works.
- **No colours, letter sizes or fonts of your own.** Use the CSS variables, or `look/tokens.ts` on a canvas.
- **Words on a screen** follow the rule and the list of names in [plan/look.md](../plan/look.md#words). In short: use the term musicians know, the same one everywhere. A label is one to three words, and a hint one short sentence. Say what a thing is, never how nice or simple it is, and leave out what isn't needed. If a term isn't in the list, ask the chief designer and add it there. A reviewer holds every new word against this, in buttons, hints, notices, menus and what's read aloud. Mended so far:
  - "Keep what I'm hearing" became "Capture"
  - "Find a sound" became "Search sounds"
  - "Turn one and they all turn" went: you see it when you turn one
  - "Agents get the same ones" went: whoever reads it can do nothing with it
- **Keys** are listed in `look/keys.ts`. Changes go through the chief designer.
- **Things that move on every frame** (meters, playheads) use `useFrame`, never React state. After 3 s with no message from dawai and nothing from the person, it steps ten times a second (`look/clock.ts`): what moves by time alone calls `stir()` when it moves.
- **Where a beat is** comes from the timeline object in `views/timeline.ts`, for everything along the song: `x`, `beatAt`, `view` and `bars()`. Read it while drawing. The window keeps the one for Song.
- **To add a tab, a drawing over a track or a note tool,** add one file to `views/tabs/`, `over/` or `tools/`. It's found by its name. `views/slot.ts` says what each is given and gives back, and `gallery/examples/` has a small one of each: `?view=Song&examples&open=bass&tab=example` shows them.
- **Draw only what changed.** Give a `Drawing` a `moves` list of what it reads that no render changes, such as the playhead. A costly one gets `when` too: it keeps its picture until something in that list changes, and what moves goes in `over`. A lot of notes go in `notes`. `npm run speed` times the largest songs, `state=big` in Song and `state=long` in Clips.
- **Each screen has a test** that calls `problems(page)` from `look/check-screen.ts` in every state: empty, loading, very full, failed, and an agent changing it. Use `settled(page)` between doing something and looking, never a fixed wait. Open its pages with `theGallery()` from `gallery/open.ts`, which uses a browser window again when a test is done with it. A test that changes the window for good, such as its clock, asks for its `own`. One with tests inside it calls `done` in each.
- **After any change in `look/`,** run `gallery/states.test.ts` too.
- **A stand-in song that's simpler than a real one hides faults.**
- **Trying a screen by hand, or testing one:** [gallery/AGENTS.md](gallery/AGENTS.md).
- **Look at a screenshot** of what you made, and put it in the pull request.
- **Mock-ups** go in `drafts/<epic>/`, made with the real controls. Delete each one when its screen is built.
- **Changed how a shared control looks?** Run `npm run pictures` and include the new pictures.
- **A button newly switched on, or new words on a screen:** grep `gallery/*.test.ts` for it and run those files.
- **Grep the CSS before naming a class:** it may be taken.
- **After joining main into your branch,** `./check quick` may compile Rust for an app-only change: commit the join first, or run `./checks/quick/app`.
- **Compare what a screen reader gets with what's drawn,** above all in 7/8.
- **What's read through `useSyncExternalStore` can flicker** when the object it watches is replaced.
- **Don't key what can be held by its place in a list:** when an agent removes one, a held knob turns another.
- **A cable that dawai sends to a track has no `into`,** but one that `link/pretend.ts` makes does: `w.into === "sound"` passes the screen tests and is wrong for real. Write `(w.into ?? "sound")`. And several cables can go into one device.
- **The window begins afresh with each song** (`key={known.songs}`), and its layout effects run before those of `link/live.tsx`. What `Live` keeps from song to song goes by the song's number, or it meets the new song's data first.
- **An effect never returns what `scrollIntoView` or another `scroll…` gives:** newer Chrome gives a promise, and the window goes blank. `tsc` doesn't see it.
