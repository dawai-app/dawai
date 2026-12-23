// The top bar and the names in it: at every width names give way, and nothing goes over anything else.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { theGallery } from "./open.ts";

const gallery = theGallery();
const open = (ask: string) => gallery.open(ask);

test("the top bar with “Not saved” and “Not heard yet”: names give way, and nothing runs over", async () => {
  const { page } = await open("view=Clips&pretend=later&agents=5");
  await page.getByRole("button", { name: "Not heard yet" }).waitFor();
  assert.ok(await page.getByRole("button", { name: "Not saved" }).isVisible());
  await fits(page, "later", 6);
});

test("the top bar: names give way, and nothing runs over, from the smallest window up", async () => {
  await Promise.all(["full", "clips", "trouble", "empty"].map(async (state) => {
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
      const parts = [...bar.children].filter((e) => !e.matches("[popover]")).map((e) => e.getBoundingClientRect()), names = bar.querySelector(".people")!.getBoundingClientRect();
      const shown = [...bar.querySelectorAll(".people > :not(.no-room)")], end = bar.getBoundingClientRect().right - parseFloat(getComputedStyle(bar).paddingRight);
      return { seen: shown.map((e) => e.querySelector("button")!.innerText), over: parts.at(-1)!.right > end + 0.5 || parts.some((p, i) => i > 0 && p.left < parts[i - 1]!.right) || shown.some((e) => e.getBoundingClientRect().left < names.left - 1) };
    });
    const says = `${state} at ${width}: ${seen}`, more = /^(\d+) (more|here)$/.exec(seen.at(-1)!), counted = more ? Number(more[1]) + (more[2] === "here" ? 0 : seen.length - 1) : seen.length;
    assert.equal(over, false, says);
    assert.equal(counted, people, says);
  }
}

test("names: at every width they settle at once, and nothing sticks out", async () => {
  const { page } = await open("");
  const wrong = await page.locator(".people").first().evaluate(async (row) => {
    // The rest of the page would be drawn again for every width.
    for (let x = row.parentElement!; x !== document.body; x = x.parentElement!) for (const e of x.parentElement!.children) if (e !== x) (e as HTMLElement).style.display = "none";
    const box = row.parentElement!, frame = () => new Promise(requestAnimationFrame), found: string[] = [];
    const now = () => [...row.children].filter((e) => !e.classList.contains("no-room")).map((e) => e.querySelector("button")!.innerText).join();
    for (let w = 68; w < 250; w++) {
      box.style.width = `${w}px`;
      await frame();
      await frame();
      const was = now(), out = [...row.children].some((e) => !e.classList.contains("no-room") && e.getBoundingClientRect().left < row.getBoundingClientRect().left - 0.5);
      await frame();
      if (out || now() !== was) found.push(`${w}: ${was}, then ${now()}${out ? ", sticks out" : ""}`);
    }
    return found;
  });
  assert.deepEqual(wrong, []);
});
