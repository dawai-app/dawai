// A paused window draws nothing, and yet no picture is ever out of date.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import type { Song } from "../views/model.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();

const frames = (page: Page, n = 4) => page.evaluate(async (n) => { for (let i = 0; i < n; i++) await new Promise(requestAnimationFrame); }, n);

/** What's drawn or changed on the page, by name, in a second. It lasts longer on a computer so busy that it has fewer than 30
 *  frames: where nothing gets a turn, nothing being drawn says nothing. */
const inOneSecond = (page: Page) => page.evaluate(async () => {
  const seen = new Map<string, number>(), count = (what: string) => seen.set(what, (seen.get(what) ?? 0) + 1);
  for (const what of ["clearRect", "fillRect", "drawImage", "fillText", "fill", "stroke"] as const) {
    const real = CanvasRenderingContext2D.prototype[what] as (...a: unknown[]) => void;
    CanvasRenderingContext2D.prototype[what] = function (this: CanvasRenderingContext2D, ...a: unknown[]) { count(what); return real.apply(this, a); } as never;
  }
  const set = CSSStyleDeclaration.prototype.setProperty;
  CSSStyleDeclaration.prototype.setProperty = function (...a) { count(`style ${a[0]}`); return set.apply(this, a); };
  new MutationObserver((all) => all.forEach((m) => count(`${m.type} ${m.attributeName ?? ""} of ${(m.target as Element).className ?? m.target.nodeName}`))).observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true });
  const end = performance.now() + 1000;
  for (let n = 0; n < 30 || performance.now() < end; n++) await new Promise(requestAnimationFrame);
  return Object.fromEntries(seen);
});

test("a paused window where nothing changes draws nothing for a second", { concurrency: true }, async (t) => {
  await Promise.all(["view=Song", "view=Clips&state=live", "view=Sound&selected=kick", "view=Song&state=full&open=t0"].map((ask) => t.test(ask, async () => {
    const { page } = await gallery.own(ask), seek = async (beat: number) => { await page.evaluate((beat) => (window as unknown as { seek: (beat: number) => void }).seek(beat), beat); await frames(page); };
    /** The furthest a meter's peak is above it. */
    const above = () => page.locator(".level .slot").evaluateAll((all) => Math.max(...all.map((e) => { const s = (e as HTMLElement).style; return Number(s.getPropertyValue("--peak")) - Number(s.getPropertyValue("--now")); })));
    // On a loud note, and then after it, so the peaks have something to fall from. Again if the computer was so busy that a
    // meter skipped its fall.
    for (const end = Date.now() + 30_000; !(await above() > 0.03) && Date.now() < end;) { await seek(80.02); await seek(80.9); }
    assert.ok(await above() > 0.03);
    await page.keyboard.press("Space");
    await page.getByRole("button", { name: "Play", exact: true }).waitFor();
    // They stay up for a moment and then come down, a little on each frame: about two and a half seconds, or more on a busy computer.
    for (const end = Date.now() + 30_000; await above() && Date.now() < end;) await frames(page, 10);
    assert.equal(await above(), 0, "the peaks have come down");
    assert.deepEqual(await inOneSecond(page), {});
    await gallery.done(page);
  })));
});

/** The canvases that aren't as they'd be if all of them were drawn again now. */
async function stuck(page: Page) {
  // A change can move what's round a drawing, which is measured after one frame and drawn in a later one. So the page finishes
  // updating first, and the frames are for the drawings to catch up with it. Frames alone were too few on a busy computer.
  await settled(page);
  await frames(page);
  return page.evaluate(async () => {
    const all = [...document.querySelectorAll("canvas")], look = () => all.map((e) => e.toDataURL()), was = look();
    /** The browser itself can round a colour one step up or down when it draws the same again. */
    const differ = async (...two: string[]) => {
      const [a, b] = await Promise.all(two.map(async (url) => {
        const picture = await createImageBitmap(await (await fetch(url)).blob()), c = new OffscreenCanvas(picture.width, picture.height).getContext("2d")!;
        c.drawImage(picture, 0, 0);
        return c.getImageData(0, 0, picture.width, picture.height).data;
      }));
      // A colour is read with its transparency divided out, so on a faint pixel one step reads as several. Compared as seen.
      const seen = (p: Uint8ClampedArray, i: number) => (i % 4 === 3 ? p[i]! : Math.round((p[i]! * p[i | 3]!) / 255));
      return a!.length !== b!.length || a!.some((_, i) => Math.abs(seen(a!, i) - seen(b!, i)) > 1);
    };
    all.forEach((e) => e.dispatchEvent(new Event("contextrestored"))); // as after the graphics chip was away: nothing kept counts
    for (let i = 0; i < 4; i++) await new Promise(requestAnimationFrame);
    const wrong: string[] = [];
    for (const [i, now] of look().entries()) if (now !== was[i] && await differ(now, was[i]!)) wrong.push(all[i]!.getAttribute("aria-label") ?? all[i]!.parentElement!.className);
    return wrong;
  });
}
const agent = (page: Page, change: "land" | "wait" | "move") => page.evaluate((change) => (window as unknown as { agent: (f: (song: Song) => Partial<Song>) => void }).agent((s) =>
  change === "wait" ? { coming: [...s.coming, { id: "new", who: s.people[1]!, text: "Kick: swap", track: s.tracks[0]!.id, bar: 3 }] }
    : { coming: [], tracks: s.tracks.map((t, i) => (i ? t : { ...t, placed: change === "land" ? t.placed.slice(1) : t.placed.map((p) => ({ ...p, from: p.from + 4 })) })) }), change);

