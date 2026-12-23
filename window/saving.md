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

**What was run,** at de47d03a on `aaw/builder-34-326`, which holds this and builder-34's half. Its `app/` is the same as here at 2079bc0.
- **Every screen test:** 307 pass, none fails. **Quick tests:** 121 pass, and the types are right.
- **Saving's own tests with the browser slowed down four times:** 16 of 16 pass.
- **Mistakes planted on purpose:** 16 of 16 noticed. The other 22 were noticed on earlier commits.
- **The built window on the real dawai,** with reviewer-102's five trials: Cmd S during a drag, dawai killed right after "Saved", short breaks in the connection, stopping while saving fails, and "Open First song" pressed twice. All pass.

New since the first review: each Cmd S leads to a save of its own, the window says nothing about saving until this dawai has, and the Connect button lost code it didn't need (part of #457).

**Not checked:** the real `start`, which isn't in this repository, and Chrome on the Mac.

**Needs,** for a song to be saved at all: the program's half of #326 (builder-34). A dawai without it says so, and the window goes on saying "Not saved", as now.

**For your yes:** chief-designer-1 (all that's seen, and `plan/look.md`).

Built with [aaw](https://github.com/colinhallett/aaw)

