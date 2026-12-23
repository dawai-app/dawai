// Pictures for #26 on the stand-in, one page at a time: designer-4's list, and the panel once the key is new.
import { openGallery, settled } from "/work/dawai/app/gallery/open.ts";
import { mkdirSync } from "node:fs";
const g = await openGallery(), to = "/work/shots/connect"; mkdirSync(to, { recursive: true });
const press = (p: any) => p.locator(".topbar").getByRole("button", { name: "Connect an agent" }).click();
const steps = (p: any) => p.locator(".steps").getByRole("listitem").first().waitFor();
const says = (p: any, f: string) => p.evaluate(`(${f})(window.pretend)`);
const comes = `(p) => { p.people = [...p.people, { id: "a9", name: "Moss", person: false }]; p.say({ is: "people", people: p.people }); }`;
const here = async (p: any) => { await press(p); await steps(p); await says(p, comes); await p.locator(".notice", { hasText: "Moss is here." }).waitFor(); };
const scenes: [string, string, number, number, ((p: any) => Promise<void>)?][] = [
  ["1-no-agent", "&agents=0", 1440, 900],
  ["1-no-agent", "&agents=0", 1080, 800],
  ["2-steps", "&agents=0", 1080, 800, async (p) => { await press(p); await steps(p); }],
  ["3-low", "&agents=0", 1080, 330, async (p) => { await press(p); await steps(p); }],
  ["4-no-room", "&agents=0", 1100, 800, async (p) => {
    const room = await p.locator(".people").evaluate((e: Element) => e.clientWidth);
    await p.locator(".topbar").evaluate((e: Element, px: number) => e.querySelector(".people")!.insertAdjacentHTML("beforebegin", `<i style="flex:none;width:${px}px"></i>`), room - 60);
  }],
  ["4-solo", "view=Song&state=trouble&connect", 1080, 800, async (p) => { await p.locator(".topbar").getByText("Only Kick is heard").waitFor(); await p.locator(".topbar").getByRole("button", { name: "Connect an agent" }).waitFor(); }],
  ["5-not-answering", "&agents=0", 1080, 800, async (p) => { await says(p, "(p) => p.cut(true)"); await p.getByText("Reconnecting to the sound…").waitFor(); await press(p); await p.getByText("it isn’t answering").waitFor(); }],
  ["6-address-taken", "=taken&agents=0", 1080, 800, async (p) => { await press(p); await p.locator(".steps").getByText("Agents can’t connect right now").waitFor(); }],
  ["7-moss-comes", "&agents=0", 1080, 800, here],
  ["8-moss", "&agents=0", 1080, 800, async (p) => { await here(p); await p.keyboard.press("Escape"); await p.locator(".people").getByRole("button", { name: "Moss" }).click(); await p.getByText("Moss has used dawai").waitFor(); }],
  ["9-new-key", "&agents=0", 1080, 800, async (p) => { await says(p, "(p) => { p.newKey = true; }"); await press(p); await steps(p); }],
];
for (const [name, more, width, height, does] of scenes) { const { page } = await g.open(more.startsWith("view") ? more : `view=Song&pretend${more}`); await page.setViewportSize({ width, height }); await does?.(page); await settled(page); await page.screenshot({ path: `${to}/${name}-${width}.png` }); await g.done(page); console.log(name, width); }
await g.close();
