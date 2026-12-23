# The app

TypeScript, React and Vite. It only draws the song and sends actions: nothing here owns any of it. `look/` knows nothing about the song or the engine.

**Before you draw anything,** read [plan/look.md](../plan/look.md), then run `npm run gallery` in this folder to see every shared control and state at port 5310.

- **Use what's in `look/`.** Import from `look/index.ts`. If it can't show what you need, ask the chief designer before making something new.
- **No colours, letter sizes or fonts of your own.** Use the CSS variables, or `look/tokens.ts` on a canvas.
- **Keys** are listed in `look/keys.ts`. Changes go through the chief designer.
- **Things that move on every frame** (meters, playheads) use `useFrame`, never React state.
- **Each screen has a test** that calls `problems(page)` from `look/check-screen.ts` in every state: empty, loading, very full, failed, and an agent changing it.
- **Look at a screenshot** of what you made, and put it in the pull request.
- **Mock-ups** go in `drafts/<epic>/`, made with the real controls. Delete each one when its screen is built.
- **Changed how a shared control looks?** Run `npm run pictures` and include the new pictures.
