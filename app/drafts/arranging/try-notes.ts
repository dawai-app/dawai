// Tries the note editor by mouse and keyboard, and runs the screen check on it. `node drafts/arranging/try-notes.ts <folder>`
import { chromium } from "playwright";
import { problems } from "../../look/check-screen.ts";

const to = process.argv[2] ?? "/tmp", browser = await chromium.launch(), page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
page.setDefaultTimeout(5000); page.setDefaultNavigationTimeout(30000);
page.on("pageerror", (e) => console.log("ERROR", e.stack?.slice(0, 400)));
const open = async (ask: string) => { await page.goto(`http://localhost:5313/?still&state=picked&${ask}`); await page.waitForTimeout(500); };
const lane = page.locator(".lane.notes.edit"), shot = (name: string) => page.screenshot({ path: `${to}/note-${name}.png` });
const count = async () => (await lane.getAttribute("aria-label"))!.split(".")[0], says = () => lane.locator(".spoken").textContent();
const press = async (...keys: string[]) => { for (const k of keys) await page.keyboard.press(k); await page.waitForTimeout(40); };

for (const ask of ["open=bass&notes", "open=kick", "open=bass&agent=waiting", "open=kick&agent=waiting", "open=hats&agent=waiting", "open=chords&agent=waiting", "open=lead&agent=waiting", "open=dust&agent=waiting", "open=bass&agent=landed", "open=kick&panel=Swing", "open=bass&panel=Transpose", "view=Clips&open=bass&panel=Swing", "view=Clips&open=bass", "view=Clips&open=kick"]) {
  await open(ask);
  const p = await problems(page);
  console.log(ask, p.length ? [...new Set(p)].slice(0, 5) : "fine");
}
await open("open=bass");
const b = (await lane.boundingBox())!, beat = (b.width - 34) / 16, at = (n: number) => b.x + 34 + n * beat;
console.log("start:", await count());
await page.mouse.click(at(1.05), b.y + 60);
console.log("click adds:", await count());
await press("Escape");
await page.mouse.dblclick(at(1.05), b.y + 60);
console.log("double-click removes:", await count());
await page.mouse.move(at(9.05), b.y + 100); await page.mouse.down(); await page.mouse.move(at(10.6), b.y + 100, { steps: 6 }); await page.mouse.up();
await shot("stretched");
await lane.focus();
await press("Escape", "ArrowRight", "ArrowRight", "ArrowUp", "Enter");
console.log("place:", await says(), "|", await count());
await press("Meta+ArrowUp", "Meta+ArrowUp", "Alt+ArrowUp", "Alt+Shift+ArrowRight");
console.log("louder, up one:", await says());
await shot("keys");
await press("Delete");
console.log("deleted:", await count());
await page.getByLabel("Loop", { exact: true }).fill("1");
await page.waitForTimeout(60);
await shot("loop-1");
await open("open=kick");
const k = (await lane.boundingBox())!, kb = (k.width - 60) / 16;
await page.mouse.move(k.x + 60 + 0.6 * kb, k.y + 66); await page.mouse.down(); await page.mouse.move(k.x + 60 + 1.9 * kb, k.y + 66, { steps: 8 }); await page.mouse.up();
console.log("painted hits:", await count());
await page.getByRole("button", { name: "Swing", exact: true }).click();
await page.keyboard.press("End");
await page.waitForTimeout(60);
await shot("swung");
await press("Escape");
await shot("unswung");
await open("open=bass&agent=waiting");
const a = (await lane.boundingBox())!, ab = (a.width - 34) / 16;
await page.mouse.move(a.x + 34 + 6.2 * ab, a.y + 103); await page.mouse.down(); await page.mouse.move(a.x + 34 + 7.2 * ab, a.y + 80, { steps: 6 }); await page.mouse.up();
await page.waitForTimeout(80);
await shot("forward");
// Snap: two notes that land on one place. Then Reverse, and Snap with the grid off.
await open("open=bass");
await page.getByRole("button", { name: /^Grid/ }).click(); await page.getByRole("menuitemcheckbox", { name: "1 bar", exact: true }).click();
const snap = page.getByRole("button", { name: "Snap to grid" }), told = async () => ((await page.locator(".notice").count()) ? page.locator(".notice").innerText().then((x) => x.replace(/\s+/g, " ")) : "no notice");
await snap.click(); await page.waitForTimeout(80);
console.log("snapped to 1 bar:", await count(), "|", await told());
await shot("snapped");
await page.getByRole("button", { name: "Undo" }).click();
console.log("undone:", await count(), "|", await told());
await page.getByRole("button", { name: "Reverse" }).click();
console.log("reversed:", await count(), "|", await told());
await page.getByRole("button", { name: /^Grid/ }).click(); await page.getByRole("menuitemcheckbox", { name: "Off", exact: true }).click();
console.log("grid off, Snap is", (await snap.isDisabled()) ? "switched off" : "ON");
// Escape in a panel or a menu puts the notes back and closes only that.
await open("open=bass");
const places = () => page.evaluate(() => document.querySelectorAll(".song-track.open").length);
const notes = async () => { await page.mouse.move(5, 890); await page.waitForTimeout(80); return (await lane.screenshot()).toString("base64"); }, straight = await notes();
await page.getByRole("button", { name: "Swing", exact: true }).click();
await page.waitForFunction(() => document.activeElement?.closest(":popover-open"));
await press("End");
const at70 = await page.locator(".popover:popover-open").innerText(), moved = (await notes()) !== straight;
await press("Escape");
await lane.evaluate((e) => (document.activeElement as HTMLElement | null)?.blur() ?? e);
console.log("Swing at", at70.match(/\d+ %/)?.[0], moved ? "moved the notes" : "MOVED NOTHING", "| Escape", (await notes()) === straight ? "put them back" : "LEFT THEM", "| tracks open", await places());
await shot("escaped");
await page.getByRole("button", { name: "Swing", exact: true }).click(); await press("Escape");
console.log("Escape with nothing changed: tracks open", await places());
await page.getByRole("button", { name: "Add lane" }).or(page.getByText("Add lane")).first().click(); await press("Escape");
console.log("Escape in the lane menu: tracks open", await places());
await lane.focus(); await press("Escape", "Escape");
console.log("Escape in the notes: tracks open", await places());
// A short clip on the same track.
await page.goto("http://localhost:5313/?still&state=usual&open=bass&agent=waiting"); await page.waitForTimeout(400);
const t = (await page.locator('[data-lane="bass"]').boundingBox())!, end = Number(await page.locator(".ruler-strip").getAttribute("aria-valuemax"));
await page.getByRole("button", { name: "Whole song" }).click().catch(() => {});
for (const part of [0.3, 0.35, 0.4]) { await page.mouse.click(t.x + t.width * part, t.y + 30); await page.waitForTimeout(80); }
console.log("the short clip, waiting:", await count(), "| bars", end, "|", await page.locator(".agent-row").innerText().then((x) => x.replace(/\s+/g, " ")));
await shot("short-waiting");
await browser.close();
