// Tries the mock-up by hand and keyboard, and runs the screen check on it. `node drafts/arranging/try.ts <folder>`
import { chromium } from "playwright";
import { problems } from "../../look/check-screen.ts";

const to = process.argv[2] ?? "/tmp", browser = await chromium.launch(), page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
page.on("pageerror", (e) => console.log("ERROR", e.stack?.slice(0, 300)));
const open = async (state: string) => { await page.goto(`http://localhost:5313/?still&state=${state}`); await page.waitForTimeout(500); };
const lane = (id: string) => page.locator(`[data-lane=${id}]`), shot = (name: string) => page.screenshot({ path: `${to}/try-${name}.png` });
const box = async (id: string) => (await lane(id).boundingBox())!;

for (const state of ["usual", "picked", "drag", "waiting", "full", "empty"]) { await open(state); const p = await problems(page); console.log(state, p.length ? [...new Set(p)].slice(0, 6) : "fine"); }

await open("picked"); // 40 beats in view, from beat 8
let b = await box("bass"), beat = b.width / 40;
const names = async (id: string) => (await lane(id).getAttribute("aria-label"))!;
const drag = async (x: number, y: number, x2: number, y2: number, during?: string) => { await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.move(x2, y2, { steps: 8 }); if (during) await shot(during); await page.mouse.up(); await page.waitForTimeout(80); };
const lead = await box("lead");
await drag(lead.x + 12 * beat, lead.y + 30, b.x + 8 * beat, b.y + 30, "dragging");
console.log("dropped in the middle:", await names("bass"));
await shot("dropped");
await page.keyboard.press("Meta+z");
await page.locator(".lanes").focus();
await page.keyboard.press("Meta+z");
console.log("after undo:", await names("bass"), "|", await names("lead"));
b = await box("bass");
await drag(b.x + 24 * beat - 3, b.y + 30, b.x + 14 * beat, b.y + 30); // its end
await shot("trimmed");
await page.mouse.click(b.x + 5 * beat, b.y + 30, { button: "right" });
await page.waitForTimeout(100);
await shot("menu");
console.log("menu:", await problems(page));
await page.keyboard.press("Escape");
await open("picked");
await page.locator(".lanes").focus();
for (const k of ["ArrowRight", "ArrowRight", "ArrowDown", "ArrowDown", "ArrowRight"]) await page.keyboard.press(k);
await shot("place");
await page.keyboard.press("Meta+e");
console.log("split by keyboard:", await names("bass"));
await page.keyboard.press("Alt+ArrowDown");
await shot("moved-by-keys");
console.log("moved by keyboard:", await names("bass"), "|", await names("chords"));
await page.keyboard.press("Delete");
await page.waitForTimeout(80);
await shot("deleted");
await browser.close();
