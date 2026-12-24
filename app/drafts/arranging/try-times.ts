// Tries the ruler's marks and the track menu, and runs the screen check. `node drafts/arranging/try-times.ts <folder>`
import { chromium } from "playwright";
import { problems } from "../../look/check-screen.ts";

const to = process.argv[2] ?? "/tmp", browser = await chromium.launch();
/** A page of its own for each part, so they can run side by side. */
async function part(ask: string, wide = 1440) {
  const page = await browser.newPage({ viewport: { width: wide, height: 900 } });
  page.on("pageerror", (e) => console.log("ERROR", e.stack?.slice(0, 400)));
  await page.goto(`http://localhost:5313/?still&state=picked&${ask}`);
  await page.locator(".facts, .blank").first().waitFor();
  await page.waitForTimeout(400);
  const words = () => page.locator(".facts").innerText().then((t) => t.replace(/\s+/g, " ")), shot = (name: string) => page.screenshot({ path: `${to}/times-${name}.png` }), press = async (name: string) => { await page.getByRole("button", { name, exact: true }).click(); await page.waitForTimeout(60); };
  const notice = async () => ((await page.locator(".notice").count()) ? page.locator(".notice").innerText().then((t) => t.replace(/\s+/g, " ")) : "no notice");
  return { page, words, shot, press, notice };
}
const check = async (ask: string, wide?: number) => { const { page, shot } = await part(ask, wide), p = await problems(page); console.log(ask, wide ?? "", p.length ? [...new Set(p)].slice(0, 6) : "fine"); await shot(ask.replace(/\W+/g, "-") + (wide ?? "")); await page.close(); };

async function ruler() {
  const { page, shot, notice } = await part("state=usual"), strip = (await page.locator(".ruler-strip").boundingBox())!, bars = async () => page.locator(".ruler-strip").getAttribute("aria-valuemax");
  const v = 40, beat = strip.width / v, x = strip.x + (32 - 8) * beat + 8; // the picked state shows beats 8 to 48
  console.log("bars:", await bars());
  await page.mouse.move(x, strip.y + 50); await page.mouse.down(); await page.mouse.move(x - 8 * beat, strip.y + 50, { steps: 6 }); await shot("dragging"); await page.mouse.up();
  await page.waitForTimeout(80);
  console.log("dragged two bars earlier, bars:", await bars(), "|", await notice());
  await shot("dragged");
}
async function tracks() {
  const { page, shot, press, notice } = await part("x"), names = async () => (await page.locator(".track-name").allInnerTexts()).join(", ");
  await page.locator(".song-track").nth(2).hover();
  await page.getByRole("button", { name: "Bass menu" }).click();
  await page.waitForTimeout(80);
  await shot("track-menu");
  await page.getByRole("menuitem", { name: /^Duplicate/ }).click();
  console.log("duplicated:", await names());
  const a = (await page.locator(".track-name").nth(0).boundingBox())!, d = (await page.locator(".song-track").nth(4).boundingBox())!;
  await page.mouse.move(a.x + 30, a.y + 10); await page.mouse.down(); await page.mouse.move(a.x + 30, d.y + d.height - 10, { steps: 6 }); await shot("reordering"); await page.mouse.up();
  await page.waitForTimeout(60);
  console.log("Kick dragged below Chords:", await names());
  await page.locator(".track-name", { hasText: "Kick" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: /^Delete/ }).click();
  await page.waitForTimeout(60);
  console.log("deleted:", await names(), "|", await notice());
  await shot("deleted");
  await press("Undo");
  console.log("undone:", await names());
  await press("Add a track");
  await shot("added");
  await page.keyboard.type("Pads"); await page.keyboard.press("Enter");
  await page.waitForTimeout(60);
  console.log("added and named:", await names());
}
async function trackKeys() {
  const { page, notice } = await part("x"), names = async () => (await page.locator(".track-name").allInnerTexts()).join(", "), key = async (k: string) => { await page.keyboard.press(k); await page.waitForTimeout(60); };
  await page.locator(".track-name", { hasText: "Bass" }).focus();
  await key("Alt+ArrowUp"); await key("Alt+ArrowUp");
  console.log("Option+Up twice on Bass:", await names());
  await key("Alt+ArrowDown");
  console.log("Option+Down:", await names());
  await key("Meta+d");
  console.log("Cmd+D:", await names());
  await key("Meta+Enter");
  console.log("Cmd+Enter opens a menu with", await page.getByRole("menuitem").count(), "items");
  await key("Escape");
  await page.locator(".track-name", { hasText: /^Bass$/ }).focus();
  await key("Meta+t"); await page.keyboard.type("Pads"); await key("Enter");
  console.log("Cmd+T on Bass:", await names());
  await page.locator(".track-name", { hasText: "Pads" }).focus();
  await key("Meta+r"); await page.keyboard.type("Air"); await key("Enter");
  console.log("Cmd+R:", await names());
  await page.locator(".track-name", { hasText: "Air" }).focus();
  await key("Delete");
  console.log("Delete:", await names(), "|", await notice());
  await page.getByRole("button", { name: "Stop agents" }).focus();
  await key("Meta+t"); await page.keyboard.type("Last"); await key("Enter");
  console.log("Cmd+T from the top bar:", await names());
}
await Promise.all([check("x", 1200), trackKeys(), Promise.all([ruler(), tracks()])]);
await browser.close();
