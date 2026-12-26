// dawai as an app: it starts our program, shows the window, and stops the program when it's quit. Closing the window doesn't.
// Before either, the page saves what was still being typed.
// Everything else is in the page and in the program, so this stays thin.
import { app, BrowserWindow, dialog, Menu, nativeTheme, net, protocol, session } from "electron";
import { mkdirSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { NAME, PAGE, places, PROGRAM, readStart, START } from "./ours.ts";
import { Program } from "./program.ts";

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
let window: BrowserWindow | undefined;

function show() {
  if (window) {
    if (window.isMinimized()) window.restore();
    return window.focus();
  }
  // The page can't be drawn narrower: see views.css. The colour is the page's own, or it flashes white.
  const w = (window = new BrowserWindow({ width: 1440, height: 900, minWidth: 1080, minHeight: 600, title: NAME, backgroundColor: "#142421", show: false, webPreferences: { contextIsolation: true, sandbox: true, nodeIntegration: false } }));
  w.once("ready-to-show", () => w.show());
  w.once("closed", () => { window = undefined; });
  let asking = false;
  w.on("close", (e) => {
    e.preventDefault();
    if (asking) return;
    asking = true;
    void mayGo(w, "Close without it").then((go) => { asking = false; if (go) w.destroy(); });
  });
  // The page stays the page, whatever is dropped on it or pressed in it.
  w.webContents.on("will-navigate", (e) => e.preventDefault());
  w.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  void w.loadURL(`${PAGE}/`);
}

/** What's typed and not saved goes with the window. So the page saves what it can first, and the person is asked about the
 *  rest. A page that doesn't answer has nothing left to give. */
async function mayGo(w: BrowserWindow, without: string): Promise<boolean> {
  const late = new Promise<boolean>((done) => setTimeout(done, 5_000, true));
  const page = w.webContents.executeJavaScript("window.dawaiLeaving?.() ?? true") as Promise<boolean>;
  if (await Promise.race([page, late]).catch(() => true)) return true;
  show();
  const { response } = await dialog.showMessageBox(w, { type: "warning", message: "What you typed in About isn’t saved.", buttons: [without, "Go back"], defaultId: 1, cancelId: 1 });
  return response === 0;
}

/** The page's files by their names. Nothing else can be asked for. */
const files = new Map(readdirSync(page, { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).map((f) => {
  const file = join(f.parentPath, f.name);
  return [file.slice(page.length), file];
}));

async function answer(asked: Request): Promise<Response> {
  const { host, pathname } = new URL(asked.url), nothing = (status: number) => new Response(null, { status });
  if (host !== new URL(PAGE).host) return nothing(404);
  if (asked.method === "POST") return nothing(pathname === "/first-song" ? (await program.start(true) ? 204 : 409) : 404);
  if (pathname === "/where") {
    const { status, body } = program.where();
    return Response.json(body, { status, headers: { "cache-control": "no-store" } });
  }
  const file = files.get(pathname === "/" ? "/index.html" : pathname);
  return file ? net.fetch(pathToFileURL(file).href) : nothing(404);
}

if (!app.requestSingleInstanceLock()) app.exit(); // the one that runs comes to the front
else {
  app.on("second-instance", show);
  app.on("activate", () => { if (app.isReady()) show(); }); // a click on it in the Dock
  app.on("window-all-closed", () => {}); // the music goes on
  let quits = false;
  app.on("before-quit", (e) => {
    e.preventDefault();
    if (quits) return;
    quits = true;
    void (async () => {
      if (window && !(await mayGo(window, "Quit without it"))) { quits = false; return; }
      const ended = await program.stop();
      if (ended && ended.code !== 0) await dialog.showMessageBox({ type: "error", message: "Your last changes couldn’t be saved.", detail: ended.said });
      app.exit();
    })();
  });
  void app.whenReady().then(() => {
    // Without Edit in the menu, Cmd C and Cmd V don't work on a Mac. The page hears a key before the menu does.
    Menu.setApplicationMenu(Menu.buildFromTemplate([
      { role: "appMenu" },
      { label: "Edit", submenu: [{ role: "cut" }, { role: "copy" }, { role: "paste" }, { role: "selectAll" }] },
      { role: "windowMenu" },
    ]));
    // The page may put text on the clipboard, and nothing else that a page has to ask for.
    const may = (what: string) => what === "clipboard-sanitized-write";
    session.defaultSession.setPermissionRequestHandler((_, what, say) => say(may(what)));
    session.defaultSession.setPermissionCheckHandler((_, what) => may(what));
    nativeTheme.themeSource = "dark"; // the bar above the page too
    protocol.handle("dawai", answer);
    void program.start();
    show();
  });
}
