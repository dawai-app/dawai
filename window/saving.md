The window's half of saving. **Part of #326**, and stands on #385.

**What a person sees**
- **While saving works:** nothing in the top bar. Cmd S answers "Saved. dawai also saves by itself as you go.", only once dawai says that everything is on the disk.
- **Saving starts to fail:** a red "Not saved" in the top bar, and a message that stays, with the reason. It's said once, and goes when saving works again. Cmd S then opens the panel with the reason and what to do.
- **The connection breaks after Cmd S:** "dawai didn't answer, so this window can't tell whether your song was saved."
- **dawai stops while saving fails:** each message says the last changes are gone, instead of the whole song.
- **The last song can't be opened:** why, and one bright button, "Open First song". **dawai couldn't start for another reason:** why, and how to try again.
- In Sound, a level is now in line with its track's cable (chief-designer-1's small thing from #385).

**For whoever starts dawai:** while dawai isn't there, `/where` answers 503. With `{"wrong": "…"}` the window says why; with `"first_song": true` too, the button is there, and sends `POST /first-song`.

The words are chief-designer-1's, from #326. To try them: `npm run gallery` in `app`, then `?view=Song&pretend=saves`, `failing`, `last` or `nostart`.
