// Looks at every state: `node drafts/mixing/pictures.ts <folder>` in app/. Prints what's wrong, and saves a picture of each.
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { createServer } from "vite";
import { problems } from "../../look/check-screen.ts";
import { STATES } from "./state.ts";

const folder = process.argv[2] ?? "/tmp/mixing";
const server = await createServer({ configFile: fileURLToPath(new URL("./vite.config.ts", import.meta.url)), logLevel: "error" });
await server.listen();
const browser = await chromium.launch(), open: Record<string, string> = { loop: "Bass", deleted: "Bass", nowhere: "Dust", mixer: "Chords", early: "Perc", moved: "Bass", full: "Pad" };
const left = Object.keys(STATES);

async function look() {
  const page = await browser.newPage({ viewport: { width: 1316, height: 900 }, reducedMotion: "reduce" });
  page.on("pageerror", (e) => console.log("ERROR", e.message));
  for (let state = left.shift(); state; state = left.shift()) {
    await page.goto(`http://localhost:5320/?state=${state}`);
    await page.waitForTimeout(250);
    await page.screenshot({ path: `${folder}/${state}.png` });
    console.log(state, await problems(page));
    if (state === "early" || state === "moved" || state === "held") {
      await page.getByRole("slider", { name: state === "held" ? "Lead level" : "Perc level" }).first().focus();
      await page.screenshot({ path: `${folder}/${state}-value.png` });
    }
    if (!open[state]) continue;
    await page.locator(".column", { has: page.locator("b.track-name", { hasText: new RegExp(`^${open[state]}$`) }) }).locator("button[popovertarget]").first().click();
    if (state === "mixer" || state === "full") await page.locator(".popover:popover-open button[popovertarget]").click();
    await page.waitForTimeout(100);
    await page.screenshot({ path: `${folder}/${state}-open.png` });
    if (state !== "loop") continue;
    await page.locator(".popover:popover-open button[popovertarget]").click(); // Kick is greyed, and says why
    await page.waitForTimeout(100);
    await page.screenshot({ path: `${folder}/loop-menu.png` });
  }
}
await Promise.all([look(), look(), look(), look()]);
await browser.close();
await server.close();
