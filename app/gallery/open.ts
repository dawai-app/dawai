// Builds the gallery, serves it on a free port and opens it in a browser. For the checks and the pictures.
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { build, preview } from "vite";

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
    /** A page of its own, showing what's asked for. `faults` is whatever goes wrong in it. */
    open: async (ask: string) => {
      const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage(), faults: string[] = [];
      page.setDefaultTimeout(15000); // only a failure waits this long. The Mac may be busy with other builds.
      page.on("pageerror", (e) => faults.push(e.message));
      page.on("console", (m) => m.type() === "error" && faults.push(m.text()));
      await page.goto(`${server.resolvedUrls!.local[0]!}?still&${ask}`);
      await page.locator("main").waitFor();
      return { page, faults };
    },
    close: async () => {
      await browser.close();
      await server.close();
      rmSync(outDir, { recursive: true });
    },
  };
}
