The window's half of saving. **Part of #326.**

**What a person sees**
- **While saving works:** nothing in the top bar. Cmd S answers "Saved. dawai also saves by itself as you go.", only once dawai says that everything is on the disk.
- **Saving starts to fail:** a red "Not saved" in the top bar, and a message that stays, with the reason. It's said once, and goes when saving works again. Cmd S, or pressing "Not saved", opens the panel with the reason and what to do; the message goes then, because the panel says the same.
- **A slow disk:** when dawai refuses Cmd S but goes on trying, the notice says "Not saved yet." and why, in dawai's words.
- **"Saved" is about everything you did before it:** Cmd S waits for changes that are still held back, such as the end of a drag, also over a short break.
- **The connection breaks after Cmd S:** "dawai didn't answer, so this window can't tell whether your song was saved."
- **dawai stops while saving fails:** each message says the last changes are gone, instead of the whole song.
- **dawai went without saying how saving ended** (it crashed, had a fault, or can't be reached): "Your song is saved, except perhaps your last changes."
- **The last song can't be opened:** why, and one bright button, "Open First song". **dawai couldn't start for another reason:** why, and how to try again.
- In Sound, a level is now in line with its track's cable (chief-designer-1's small thing from #385).

**For whoever starts dawai:** while dawai isn't there, `/where` answers 503. With `{"wrong": "…"}` the window says why; with `"first_song": true` too, the button is there, and sends `POST /first-song`.

The words are chief-designer-1's, from #326. To try them: `npm run gallery` in `app`, then `?view=Song&pretend=saves`, `failing`, `last` or `nostart`.

Pictures at 1080 and 1440 px: https://github.com/dawai-app/dawai/tree/shots/303/saving

**The last commit, 2079bc0, hasn't been run yet,** only its types checked. Since the last run it has main brought in twice, now with connecting an agent (#438), and these changes:
- Each Cmd S leads to a save of its own, and the window says nothing about saving until this dawai has (both from the review).
- The Connect button lost code it didn't need, and its test presses as slowly as a person too (part of #457).
- The text under "Not saved" is marked for the look check as text that's only there to be read.

**What was run** before that
- On fca26b5: the window with a stand-in for dawai (35 browser tests). All pass.
- On c2ee9a2, which differs from it by one test only: the type check, the 107 quick tests, the window as it's built (10) and every view in every state (63). All pass. The shared controls and the note editor (25) ran before the review, on fdb1606.
- The 14 tests about saving and starting, once with the browser slowed down four times. All pass.
- Planted faults: 9 without a browser and 26 with one, all noticed. Two of them got past the tests at first, so those tests were made stricter. The first five with a browser ran before the review.

**Not checked:** the real dawai and the real `start` with saving, and Chrome on the Mac.

**Needs,** for a song to be saved at all: the program's half of #326 (builder-34). A dawai without it says so, and the window goes on saying "Not saved", as now.

**For your yes:** chief-designer-1 (all that's seen, and `plan/look.md`).

Built with [aaw](https://github.com/colinhallett/aaw)

