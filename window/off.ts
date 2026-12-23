// Pictures for #414: Song and Clips at 1080 and 1440 on the stand-in, with the empty strip, what's off, and no macros.
import { openGallery, settled } from "/work/dawai/app/gallery/open.ts";
import { mkdirSync } from "node:fs";
const g = await openGallery(), to = "/work/shots/off"; mkdirSync(to, { recursive: true });
const scenes: [string, string, ((p: any) => Promise<void>)?][] = [
  ["song", "view=Song&pretend"], ["clips", "view=Clips&pretend"],
  ["no-macros", "view=Song&pretend", async (p) => { await p.evaluate(() => { const x = (window as any).pretend; x.by("a2", ...[...x.song.values()].flatMap((y: any) => (y.kind === "node" && y.is === "macro" ? [{ remove: y.id }] : []))); }); await p.getByText("No macros yet.").waitFor(); }],
];
await Promise.all(scenes.map(async ([name, ask, does]) => { for (const width of [1080, 1440]) { const { page } = await g.open(ask); await page.setViewportSize({ width, height: 800 }); await does?.(page); await settled(page); await page.screenshot({ path: `${to}/${name}-${width}.png` }); await g.done(page); } }));
await g.close();
