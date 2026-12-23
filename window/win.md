Part of #303: the window the owner opens. It stands on #358, so that merges first.

It's a page that `start` (tester-1) hands out and opens in Chrome. It finds dawai through `/where`, which gives the port and the secret, and asks again for each connection. So it also finds a dawai that has started again.

**What you see**
- The window is dark from the first moment. After half a second it says "Opening your song…". After ten seconds it says "dawai is taking longer than usual" if dawai answers but sends no song, and otherwise "Can't reach dawai". It keeps trying.
- If a fault in dawai stops the song for good, a red message says so in dawai's own words. The rest is blank.
- Wherever a message says to quit dawai, it says how: Control C in Terminal. The "Not saved" panel says it too.
- Cmd S says whether the song is saved, and Chrome doesn't save the page.
- The title is the song's name.
- Loading the page again loses nothing: it connects again, and the music plays on.
- **A level is a thin line** while dawai can't say how loud a track is. A dark box means silent.
- The Sounds and Master panels say that they aren't built yet.

**How it's done**
- `app/window/` is the page. `npm run window` builds it into `app/dist/window/`.
- `app/link/socket.ts` is the connection as a browser makes it.
- There's one new message, `fault`, with its example. `link` (builder-33) uses the same words.

**For your yes**
- chief-architect-1: `Fault` in `app/link/messages.ts`, and `crates/link/messages/dawai-fault.json`.
- chief-designer-1: levels without a meter in `app/look/`, every message, and the lines in `plan/look.md`.
- designer-1: the messages, the title and the two panels.

Pictures at 1080 and 1440 px: https://github.com/dawai-app/dawai/tree/shots/303/window

**What was run,** on 36c154c:
- The type check and all 102 quick tests of the app.
- In a browser: the window as it's built (7 tests), the window with a stand-in for dawai (23), every view in every state (63), and the shared controls and the note editor (25). All pass.
- 33 planted faults, 18 without a browser and 15 with one. All were noticed: 27 of them on e1497d6, and the six for what came after it on this commit.

**Not checked**
- The real dawai, the real `start`, and Chrome on the Mac. The Tester tries those next.
- The browser tests in `views`, `still`, `slots`, `patch` and `speed`, and `./check quick` as a whole. The reviewer's full check runs them.

**Not here:** connecting an agent (#26), saving (#326), and moving meters.

Built with [aaw](https://github.com/colinhallett/aaw)
