# dawai.app

The Mac app: Electron with our page and our program inside. It starts the program, shows the window and stops the program when it's quit. Anything more belongs in the page or in the program.

- **Make it:** `npm run app` in `app/`, on a Mac with Apple's chip. It's in `app/dist/mac`. The owner's is only made from a folder without uncommitted changes. **Put it in place:** `npm run put`, into the Mac's `/Applications` (a try's goes in its own folder).
- **There's only ever one, whole or not at all** (`swap.ts`). `put` stops, and says why, while dawai runs from any folder, if another app has that name, if one of ours lies elsewhere in `/Applications` or in `~/Applications`, or if macOS says no: it never asks for more rights. After the swap it checks the signature and every file, and puts the old one back if that fails. It never opens or closes dawai, and touches no songs or settings.
- **Never run `put` or a test against the real folders.** Tests make their own.
- **Only the owner's app starts the program with `--aloud`** (`places` in `ours.ts`). Every other start says `--muted` or `--stepped`.
- **To try it, always `npm run app -- --try <folder>`.** That one keeps its files, its songs and itself in that folder, is always muted, and has an id of its own. The other one opens the owner's songs. Which it is stands in `start.json` inside the app, and without that file it doesn't start.
- **Never download, zip or AirDrop it to the owner's Mac:** macOS then marks it, and stops it with a warning. It's built and copied there, and signed by that Mac itself, last of all. Nothing may change inside it after that.
- **Leave out what needs a lasting signature:** `safeStorage`, encrypted cookies, opening at login, Electron's own updates.
- **Everything Electron writes** goes in `window/` in dawai's own folder. macOS itself keeps small files under the app's id in `~/Library`.
- **What the program says** is in `dawai.log` in dawai's own folder, never in a pipe: if this app crashes, the program plays on, and the app finds it when it's opened again. Quitting then stops it by the `pid` in `running.json`, once it has answered to the window's secret.
- **A folder or a song that a person picks** (`POST /pick`): the page says only what for, and gets a number and its name. The path goes from here straight to dawai, with `app_secret`. Neither may get into an answer to the page, a log or an error. In tests a function stands in for the dialog; Playwright's `_electron` can put one in its place in the real app.
- **A song from Finder** (`open-file`) goes to dawai like a picked one, and its number to the page as an event. Only the owner's app claims `.dawai` (`claims` in `ours.ts`): a try that did could be given an owner's song. Once claimed, macOS takes a song for a file, so a dialog for a song has to allow files too.
- **Open Recent** is what the page's `window.dawaiRecent()` gives. The app asks again when the page says `dawai: recent songs` in the console, the title changes or the window gets the keyboard, and what's chosen there goes back to the page as an event, as the other menu items do.
- **Licences** in About are written while it's made, by `checks/full/licences --to`. **The icon** is `icon.svg`, the chief designer's; `icon.png` is the same at 1024.
- **To press things in it by a script:** open it with `--args --remote-debugging-port=<port>` and use Playwright's `chromium.connectOverCDP`.
- **A new Electron** is a new version in `app/package.json`. Its sum comes with its npm package.
- **The real app on GitHub's Linux:** run Electron's `install.js`, put dawai beside it as `dawai-program`, and give it a folder with `main.js`, `window/`, `package.json` and `start.json`. Start it under `xvfb-run` with Playwright's `_electron`.