test("no picture is out of date after a change, whatever changed", { concurrency: 3 }, async (t) => {
  await Promise.all(["view=Song&examples&open=bass", "view=Song&examples&state=live&open=bass", "view=Clips&state=live&tab=notes", "view=Clips&tab=automation", "view=Sound&tab=fills", "view=Song&state=sevens&examples", "view=Song&state=notes&open=bass", "view=Clips&state=notes&selected=kick&tab=notes"].map((ask) => t.test(ask, async () => {
    const { page, faults } = await gallery.open(ask), song = ask.includes("Song"), ruler = page.locator(".ruler-strip");
    const wheel = (x: number, y: number, metaKey = false) => ruler.evaluate((e, w) => e.dispatchEvent(new WheelEvent("wheel", { ...w, bubbles: true, cancelable: true, clientX: e.getBoundingClientRect().left + 300 })), { deltaX: x, deltaY: y, metaKey });
    const seek = (beat: number) => page.evaluate((beat) => (window as unknown as { seek: (beat: number) => void }).seek(beat), beat);
    const changes: Record<string, () => Promise<unknown>> = {
      "a jump while it plays": () => seek(40.5),
      "and as it plays on, before the next beat": () => seek(40.6), // nothing but the drawings hears of it
      "paused": () => page.keyboard.press("Space"),
      "a jump within one beat": () => seek(40.7),
      ...(song && {
        "a click on the ruler": () => ruler.click({ position: { x: 200, y: 34 } }),
        "zoomed": () => wheel(0, -100, true),
        "scrolled": () => wheel(150, 0),
        "Follow": () => page.keyboard.press("f"),
        "the whole song": () => page.keyboard.press("0"),
      }),
      "the pitches scrolled": () => page.evaluate(() => { document.querySelector(".notes .rows")?.scrollBy(0, 50); }),
      "the pitches scrolled back a little": () => page.evaluate(() => { document.querySelector(".notes .rows")?.scrollBy(0, -20); }),
      "muted": () => page.keyboard.press("m"),
      "soloed": () => page.keyboard.press("s"),
      "other colours": () => page.evaluate(() => (window as unknown as { agent: (f: (song: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t) => ({ ...t, colour: t.colour + 1 })) }))),
      "an agent's change waits": () => agent(page, "wait"),
      "it moves a clip": () => agent(page, "move"),
      "and removes one": () => agent(page, "land"),
      "something of a drawing's own": () => page.evaluate(() => { Object.assign(window, { nudged: 9 }); }),
      "another size": () => page.setViewportSize({ width: 1200, height: 800 }),
      "a font that comes late, here one with empty letters": () => page.evaluate(() => {
        CanvasRenderingContext2D.prototype.fillText = () => {};
        document.fonts.dispatchEvent(new Event("loadingdone"));
      }),
      "hidden, and back": async () => {
        const style = await page.addStyleTag({ content: ".view { display: none !important; }" });
        await frames(page);
        await style.evaluate((e) => (e as Element).remove());
      },
    };
    assert.deepEqual(await stuck(page), [], "at first");
    for (const [name, change] of Object.entries(changes)) {
      await change();
      assert.deepEqual(await stuck(page), [], name);
    }
    assert.deepEqual(faults, []);
    await gallery.done(page);
  })));
});

test("while paused, a jump within one beat shows the clip that's there, and a meter goes on being read", async () => {
  // Paused, no track is lit, and the editor below is what shows the clip that's at the playhead.
  const { page } = await gallery.open("view=Song&selected=kick&tab=notes"), says = () => page.locator(".editor").getByRole("group", { name: /, (notes|steps)$/ }).getAttribute("aria-label"), bars = () => page.locator(".head .level .slot").evaluateAll((all) => all.map((e) => (e as HTMLElement).style.getPropertyValue("--now")).join());
  await page.locator('[data-track-name="kick"]').click();
  await page.keyboard.press("Space");
  const seek = async (beat: number) => { await page.evaluate((beat) => (window as unknown as { seek: (beat: number) => void }).seek(beat), beat); await frames(page); };
  await page.evaluate(() => (window as unknown as { agent: (f: (song: Song) => Partial<Song>) => void }).agent((s) => ({ tracks: s.tracks.map((t, i) => (i ? t : { ...t, placed: [{ clip: t.clips[0]!, from: 0, beats: 40.5 }, { clip: t.clips[1]!, from: 40.5, beats: 16 }] })) })));
  await seek(40.2);
  // Once the bars have come down from what was there before: a bar that's falling differs by itself.
  let low = "";
  for (const end = Date.now() + 30_000; low !== (low = await bars()) && Date.now() < end;) await frames(page, 10);
  const was = await says();
  await seek(40.6);
  assert.notEqual(await says(), was);
  assert.notEqual(await bars(), low);
});
