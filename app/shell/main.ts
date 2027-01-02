// dawai as an app: it starts our program, shows the window, and stops the program when it's quit. Closing the window doesn't.
// Before either, the page saves what was still being typed.
// Everything else is in the page and in the program, so this stays thin.
import { app, BrowserWindow, dialog, Menu, nativeTheme, net, protocol, session, shell, type MenuItemConstructorOptions, type WebContents } from "electron";
import { mkdirSync, readdirSync, readFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import type { PickFor } from "../link/messages.ts";
import { about, licence, TEXTS } from "./about.ts";
import { NAME, PAGE, places, PROGRAM, readStart, START } from "./ours.ts";
import { Program, opensIn } from "./program.ts";

const here = dirname(fileURLToPath(import.meta.url)), page = join(here, "window");
const at = places(readStart(readFileSync(join(here, START), "utf8")), app.getPath("home"));

// Before Electron is ready, so that all it writes goes in dawai's own folder.
mkdirSync(join(at.data, "window"), { recursive: true });
app.setPath("userData", join(at.data, "window"));
app.setPath("logs", join(at.data, "window", "logs"));
// The window keeps no secrets. Without this the Mac could ask for a password, and again for each new version.
app.commandLine.appendSwitch("use-mock-keychain");
protocol.registerSchemesAsPrivileged([{ scheme: "dawai", privileges: { standard: true, secure: true, supportFetchAPI: true } }]);

const program = new Program(join(dirname(process.execPath), PROGRAM), at);
let window: BrowserWindow | undefined, aboutWindow: BrowserWindow | undefined;

/** A window on one of our own addresses. The colour is the page's own, or it flashes white. */
function opens(address: string, set: Electron.BrowserWindowConstructorOptions) {
  const w = new BrowserWindow({ title: NAME, backgroundColor: "#142421", show: false, ...set, webPreferences: { contextIsolation: true, sandbox: true, nodeIntegration: false } });
  w.once("ready-to-show", () => w.show());
  void w.loadURL(PAGE + address);
  return w;
}
function show(): BrowserWindow {
  if (window) {
    if (window.isMinimized()) window.restore();
    window.focus();
    return window;
  }
  // The page can't be drawn narrower: see frame.css.
  window = opens("/", { width: 1440, height: 900, minWidth: 1080, minHeight: 600 });
  window.once("closed", () => { window = undefined; menus(); });
  const w = window;
  // The page says when it has another list of the last songs (views/songs.tsx). Its title is the song's name, so it changes
  // with a new name too.
  w.webContents.on("console-message", ({ message }) => { if (message === "dawai: recent songs") void looksForRecent(); });
  w.webContents.on("page-title-updated", () => void looksForRecent());
  w.on("focus", () => void looksForRecent());
  w.on("close", (e) => {
    e.preventDefault();
    void mayGo(w, "Close without it").then((go) => { if (go) w.destroy(); }).catch(console.error);
  });
  menus();
  return window;
}
function showAbout() {
  if (aboutWindow) return aboutWindow.focus();
  aboutWindow = opens("/about", { title: "About dawai", width: 460, height: 360, useContentSize: true, resizable: false, minimizable: false, maximizable: false, fullscreenable: false });
  aboutWindow.once("closed", () => { aboutWindow = undefined; });
}

/** The page's files by their names. Besides these, About and the licences, nothing can be asked for. */
const files = new Map(readdirSync(page, { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).map((f) => {
  const file = join(f.parentPath, f.name);
  return [file.slice(page.length), file];
}));

/** The Mac's own dialog, on the window. For a song it starts among the person's songs: see `opensIn`. For the rest it opens in Music
 *  the first time, and after that macOS itself opens it where the last one was, so that isn't kept here. If the window goes, so does
 *  the question. */
async function choose(what: PickFor, first: boolean): Promise<string | undefined> {
  const on = window;
  if (!on) return undefined;
  const words: Record<PickFor, string> = { browse: "Choose a folder with sounds or songs. dawai only changes its own songs there.", exports: "Choose a folder for your exports.", save_in: "Choose a folder for your songs.", song: "Choose a song. Its name ends in .dawai." };
  const from = what === "song" ? opensIn(song(), at.songs) : undefined;
  const set: Electron.OpenDialogOptions = { message: words[what], buttonLabel: what === "song" ? "Open" : "Choose", properties: what === "song" ? ["openFile", "openDirectory"] : what === "browse" ? ["openDirectory"] : ["openDirectory", "createDirectory"], ...(from ? { defaultPath: from } : first && { defaultPath: app.getPath("music") }) };
  // A song is a package, which the dialog counts as a file: see `claims`. A try claims none, and there it's a folder.
  if (what === "song") set.filters = [{ name: "dawai song", extensions: ["dawai"] }];
  let gone!: () => void;
  const closed = new Promise<undefined>((done) => { gone = () => done(undefined); });
  on.once("closed", gone);
  try {
    return await Promise.race([dialog.showOpenDialog(on, set).then(({ canceled, filePaths }) => (canceled ? undefined : filePaths[0])), closed]);
  } finally {
    on.off("closed", gone);
  }
}

async function answer(asked: Request): Promise<Response> {
  const { host, pathname } = new URL(asked.url), nothing = (status: number) => new Response(null, { status });
  if (host !== new URL(PAGE).host) return nothing(404);
  if (asked.method === "POST" && pathname === "/pick") {
    const { status, body } = await program.pick(await asked.text(), choose);
    return body ? Response.json(body, { status, headers: { "cache-control": "no-store" } }) : nothing(status);
  }
  if (asked.method === "POST") return nothing(pathname === "/first-song" || pathname === "/start" ? (await program.start(pathname === "/first-song") ? 204 : 409) : 404);
  if (pathname === "/where") {
    const { status, body } = program.where();
    return Response.json(body, { status, headers: { "cache-control": "no-store" } });
  }
  const html = (its: string) => new Response(its, { headers: { "content-type": "text/html; charset=utf-8" } });
  if (pathname === "/about") return html(about(readFileSync(join(here, "package.json"), "utf8")));
  if (TEXTS.some(({ address }) => address === pathname)) return html(licence(pathname, readFileSync(join(here, pathname), "utf8")));
  const file = files.get(pathname === "/" ? "/index.html" : pathname);
  return file ? net.fetch(pathToFileURL(file).href) : nothing(404);
}

/** The songs that were open last, as the page has them from dawai, for "Open Recent". The one that's open isn't among them.
 *  A window that's shut keeps the last list, since the music goes on. */
let recent: Recent[] = [];
interface Recent { name: string; song?: number; in?: string }
async function looksForRecent() {
  const to = window?.webContents;
  if (!to || to.isDestroyed() || to.isLoading()) return;
  const got = await (to.executeJavaScript("window.dawaiRecent?.() ?? null") as Promise<Recent[] | null>).catch(() => null);
  if (!got || JSON.stringify(got) === JSON.stringify(recent)) return;
  recent = got;
  menus();
}

/** Presses a key in the page and lets it go, as a person would: a key that stays down counts as a hand that's still there,
 *  and what's asked after another song opens would be dropped. False if the page does nothing with it. */
const press = (to: WebContents, key: string, shift = false) => to.executeJavaScript(`((at) => { const is = { key: ${JSON.stringify(key)}, metaKey: true, shiftKey: ${shift}, bubbles: true, cancelable: true }; const taken = !at.dispatchEvent(new KeyboardEvent("keydown", is)); (at.isConnected ? at : document.body).dispatchEvent(new KeyboardEvent("keyup", is)); return taken; })(document.activeElement ?? document.body)`) as Promise<boolean>;
/** Opens the page with all the keys. Not by pressing "?", which shuts it again and isn't heard while somebody types. */
const shortcuts = (to: WebContents) => to.executeJavaScript(`!window.dispatchEvent(new Event("dawai-shortcuts", { cancelable: true }))`) as Promise<boolean>;
/** Tells the page what was chosen here, where no key does it. False if the page does nothing with it. */
const tells = (what: string, detail?: unknown) => (to: WebContents) => to.executeJavaScript(`!window.dispatchEvent(new CustomEvent(${JSON.stringify(what)}, { cancelable: true, detail: ${JSON.stringify(detail ?? null)} }))`) as Promise<boolean>;
/** Master's devices, and back, as Shift M does. */
const master = tells("dawai-master");
/** The form for the song's new name. */
const rename = tells("dawai-rename");
/** The dialog for an export of the song. */
const exports = tells("dawai-export");
const types = (to: WebContents) => to.executeJavaScript(`!!document.activeElement?.matches("input, textarea, [contenteditable=true]")`) as Promise<boolean>;

/** In Edit. It's about the text while somebody types, and else about the song. The page hears the keys before the menu does, so a
 *  key only gets here if the page did nothing with it. */
function edits(label: string, key: string, text: (to: WebContents) => void, enabled = true): MenuItemConstructorOptions {
  const shift = key === "Shift+Z";
  return { label, accelerator: `Cmd+${key}`, enabled, click: async () => {
    const to = BrowserWindow.getFocusedWindow()?.webContents;
    if (!to) return;
    if (to !== window?.webContents || await types(to) || !await press(to, key.at(-1)!.toLowerCase(), shift)) text(to);
  } };
}
/** In File and Help, and for a song from Finder. A closed window comes back first, or nobody sees what they asked for. It
 *  listens once it has a song. `tries`: a tenth of a second apart. */
async function asks(ask: (to: WebContents) => Promise<boolean>, tries = 100) {
  const to = show().webContents;
  for (let left = tries; left > 0 && !to.isDestroyed(); left--) {
    if (!to.isLoading() && await ask(to).catch(() => false)) return;
    await new Promise((r) => setTimeout(r, 100));
  }
}
/** A song that was double-clicked in Finder, or dropped on the Dock's icon, until the page has it. Only the last one counts. */
let doubled: string | undefined;
/** Brings it to dawai, and the page opens it as one from "Open Recent". Each try brings it anew, since its number is only good
 *  until dawai stops. A minute: dawai may only just be starting. */
async function opensDoubled() {
  const path = doubled;
  if (path === undefined) return;
  await asks(async (to) => {
    if (doubled !== path) return true; // another one since
    const got = await program.brings(path);
    return !!got && tells("dawai-open", { name: basename(path, ".dawai"), ...got.body })(to);
  }, 600);
  if (doubled === path) doubled = undefined;
}
/** The song that's open, as dawai remembers it. */
function song(): string | undefined {
  try {
    return (JSON.parse(readFileSync(join(at.data, "last-song.json"), "utf8")) as { song?: string }).song;
  } catch {
    return undefined;
  }
}
function menus() {
  const there = !!window;
  Menu.setApplicationMenu(Menu.buildFromTemplate([
    { label: NAME, submenu: [{ label: "About dawai", click: showAbout }, { type: "separator" }, { role: "hide", label: "Hide dawai" }, { role: "hideOthers" }, { role: "unhide" }, { type: "separator" }, { role: "quit", label: "Quit dawai" }] },
    { label: "File", submenu: [
      { label: "New song…", accelerator: "Cmd+N", click: () => void asks((to) => press(to, "n")) },
      { label: "Open…", accelerator: "Cmd+O", click: () => void asks((to) => press(to, "o")) },
      { label: "Open Recent", enabled: recent.length > 0, submenu: recent.map((one) => ({
        // An "&" is a mark of its own in a menu's words.
        label: (one.in ? `${one.name} — ${one.in}` : one.name).replaceAll("&", "&&"), click: () => void asks(tells("dawai-recent", one)),
      })) },
      { type: "separator" },
      { label: "New version", accelerator: "Cmd+S", click: () => void asks((to) => press(to, "s")) },
      { label: "Save as…", accelerator: "Shift+Cmd+S", click: () => void asks((to) => press(to, "s", true)) },
      { label: "Rename…", click: () => void asks(rename) },
      { label: "Show in Finder", click: () => { const is = song(); if (is) shell.showItemInFolder(is); } },
      { label: "Export…", click: () => void asks(exports) },
    ] },
    { label: "Edit", submenu: [
      edits("Undo", "Z", (to) => to.undo(), there), edits("Redo", "Shift+Z", (to) => to.redo(), there),
      { type: "separator" },
      edits("Cut", "X", (to) => to.cut(), there), edits("Copy", "C", (to) => to.copy()), edits("Paste", "V", (to) => to.paste(), there), edits("Select All", "A", (to) => to.selectAll()),
    ] },
    // The page hears Shift M before the menu does, and a capital M that's typed is only that. So the key does nothing from here.
    { label: "View", submenu: [{ label: "Show Master", accelerator: "Shift+M", click: (_, __, event) => { if (!event.triggeredByAccelerator || !BrowserWindow.getFocusedWindow()) void asks(master); } }] },
    { label: "Window", submenu: [{ role: "minimize", label: "Minimise" }, { role: "close", label: "Close" }, { type: "separator" }, { label: NAME, click: () => { show(); } }] },
    { label: "Help", role: "help", submenu: [{ label: "Keyboard shortcuts", click: () => void asks(shortcuts) }] },
  ]));
}

/** The window, once it's really on the screen. */
async function shown(): Promise<BrowserWindow> {
  const w = show();
  for (let left = 50; left > 0 && !w.isDestroyed() && !w.isVisible(); left--) await new Promise((r) => setTimeout(r, 100));
  return w;
}
let saving = false;
/** What's typed and not saved goes with the window. So the page saves what it can first, and the person is asked about the
 *  rest, also when the page doesn't answer. False too while that's going on, so there's never a second question. */
async function mayGo(w: BrowserWindow, without: string): Promise<boolean> {
  const page = w.webContents;
  if (saving) return false;
  if (page.isLoading() || page.isCrashed()) return true; // nothing has been typed in it
  saving = true;
  try {
    const late = new Promise<boolean>((done) => setTimeout(done, 5_000, false));
    if (await Promise.race([page.executeJavaScript("window.dawaiLeaving?.() ?? true") as Promise<boolean>, late])) return true;
    const { response } = await dialog.showMessageBox(await shown(), { type: "warning", message: "What you typed in About isn’t saved.", buttons: [without, "Go back"], defaultId: 1, cancelId: 1 });
    return response === 0;
  } finally {
    saving = false;
  }
}

/** False if the person would rather not. The question is on the window: without one, macOS holds the whole app until it's
 *  answered, and nothing is heard of the saving. It goes by itself if saving works again meanwhile. */
async function quits(): Promise<boolean> {
  // The page first: it has to be there to save what was being typed.
  if (window && !(await mayGo(window, "Quit without it"))) return false;
  let why: string | undefined, knows = false, works: AbortController | undefined;
  const { there, close } = program.watchSaving((now) => { why = now; if (!now) works?.abort(); });
  try {
    await there;
    if (why) {
      const on = await shown();
      works = new AbortController();
      if (!why) works.abort(); // it worked while the window came
      const { response } = await dialog.showMessageBox(on, { type: "warning", message: "Quit without saving?", detail: "Your last changes couldn’t be saved. If you quit now, they’re gone.", buttons: ["Cancel", "Quit without saving"], defaultId: 0, cancelId: 0, signal: works.signal });
      knows = response === 1;
      if (!knows && why) return false;
    }
  } finally {
    close();
  }
  const lost = await program.stop();
  if (lost && !knows) await dialog.showMessageBox({ type: "error", message: program.stillRuns ? "dawai is still running." : "Your last changes couldn’t be saved.", detail: lost, buttons: ["OK"] });
  return true;
}

if (!app.requestSingleInstanceLock()) app.exit(); // the one that runs comes to the front
else {
  app.on("second-instance", show);
  app.on("activate", () => { if (app.isReady()) show(); }); // a click on it in the Dock
  app.on("window-all-closed", () => {}); // the music goes on
  // Every page stays where it is, whatever is dropped on it or pressed in it. Only About's own links open something.
  app.on("web-contents-created", (_, contents) => {
    contents.on("will-navigate", (e) => e.preventDefault());
    contents.setWindowOpenHandler(({ url }) => {
      const text = contents === aboutWindow?.webContents && TEXTS.find(({ address }) => url === PAGE + address);
      if (text) opens(text.address, { title: text.name, width: 760, height: 800 }).on("page-title-updated", (e) => e.preventDefault());
      return { action: "deny" };
    });
  });
  let quitting = false;
  // A song from Finder. It can come before the app is ready, when the double-click started it: then it waits for the window.
  app.on("open-file", (e, path) => {
    e.preventDefault();
    doubled = path;
    if (app.isReady() && !quitting) void opensDoubled();
  });
  app.on("before-quit", (e) => {
    e.preventDefault();
    if (quitting) return;
    quitting = true;
    // Whatever goes wrong here, such as a window that closes under the question, the next Cmd Q asks again.
    void quits().catch((e) => { console.error(e); return false; }).then((is) => { if (is) app.exit(); else quitting = false; });
  });
  void app.whenReady().then(() => {
    // The page may put text on the clipboard, and nothing else that a page has to ask for.
    const may = (what: string) => what === "clipboard-sanitized-write";
    session.defaultSession.setPermissionRequestHandler((_, what, say) => say(may(what)));
    session.defaultSession.setPermissionCheckHandler((_, what) => may(what));
    nativeTheme.themeSource = "dark"; // the bar above the page too
    protocol.handle("dawai", answer);
    void program.start();
    show();
    void opensDoubled();
  });
}
