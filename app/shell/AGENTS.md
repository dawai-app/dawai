# dawai.app

The Mac app: Electron with our page and our program inside. It starts the program, shows the window and stops the program when it's quit. Anything more belongs in the page or in the program.

- **Make it:** `npm run app` in `app/`, on a Mac with Apple's chip. It's in `app/dist/mac`. The owner's is only made from a folder without uncommitted changes. **Put it in place:** `npm run put`, into `~/Applications`. It refuses while dawai runs, or if another app has that name.
- **To try it, always `npm run app -- --try <folder>`.** That one keeps its files, its songs and itself in that folder, is always muted, and has an id of its own. The other one opens the owner's songs. Which it is stands in `start.json` inside the app, and without that file it doesn't start.
- **Never download, zip or AirDrop it to the owner's Mac:** macOS then marks it, and stops it with a warning. It's built and copied there, and signed by that Mac itself, last of all. Nothing may change inside it after that.
- **Leave out what needs a lasting signature:** `safeStorage`, encrypted cookies, opening at login, Electron's own updates.
- **Everything Electron writes** goes in `window/` in dawai's own folder. macOS itself keeps small files under the app's id in `~/Library`.
- **What the program says** is in `dawai.log` in dawai's own folder, never in a pipe: if this app crashes, the program plays on, and the app finds it when it's opened again. Quitting then stops it by the `pid` in `running.json`, once it has answered to the window's secret.
- **Licences** in About are written while it's made, by `checks/full/licences --to`. **The icon** is `icon.svg`, the chief designer's; `icon.png` is the same at 1024.
- **To press things in it by a script:** open it with `--args --remote-debugging-port=<port>` and use Playwright's `chromium.connectOverCDP`.
- **A new Electron** is a new version in `app/package.json`. Its sum comes with its npm package.
