// Song, Clips and Sound in every state: readable, reached by keyboard, and nothing covers anything else.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";

const gallery = theGallery();
const open = (ask: string) => gallery.open(ask);

// Each page has a context of its own, so the browser gives each its own process and they run side by side.
const states = ["usual", "clips", "trouble", "full", "empty", "stopped"].flatMap((s) => ["Song", "Clips", "Sound"].map((v) => `view=${v}&state=${s}`));
// These begin like any other song, and change a moment later. Looked at before that, buttons would go off halfway through.
const LATER: Record<string, string> = { later: "Not heard yet", silent: "Hear it", quiet: "Stay quiet", stopped: "dawai has stopped", away: "Can’t reach dawai", lost: "Reconnecting to the sound…", fault: "The song can’t be changed any more, because of a fault in dawai", other: "dawai was updated while it was running" };
// Keep's box and the ramp's refusals are reached by pressing, so each is looked at once what it says is there.
const SHOWS: Record<string, string> = {
  "keep-box": "Replaces 3 clips", "keep-elsewhere": "Bars 33–48", "keep-five": "Only 5 bars were played", "keep-jumped": "The song jumped", "keep-whole": "Use whole bars", "keep-remembered": "Only 305",
  "keep-moss": "Not changed. Moss", "keep-moss-elsewhere": "stay as Moss left them", "keep-gone": "None of those bars", "keep-all": "stay where they are",
  "ramp-range": "Use 0 to 100.", "ramp-there": "already at 90 %", "ramp-held": "Ana has hold", "ramp-over": "Use whole bars",
};
test("every view, in every state", { concurrency: 5 }, async (t) => {
  await Promise.all([...states, "view=Song&open=bass", ...["waiting", "waiting&paused", "refused", "clips12", "away", "knobs", "twenty", "crowd", "full&paused", "usual&said=late", ...Object.keys(SHOWS), ...["kept-replaced", "kept-all", "kept-five", "keep-nothing", "keep-written"].map((s) => `usual&said=${s}`)].map((s) => `view=Song&state=${s}`), "view=Clips&state=waiting", "view=Clips&state=waiting&paused", "view=Sound&state=boxes", "view=Sound&pretend=unjoined", "view=Sound&pretend=recordings", "view=Song&state=live&said=kept", "view=Song&state=starting&unsaved", ...["Song", "Clips", "Sound"].map((v) => `view=${v}&pretend`), ...["later&agents=5", "silent&called=Moss%20who%20plays%20the%20drums%20and%20the%20bass", "quiet&called=Moss%20who%20plays%20the%20drums%20and%20the%20bass", "stopped", "away", "lost", "fault", "other"].map((s) => `view=Song&pretend=${s}`), "view=Clips&state=live&said=failed", "view=Song&open=perc", "view=Song&state=sevens&open=kick", ...["on", "off", "one", "waiting", "far"].map((l) => `view=Song&loop=${l}`), "view=Clips&state=clips&loop=on", "view=Song&pretend=loops", ...["bass", "kick", "perc", "chords", "lead", "voice", "hats"].flatMap((t) => [`view=Song&state=notes&open=${t}`, `view=Clips&state=notes&selected=${t}&tab=notes`]), ...["lost", "starting", "opening", "newer"].map((s) => `view=Song&state=${s}`), ...["Sound", "Automation", "Fills"].map((tab) => `view=Clips&tab=${tab}`)].map((ask) => t.test(ask, async () => {
    const { page, faults } = await open(ask), shows = LATER[new URLSearchParams(ask).get("pretend") ?? ""];
    const reached = SHOWS[new URLSearchParams(ask).get("state") ?? ""];
    if (shows || reached) {
      await page.getByText(shows ?? reached!, { exact: !!shows }).first().waitFor();
      await settled(page);
    }
    assert.deepEqual(await problems(page), []);
    assert.deepEqual(faults, []);
    await gallery.done(page);
  })));
});

test("the top bar with “Not saved” and “Not heard yet”: names give way, and nothing runs over", async () => {
  const { page } = await open("view=Clips&pretend=later&agents=5");
  await page.getByRole("button", { name: "Not heard yet" }).waitFor();
  assert.ok(await page.getByRole("button", { name: "Not saved" }).isVisible());
  await fits(page, "later", 6);
});

test("the top bar: names give way, and nothing runs over, from the smallest window up", async () => {
  await Promise.all(["full", "clips", "trouble", "empty", "clips&loop=on", "clips&loop=off", "clips&loop=waiting"].map(async (state) => {
    const { page } = await open(`view=Clips&state=${state}`);
    if (state !== "empty") for (const name of state === "full" ? ["Kick", "Kick top"] : ["Bass", "Chords"]) await page.locator(`.clips [aria-label="Solo ${name}"]`).click();
    // The place for one button after the names.
    await page.locator(".topbar .people").evaluate((e) => e.insertAdjacentHTML("afterend", '<i style="flex: none; width: 32px; height: 28px"></i>'));
    await fits(page, state, { full: 6, empty: 1 }[state] ?? 3);
    await gallery.done(page);
  }));
});

