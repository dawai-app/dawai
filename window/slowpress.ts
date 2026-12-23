// #457: Connect's buttons, pressed as slowly as a person does. Changes nothing in the app.
import { openGallery, settled } from "/work/dawai/app/gallery/open.ts";
const g = await openGallery(); let bad = 0;
const is = (ok: boolean, what: string) => { bad += +!ok; console.log(ok ? "yes " : "NO  ", what); };
try {
  const { page } = await g.open("view=Song&pretend&agents=0");
  const top = page.locator(".topbar").getByRole("button", { name: "Connect an agent" }), side = page.locator(".side").getByRole("button", { name: "Connect an agent" }), steps = page.locator(".steps");
  await page.evaluate("navigator.clipboard.writeText = async (t) => { window.copied = t; }");
  const rest = async () => { await page.waitForTimeout(250); await settled(page); }, there = () => steps.isVisible();
  for (const ms of [0, 60, 150, 400]) {
    const slow = async (b: any) => { const r = (await b.boundingBox())!; await page.mouse.move(r.x + r.width / 2, r.y + r.height / 2); await page.mouse.down(); await page.waitForTimeout(ms); const held = await there(); await page.mouse.up(); await rest(); return held; };
    await slow(top); is(await there(), `${ms} ms: a press opens the steps`);
    const copy = steps.getByRole("button", { name: "Copy", exact: true });
    await page.evaluate("window.copied = ''"); await slow(copy.first());
    is(await page.evaluate("window.copied.startsWith('claude mcp add') && window.copied.endsWith('k3y-nobody-sees')") as boolean && await there(), `${ms} ms: Copy copies the whole command, and the steps stay`);
    const held = await slow(top); is(!(await there()), `${ms} ms: a press closes them, and they stay closed (while held they were ${held ? "still there" : "gone already"})`);
    await slow(top); is(await there(), `${ms} ms: the next press opens them again`);
    await slow(copy.first()); await page.mouse.click(500, 700); await rest(); is(!(await there()), `${ms} ms: a press elsewhere closes them`);
    await top.evaluate((e: HTMLElement) => e.click()); await rest(); is(await there(), `${ms} ms: then a screen reader's press opens them`);
    await page.keyboard.press("Escape"); await rest();
    await slow(side); is(await there(), `${ms} ms: the button in the Agents panel opens them`);
    await page.keyboard.press("Escape"); await rest();
  }
} finally { await g.close(); }
console.log(bad ? `${bad} WRONG` : "All as it should be");
