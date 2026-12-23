// Pictures for #414: Song and Clips at 1080 and 1440 on the stand-in, with the empty strip, what's off, and no macros.
import { openGallery, settled } from "/work/dawai/app/gallery/open.ts";
import { mkdirSync } from "node:fs";
const g = await openGallery(), to = "/work/shots/off"; mkdirSync(to, { recursive: true });
const scenes: [string, string, ((p: any) => Promise<void>)?][] = [
  ["song", "view=Song&pretend"], ["clips", "view=Clips&pretend"],
  ["no-macros", "view=Song&pretend", async (p) => { await p.evaluate(() => { const x = (window as any).pretend; x.by("a2", ...[...x.song.values()].flatMap((y: any) => (y.kind === "node" && y.is === "macro" ? [{ remove: y.id }] : []))); }); await p.getByText("No macros yet.").waitFor(); }],
  ["rows", "view=Song&pretend=later", async (p) => {
    await p.evaluate(() => { const x = (window as any).pretend, knob = [...x.song.values()].find((y: any) => y.kind === "node" && y.is === "macro"); for (const now of [0.4, 0.5]) x.by("a2", { set: knob.id, field: "set.value", now }); });
    await p.getByRole("button", { name: /^Undo/ }).first().click();
    await p.getByRole("button", { name: /^Redo/ }).first().waitFor();
    await p.evaluate(() => { const x = (window as any).pretend; x.say({ is: "waiting", waiting: [{ number: 450, who: "a2", title: "opened the filter on Bass", tracks: [], cue: false, asked: "4 bars", lands: { at: 56, running: 56 }, held: false, needs: [], loading: [] }] }); });
    await p.getByRole("button", { name: /^Cancel/ }).waitFor(); await p.getByRole("button", { name: "Not heard yet" }).waitFor();
  }],
  ["cmd-dot", "view=Song&pretend=later", async (p) => { await p.getByRole("button", { name: "Pause", exact: true }).waitFor(); await p.keyboard.press("Meta+."); await p.getByText("dawai can’t stop agents yet. To stop the sound").waitFor(); }],
];
await Promise.all(scenes.map(async ([name, ask, does]) => { for (const width of [1080, 1440]) { const { page } = await g.open(ask); await page.setViewportSize({ width, height: 800 }); await does?.(page); await settled(page); await page.screenshot({ path: `${to}/${name}-${width}.png` }); await g.done(page); } }));
await g.close();
