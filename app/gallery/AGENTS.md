# Trying a screen by hand

- **How:** a throwaway script, never committed, that uses `openGallery()` and `settled()` from `open.ts`. With no browser, run the real parts in jsdom, installed outside the repository.
- **What to try:** focus after a button goes away; Escape or the right button during a drag; a release that never comes; the page scrolling, or an agent moving things, under a drag; a graphics chip that starts again.
- **After Chrome scrolls by itself,** `settled` waits 2 seconds. Wait for the event and a few frames instead, as `scroller` in `slots.test.ts` does.
- **A drag or an arrow key on a knob** sends `turn` and then `let_go`, not `edit`: look in `pretend.changes`, and wait with `answered(page)`, as in `pretend.test.ts`.
