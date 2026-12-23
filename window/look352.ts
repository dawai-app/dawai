import { openGallery, settled } from "/work/dawai/app/gallery/open.ts";
const g = await openGallery(), { page } = await g.open("view=Song&open=bass&still");
const seek = (b: number) => page.evaluate((b) => (window as any).seek(b), b);
const shot = async (n: string) => { await settled(page); await page.locator(".song-track.open").screenshot({ path: `/work/shots/352-${n}.png` }); };
await seek(82.85); await shot("before");
await page.locator(".song-track.open .timeline").dblclick({ position: { x: 600, y: 30 } });
await shot("after");
await g.close();