/** At every width all the names are there or counted, and nothing in the top bar is over anything else. */
async function fits(page: Page, state: string, people: number) {
  for (const width of [1080, 1200, 1280, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    const { over, seen } = await page.locator(".topbar").evaluate(async (bar) => {
      await (window as unknown as { settled: () => Promise<void> }).settled(); // measured again
      const parts = [...bar.children].filter((e) => !e.matches("[popover]")).map((e) => e.getBoundingClientRect()).filter((r) => r.width > 0), names = bar.querySelector(".people")!.getBoundingClientRect();
      const shown = [...bar.querySelectorAll(".people > :not(.no-room)")], end = bar.getBoundingClientRect().right - parseFloat(getComputedStyle(bar).paddingRight);
      return { seen: shown.map((e) => e.querySelector("button")!.innerText), over: parts.at(-1)!.right > end + 0.5 || parts.some((p, i) => i > 0 && p.left < parts[i - 1]!.right) || shown.some((e) => e.getBoundingClientRect().left < names.left - 1) };
    });
    const says = `${state} at ${width}: ${seen}`, more = /^(\d+) (more|here)$/.exec(seen.at(-1)!), counted = more ? Number(more[1]) + (more[2] === "here" ? 0 : seen.length - 1) : seen.length;
    assert.equal(over, false, says);
    assert.equal(counted, people, says);
  }
}

test("names: at every width they settle at once, and nothing sticks out", async () => {
  // Four stretches of widths side by side: nearly all of it is waiting for the page to draw.
  const wrong = await Promise.all([68, 114, 160, 206].map(async (from) => (await open("")).page.locator(".people").first().evaluate(async (row, from) => {
    // The rest of the page would be drawn again for every width.
    for (let x = row.parentElement!; x !== document.body; x = x.parentElement!) for (const e of x.parentElement!.children) if (e !== x) (e as HTMLElement).style.display = "none";
    const box = row.parentElement!, frame = () => new Promise(requestAnimationFrame), found: string[] = [];
    const now = () => [...row.children].filter((e) => !e.classList.contains("no-room")).map((e) => e.querySelector("button")!.innerText).join();
    for (let w = from; w < Math.min(from + 46, 250); w++) {
      box.style.width = `${w}px`;
      await frame();
      await frame();
      const was = now(), out = [...row.children].some((e) => !e.classList.contains("no-room") && e.getBoundingClientRect().left < row.getBoundingClientRect().left - 0.5);
      await frame();
      if (out || now() !== was) found.push(`${w}: ${was}, then ${now()}${out ? ", sticks out" : ""}`);
    }
    return found;
  }, from)));
  assert.deepEqual(wrong.flat(), []);
});

test("waiting changes: a long one ends in “…”, and none goes under another, whatever the window's width", async () => {
  for (const [state, width] of [["usual", 1440], ["full", 1440], ["full", 1080], ["trouble", 1080]] as const) {
    const { page } = await open(`view=Song&state=${state}`);
    await page.setViewportSize({ width, height: 900 });
    await page.locator(".landing").first().waitFor();
    await settled(page);
    const { dots, over } = await page.locator(".road").evaluate((road) => {
      const strip = road.getBoundingClientRect(), all = [...road.querySelectorAll<HTMLElement>(".waiting-label")], over: string[] = [];
      const name = (e: Element) => e.textContent!, r = (e: Element) => e.getBoundingClientRect();
      for (const a of all) {
        if (r(a).right > strip.right) over.push(`${name(a)} past the end`);
        for (const b of all) if (a !== b && r(a).left <= r(b).left && r(a).right > r(b).left && r(a).top < r(b).bottom && r(b).top < r(a).bottom) over.push(`${name(a)} under ${name(b)}`);
      }
      const dots = all.filter((e) => [e, ...e.querySelectorAll<HTMLElement>("*")].some((x) => x.scrollWidth > x.clientWidth && getComputedStyle(x).textOverflow === "ellipsis")).length;
      return { dots, over };
    });
    assert.deepEqual(over, [], `${state} at ${width}`);
    assert.ok(dots > 0, `${state} at ${width}: one that's cut`);
    await gallery.done(page);
  }
});

test("no cable in Sound goes behind anything, in every state", { concurrency: 3 }, async (t) => {
  await Promise.all(["usual", "full", "trouble", "boxes"].map((state) => t.test(state, async () => {
    const { page } = await open(`view=Sound&state=${state}`);
    await page.locator(".sound-rows .cable").first().waitFor();
    const { cables, hidden } = await page.evaluate(async () => {
      const hidden = new Set<string>(), rows = document.querySelector(".sound-rows")!.parentElement!;
      let cables = 0;
      for (let at = 0; ; at += 23) { // however far it's scrolled
        rows.scrollTo(0, at);
        await (window as unknown as { settled: () => Promise<void> }).settled();
        const things = [...document.querySelectorAll(".sound-rows .source, .sound-rows [data-node], .road, .macros .face")].map((e) => ({ name: e.textContent || e.className, r: e.getBoundingClientRect() }));
        for (const c of document.querySelectorAll<SVGPathElement>(".sound-rows .cable")) {
          cables++;
          for (let d = 0, all = c.getTotalLength(); d < all; d += 2) {
            const p = c.getPointAtLength(d);
            for (const { name, r } of things) if (p.x > r.left + 1 && p.x < r.right - 1 && p.y > r.top + 1 && p.y < r.bottom - 1) hidden.add(`scrolled ${at}: behind ${name}`);
          }
        }
        if (rows.scrollTop < at) return { cables, hidden: [...hidden] };
      }
    });
    assert.ok(cables >= 3, `${cables} cables to measure`);
    assert.deepEqual(hidden, []);
    await gallery.done(page);
  })));
});
