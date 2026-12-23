// Builds the gallery, serves it on a free port and opens it in a browser. For the checks and the pictures.
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium, type Page } from "playwright";
import { build, preview } from "vite";

/** Waits until the page has finished updating, however slow the computer is. Use it between doing something and looking,
 *  above all to see that something did *not* change. Never wait a fixed time: on a busy computer it's too short. */
export const settled = (page: Page) => page.evaluate(() => (window as unknown as { settled: () => Promise<void> }).settled());

export async function openGallery() {
  const configFile = fileURLToPath(new URL("./vite.config.ts", import.meta.url));
  // A folder of its own, so several tests can run at once.
  const outDir = mkdtempSync(join(tmpdir(), "dawai-gallery-"));
  await build({ configFile, logLevel: "error", build: { outDir } });
  // The browser first: if it can't open, a server already running would keep the test from ever ending.
  const browser = await chromium.launch({ args: ["--font-render-hinting=none"] });
  const server = await preview({ configFile, logLevel: "error", preview: { port: 5311, strictPort: false }, build: { outDir } }).catch(async (e) => {
    await browser.close();
    throw e;
  });
  return {
    url: server.resolvedUrls!.local[0]!,
    browser,
    /** A page of its own, showing what's asked for, once it has finished drawing. `faults` is whatever goes wrong in it. */
    open: async (ask: string) => {
      const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage(), faults: string[] = [];
      page.on("pageerror", (e) => faults.push(e.message));
      page.on("console", (m) => m.type() === "error" && faults.push(m.text()));
      await page.addInitScript(() => {
        // Idle means nothing else is waiting to run. Twice, as drawing one thing can lead to measuring and drawing another.
        const idle = () => new Promise<void>((done) => requestAnimationFrame(() => requestIdleCallback(() => done(), { timeout: 5000 })));
        Object.assign(window, { settled: async () => { await document.fonts.ready; await idle(); await idle(); } });
      });
      await page.goto(`${server.resolvedUrls!.local[0]!}?still&${ask}`);
      await page.locator("main").waitFor();
      await settled(page);
      return { page, faults };
    },
    /** Closes every page. One that's left open goes on drawing 60 times a second, and slows down all that follow. */
    closePages: async () => { await Promise.all(browser.contexts().map((c) => c.close())); },
    close: async () => {
      await browser.close();
      await server.close();
      rmSync(outDir, { recursive: true });
    },
  };
}
