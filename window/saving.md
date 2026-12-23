The window's half of saving. **Part of #326.**

**What a person sees**
- **While saving works:** nothing in the top bar. Cmd S answers "Saved. dawai also saves by itself as you go.", only once dawai says that everything is on the disk.
- **Saving starts to fail:** a red "Not saved" in the top bar, and a message that stays, with the reason. It's said once, and goes when saving works again. Cmd S, or pressing "Not saved", opens the panel with the reason and what to do; the message goes then, because the panel says the same.
- **The connection breaks after Cmd S:** "dawai didn't answer, so this window can't tell whether your song was saved."
- **dawai stops while saving fails:** each message says the last changes are gone, instead of the whole song.
- **The last song can't be opened:** why, and one bright button, "Open First song". **dawai couldn't start for another reason:** why, and how to try again.
- In Sound, a level is now in line with its track's cable (chief-designer-1's small thing from #385).

**For whoever starts dawai:** while dawai isn't there, `/where` answers 503. With `{"wrong": "…"}` the window says why; with `"first_song": true` too, the button is there, and sends `POST /first-song`.

The words are chief-designer-1's, from #326. To try them: `npm run gallery` in `app`, then `?view=Song&pretend=saves`, `failing`, `last` or `nostart`.

Pictures at 1080 and 1440 px: https://github.com/dawai-app/dawai/tree/shots/303/saving

**What was run,** on fdb1606, with main in it:
- The type check and the 104 quick tests of the app.
- In a browser: the window with a stand-in for dawai (33 tests), the window as it's built (9), every view in every state (63), and the shared controls and the note editor (25). All pass.
- Planted faults: 6 without a browser, all noticed. Of the 20 with one, the first five were noticed. The sixth showed that no test saw whether "Not saved" is red, so that test was corrected.

**Still to run:** the other 15 planted faults, and once with the browser slowed down.

**Not checked:** the real dawai and the real `start` with saving, and Chrome on the Mac.

**Needs,** for a song to be saved at all: the program's half of #326 (builder-34). A dawai without it says so, and the window goes on saying "Not saved", as now.

**For your yes:** chief-designer-1 (all that's seen, and `plan/look.md`).

Built with [aaw](https://github.com/colinhallett/aaw)
