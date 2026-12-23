// Tries the tempo, signature and key panel, the ruler's marks and the track menu, and runs the screen check. `node drafts/arranging/try-times.ts <folder>`
import { chromium } from "playwright";
import { problems } from "../../look/check-screen.ts";

const to = process.argv[2] ?? "/tmp", browser = await chromium.launch();
// The check doesn't know a panel is on top (#110), so "can't tell" and "partially obscured" are left out while one is open.
/** A page of its own for each part, so they can run side by side. */
async function part(ask: string, wide = 1440) {
  const page = await browser.newPage({ viewport: { width: wide, height: 900 } });
  page.on("pageerror", (e) => console.log("ERROR", e.stack?.slice(0, 400)));
  await page.goto(`http://localhost:5313/?still&state=picked&${ask}`);
  await page.locator(".times-words, .blank").first().waitFor();
  await page.waitForTimeout(400);
  const words = () => page.locator(".times-words").innerText().then((t) => t.replace(/\s+/g, " ")), shot = (name: string) => page.screenshot({ path: `${to}/times-${name}.png` }), press = async (name: string) => { await page.getByRole("button", { name, exact: true }).click(); await page.waitForTimeout(60); };
  const notice = async () => ((await page.locator(".notice").count()) ? page.locator(".notice").innerText().then((t) => t.replace(/\s+/g, " ")) : "no notice");
  return { page, words, shot, press, notice };
}
const check = async (ask: string, wide?: number) => { const { page, shot } = await part(ask, wide), p = (await problems(page)).filter((x) => !(ask.includes("times") && (x.startsWith("Can't tell") || x.includes("partially obscured")))); console.log(ask, wide ?? "", p.length ? [...new Set(p)].slice(0, 6) : "fine"); await shot(ask.replace(/\W+/g, "-") + (wide ?? "")); await page.close(); };

async function panel() {
  const { page, words, shot, press, notice } = await part("times");
  await page.getByLabel("Tempo", { exact: true }).fill("500");
  await page.waitForTimeout(60);
  await shot("too-fast");
  await page.getByLabel("Tempo", { exact: true }).fill("90");
  console.log("tempo 90:", await words());
  await press("Change the signature from bar 6 on");
  await page.getByLabel("Beats in a bar", { exact: true }).fill("3");
  await page.waitForTimeout(80);
  console.log("3/4 from bar 6:", await words(), "|", await notice());
  await shot("three-four");
  await press("Remove this signature change");
  console.log("removed:", await words(), "|", await notice());
  await page.getByLabel("Key", { exact: true }).selectOption("G");
  await page.getByLabel("Mode", { exact: true }).selectOption("dorian");
  console.log("key:", await words());
  await page.getByLabel("Key", { exact: true }).selectOption("No key");
  console.log("no key:", await words());
}
async function ruler() {
  const { page, shot, notice } = await part("state=usual"), strip = (await page.locator(".ruler-strip").boundingBox())!, bars = async () => page.locator(".ruler-strip").getAttribute("aria-valuemax");
  const v = 40, beat = strip.width / v, x = strip.x + (32 - 8) * beat + 8; // the picked state shows beats 8 to 48
  console.log("bars:", await bars());
  await page.mouse.click(x, strip.y + 50);
  await page.waitForTimeout(100);
  console.log("clicking 7/8 opens:", (await page.locator(".times-panel").innerText()).replace(/\s+/g, " ").slice(0, 110));
  await shot("from-the-ruler");
  await page.keyboard.press("Escape");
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
await Promise.all([(async () => { await check("times"); await check("state=usual&at=70&times"); })(), (async () => { await check("nokey&times"); await check("x", 1200); })(), panel(), trackKeys(), Promise.all([ruler(), tracks()])]);
await browser.close();
