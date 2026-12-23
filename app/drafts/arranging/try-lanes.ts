// Tries the automation lanes and the fills by mouse and keyboard, and runs the screen check on them. `node drafts/arranging/try-lanes.ts <folder>`
import { chromium } from "playwright";
import { problems } from "../../look/check-screen.ts";

const to = process.argv[2] ?? "/tmp", browser = await chromium.launch(), page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
page.on("pageerror", (e) => console.log("ERROR", e.stack?.slice(0, 400)));
const open = async (ask: string) => { await page.goto(`http://localhost:5313/?still&state=picked&${ask}`); await page.waitForTimeout(500); };
const auto = page.locator(".lane.auto").first(), fills = page.locator(".fills-edit"), shot = (name: string) => page.screenshot({ path: `${to}/lane-${name}.png` });
const count = async (l = auto) => (await l.getAttribute("aria-label"))!.split(".")[0], says = (l = auto) => l.locator(".spoken").textContent();
const press = async (...keys: string[]) => { for (const k of keys) await page.keyboard.press(k); await page.waitForTimeout(40); };
const drag = async (x: number, y: number, x2: number, y2: number) => { await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.move(x2, y2, { steps: 8 }); await page.mouse.up(); await page.waitForTimeout(40); };

// The states don't depend on each other, so four pages share them.
const asks = ["usual", "clip", "held", "recording", "recorded", "ramp", "player", "waiting", "empty"].map((s) => `open=bass&auto=${s}`).concat("view=Clips&open=bass&tab=Automation&auto=clip", "view=Clips&open=bass&tab=Fills");
await Promise.all([0, 1, 2, 3].map(async () => {
  const own = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  for (let ask = asks.shift(); ask; ask = asks.shift()) {
    await own.goto(`http://localhost:5313/?still&state=picked&${ask}`);
    await own.locator(".lane.edit").first().waitFor();
    await own.waitForTimeout(200);
    const p = await problems(own);
    console.log(ask, p.length ? [...new Set(p)].slice(0, 5) : "fine");
    await own.screenshot({ path: `${to}/lane-${ask.split("=").slice(-2).join("-").replace("&", "-")}.png` });
  }
}));
await open("open=bass&auto=usual");
let b = (await auto.boundingBox())!, beat = b.width / 16;
const at = (n: number) => b.x + (n - 8) * beat, y = (v: number) => b.y + 22 + (1 - v) * (b.height - 28);
console.log("start:", await count());
await drag(at(20), y(0.61), at(18), y(0.2));
console.log("the upright, dragged to beat 19:", await says(), "|", await count());
await shot("jump-moved");
await drag(at(18), y(0.8), at(18), y(0.95));
console.log("its upper end, dragged up:", await says());
await drag(at(18), y(0.42), at(19), y(0.42));
console.log("its lower end, dragged a beat on:", await says(), "|", await count());
await shot("jump-end");
await page.mouse.click(at(12), y(0.7));
console.log("click adds:", await says(), "|", await count());
await drag(at(12), y(0.7), at(16), y(0.9));
console.log("dropped on another's place, makes a jump:", await says(), "|", await count());
await auto.focus();
await press("Enter");
await page.getByLabel("Value", { exact: true }).fill("2 kHz");
await press("Enter");
console.log("typed 2 kHz:", await says());
await press("Alt+ArrowUp", "Alt+ArrowRight");
console.log("up and right by keys:", await says());
await press("Delete");
console.log("deleted:", await count());
await press("Meta+z");
console.log("undone:", await count());
await page.keyboard.down("Alt"); await drag(at(9), y(0.1), at(13), y(0.9)); await page.keyboard.up("Alt");
await shot("freehand");
console.log("freehand:", await count());

await open("open=bass&auto=empty");
await page.keyboard.down("Alt"); await drag(at(11), y(0.1), at(13), y(0.9)); await page.keyboard.up("Alt");
await shot("freehand-first");
console.log("freehand with no line before:", await count());
await open("open=bass&auto=usual");
b = (await fills.boundingBox())!; beat = b.width / 16;
console.log("fills:", await count(fills));
await drag(at(9), b.y + 12, at(10.9), b.y + 12);
console.log("drawn:", await says(fills), "|", await count(fills));
await fills.focus();
await press("Meta+e");
console.log("cut:", await count(fills));
await press("Escape", "ArrowRight", "ArrowDown", "Enter", "Alt+Shift+ArrowRight");
console.log("by keys:", await says(fills), "|", await count(fills));
await press("Delete");
console.log("deleted:", await count(fills));
await shot("fills");
await page.getByRole("button", { name: "Add a lane" }).or(page.getByText("Add lane")).first().click();
await page.waitForTimeout(80);
await shot("menu");
await browser.close();
