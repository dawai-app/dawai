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
    close: async () => {
      await browser.close();
      await server.close();
      rmSync(outDir, { recursive: true });
    },
  };
}
