// Builds the gallery, serves it on a free port and opens it in a browser. For the checks and the pictures.
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, afterEach, before, type TestContext } from "node:test";
import { fileURLToPath } from "node:url";
import { chromium, type Page } from "playwright";

/** Waits until the page has finished updating, however slow the computer is. Use it between doing something and looking,
 *  above all to see that something did *not* change. Never wait a fixed time: on a busy computer it's too short. */
export const settled = (page: Page) => page.evaluate(() => (window as unknown as { settled: () => Promise<void> }).settled());

/** Serves a built gallery on a free port. A browser window keeps its files for the next page, and with them its code made ready to
 *  run: without that, opening a page takes a third more work. */
export const serve = async (outDir: string) => (await import("vite")).preview({
  configFile: fileURLToPath(new URL("./vite.config.ts", import.meta.url)), logLevel: "error", build: { outDir },
  preview: { port: 5311, strictPort: false, headers: { "Cache-Control": "max-age=86400, immutable" } },
});

const SIZE = { width: 1440, height: 900 };

export async function openGallery() {
  const configFile = fileURLToPath(new URL("./vite.config.ts", import.meta.url));
  // checks/full/look builds it once for all its tests, and says where. Without that, it's built in a folder of its own, so
  // several tests can run at once.
  // gallery/run.ts also serves it once for them all, at DAWAI_GALLERY_AT: Vite and a server in every file cost a quarter of
  // what it takes to start one.
  const at = process.env.DAWAI_GALLERY_AT, built = process.env.DAWAI_GALLERY, outDir = built ?? mkdtempSync(join(tmpdir(), "dawai-gallery-"));
  if (!at && !built) await (await import("vite")).build({ configFile, logLevel: "error", build: { outDir } });
  // The browser first: if it can't open, a server already running would keep the test from ever ending.
  const browser = await chromium.launch({ args: ["--font-render-hinting=none"] });
  const server = at ? undefined : await serve(outDir).catch(async (e) => {
    await browser.close();
    throw e;
  });
  const url = at ?? server!.resolvedUrls!.local[0]!;
  /** Every window that's open, with whatever goes wrong in it, and the ones that are free for the next page. */
  const windows = new Map<Page, { faults: string[] }>(), free: Page[] = [], own = new Set<Page>();

  async function newWindow() {
    const page = await (await browser.newContext({ viewport: SIZE, reducedMotion: "reduce" })).newPage(), seen = { faults: [] as string[] };
    page.on("pageerror", (e) => seen.faults.push(e.message));
    page.on("console", (m) => m.type() === "error" && seen.faults.push(m.text()));
    page.on("close", () => windows.delete(page));
    await page.addInitScript(() => {
      // Idle means nothing else is waiting to run. Twice, as drawing one thing can lead to measuring and drawing another.
      const idle = () => new Promise<void>((done) => requestAnimationFrame(() => requestIdleCallback(() => done(), { timeout: 5000 })));
      Object.assign(window, { settled: async () => { await document.fonts.ready; await idle(); await idle(); } });
    });
    windows.set(page, seen);
    return page;
  }

  async function show(page: Page, ask: string) {
    const faults: string[] = [];
    windows.get(page)!.faults = faults;
    await page.goto(`${url}?still&${ask}`);
    await page.locator("main").waitFor();
    await settled(page);
    return { page, faults };
  }

  /** Empties a page and keeps its window for the next: opening a new one takes three times the work. A page that's left
   *  open goes on drawing 60 times a second, and slows down all that follow. A window of its own is closed. */
  async function done(page: Page) {
    if (own.has(page)) return page.context().close();
    await page.evaluate(() => { localStorage.clear(); sessionStorage.clear(); });
    await page.goto("about:blank");
    // As in a new window: no key or button held, the pointer nowhere on it, and its usual size and patience.
    for (const key of ["Shift", "Alt", "Meta", "Control"]) await page.keyboard.up(key);
    await page.mouse.up();
    await page.mouse.move(-1, -1);
    await page.setViewportSize(SIZE);
    page.setDefaultTimeout(30_000);
    free.push(page);
  }

  return {
    url,
    browser,
    /** A page showing what's asked for, once it has finished drawing. `faults` is whatever goes wrong in it. */
    open: async (ask: string) => {
      let page = free.pop();
      if (!page) {
        page = await newWindow();
        // These stay in a window, so the next page would have them too.
        const no = () => { throw new Error("This changes the window for good. Open the page with `own`."); };
        Object.assign(page, { addInitScript: no, emulateMedia: no, route: no, exposeFunction: no });
        Object.assign(page.clock, { install: no, setFixedTime: no, setSystemTime: no, pauseAt: no, resume: no, runFor: no, fastForward: no });
      }
      return show(page, ask);
    },
    /** The same in a window of its own, for a test that changes the window, such as its clock. `first` is done to it
     *  before the page is there. */
    own: async (ask: string, first?: (page: Page) => Promise<void>) => {
      const page = await newWindow();
      own.add(page);
      await first?.(page);
      return show(page, ask);
    },
    done,
    /** Gives back every page that's open. After a test that failed, `whole` closes their windows: who knows what it left. */
    donePages: async (whole = false) => {
      const open = [...windows.keys()].filter((p) => !free.includes(p));
      await Promise.all(open.map((p) => (whole ? p.context().close() : done(p))));
    },
    close: async () => {
      await browser.close();
      await server?.close();
      if (!at && !built) rmSync(outDir, { recursive: true });
    },
  };
}

/** The gallery for one test file. When a test ends, passed or not, its pages are done with. Tests inside a test that run
 *  side by side call `done` themselves. */
export function theGallery() {
  let gallery: Awaited<ReturnType<typeof openGallery>>, failed = false;
  before(async () => { gallery = await openGallery(); });
  // It also runs after each test inside a test, while others beside it may still be busy with their pages.
  afterEach(async (t) => {
    const { name, fullName, passed } = t as TestContext & { passed: boolean }; // Node's types don't have `passed` yet
    failed ||= !passed; // when a test inside a test fails, the outer one can still have `passed`
    if (fullName !== name) return;
    await gallery.donePages(failed);
    failed = false;
  });
  after(() => gallery.close());
  type Gallery = typeof gallery;
  return {
    open: (...a: Parameters<Gallery["open"]>) => gallery.open(...a),
    own: (...a: Parameters<Gallery["own"]>) => gallery.own(...a),
    done: (page: Page) => gallery.done(page),
  };
}
