// Builds the gallery, serves it on a free port and opens it in a browser. For the checks and the pictures.
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { build, preview } from "vite";

export async function openGallery() {
  const configFile = fileURLToPath(new URL("./vite.config.ts", import.meta.url));
  await build({ configFile, logLevel: "error" });
  const server = await preview({ configFile, logLevel: "error", preview: { port: 5311 } });
  const browser = await chromium.launch({ args: ["--font-render-hinting=none"] });
  return {
    url: server.resolvedUrls!.local[0]!,
    browser,
    close: async () => {
      await browser.close();
      await server.close();
    },
  };
}
