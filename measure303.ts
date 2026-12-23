// How long the window takes for a whole song of 30 tracks and 6,000 notes, and then for one change, in a browser.
import { openGallery } from "/work/dawai/app/gallery/open.ts";
const g = await openGallery();
for (const view of ["Song", "Clips"]) {
  const { page } = await g.open(`view=${view}&pretend=large`);
  const r = await page.evaluate(async () => {
    const p = (window as any).pretend, song = [...p.song.values()] as any[], frame = () => new Promise<number>((d) => requestAnimationFrame(() => { const c = new MessageChannel(); c.port1.onmessage = () => d(performance.now()); c.port2.postMessage(0); }));
    const calm = async () => { for (let i = 0; i < 10; i++) await frame(); }, mid = (a: number[]) => { a.sort((x, y) => x - y); return `usual ${a[a.length >> 1]!.toFixed(1)}, slowest ${a.at(-1)!.toFixed(1)}`; };
    const time = async (n: number, does: (i: number) => void, before?: () => void) => { const taken: number[] = [], shown: number[] = []; for (let i = 0; i < n; i++) { before?.(); await calm(); const s = performance.now(); does(i); taken.push(performance.now() - s); shown.push(await frame() - s); } return `taking it in: ${mid(taken)} ms; until it's drawn: ${mid(shown)} ms`; };
    const none = song.filter((x) => ["song", "tempo", "signature"].includes(x.kind) || x.id === "main"), put = (all: any[]) => { p.song = new Map(all.map((x) => [x.id, x])); };
    const level = song.find((x) => x.kind === "node" && x.is === "level" && x.in !== "main").id, note = song.find((x) => x.kind === "note" && song.find((c) => c.id === x.in).at !== undefined).id;
    return {
      whole: await time(12, () => p.whole(), () => { put(none); p.whole(); put(song); }),
      again: await time(12, () => p.whole()),
      level: await time(30, (i) => p.by("a2", { set: level, field: "set.level", now: -(i % 50) - 1 })),
      note: await time(30, (i) => p.by("a2", { set: note, field: "pitch", now: 30 + (i % 50) })),
      drag: await time(30, (i) => (window as any).dawai.edit([{ set: level, field: "set.level", now: -(i % 40) - 2 }], "drag")),
    };
  });
  console.log(view, JSON.stringify(r, null, 1));
}
await g.close();
