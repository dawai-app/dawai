// The other half of every view in every state, and what's in the top bar and the strip at every width.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { everyOne } from "./every.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend } from "./pretending.ts";

const gallery = theGallery();
const open = (ask: string) => gallery.open(ask);

test("every view, with what an agent, a loop or dawai itself brings", { concurrency: 5 }, (t) => everyOne(gallery, t, ["view=Clips&state=waiting", "view=Clips&state=waiting&paused", "view=Sound&state=boxes", "view=Sound&pretend=unjoined", "view=Sound&pretend=recordings", "view=Song&state=live&said=kept", "view=Song&state=starting&unsaved", ...["Song", "Clips", "Sound"].map((v) => `view=${v}&pretend`), ...["later&agents=5", "agent-started&called=Moss%20who%20plays%20the%20drums%20and%20the%20bass", "agent-stopped&called=Moss%20who%20plays%20the%20drums%20and%20the%20bass", "song-ended", "song-silent", "stopped", "away", "lost", "fault", "other"].map((s) => `view=Song&pretend=${s}`), "view=Clips&state=live&said=failed", "view=Song&open=perc", "view=Song&state=sevens&open=kick", ...["on", "off", "one", "waiting", "far"].map((l) => `view=Song&loop=${l}`), "view=Clips&state=clips&loop=on", "view=Song&pretend=loops", ...["bass", "kick", "perc", "chords", "lead", "voice", "hats"].flatMap((t) => [`view=Song&state=notes&open=${t}`, `view=Clips&state=notes&selected=${t}&tab=notes`]), ...["lost", "starting", "opening", "newer"].map((s) => `view=Song&state=${s}`), ...["Sound", "Automation", "Fills"].map((tab) => `view=Clips&tab=${tab}`)]).then(() => {}));

test("the top bar with “Not saved” and “Restart to hear”: names give way, and nothing runs over", async () => {
  const { page } = await open("view=Clips&pretend=later&agents=5");
  await page.getByRole("button", { name: "Restart to hear" }).waitFor();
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
  // Soloed by an agent, by two, and a long name.
  await Promise.all(["solo-agent", "solo-two", "solo-long"].flatMap((s) => [s, `${s}&loop=on`]).map(async (state) => {
    const { page } = await open(`view=Clips&state=${state}`);
    await page.locator(".solo-note").waitFor();
    await fits(page, state, 3);
    await gallery.done(page);
  }));
});

test("the top bar with a solo: who did it, the short words when there's no room, and one announcement", async () => {
  const { page } = await open("view=Song&state=solo-agent");
  const note = page.locator(".solo-note"), words = note.locator(".words"), said = page.locator(".solo-said");
  const shows = async (width: number) => {
    await page.setViewportSize({ width, height: 900 });
    await settled(page);
    return { words: await words.innerText(), cut: await words.evaluate((e) => e.scrollWidth > e.clientWidth), name: await note.locator(".who b").isVisible() };
  };
  assert.deepEqual(await shows(1600), { words: "Solo: Bass", cut: false, name: true });
  // Something long in the bar, or at 1080 there's room for the whole sentence.
  await page.locator(".topbar .people").evaluate((e) => e.insertAdjacentHTML("afterend", '<i class="long" style="flex: none; width: 200px"></i>'));
  assert.deepEqual(await shows(1080), { words: "Solo: Bass", cut: false, name: false });
  assert.equal(await note.locator(":scope > b").getAttribute("data-hint"), "Solo: Bass");
  assert.equal(await said.textContent(), "Solo: Bass. Moss soloed it.");
  await page.locator(".topbar .long").evaluate((e) => e.remove());
  assert.deepEqual(await shows(1600), { words: "Solo: Bass", cut: false, name: true });
  await gallery.done(page);
  const two = (await open("view=Song&state=solo-two")).page;
  assert.equal(await two.locator(".solo-note .mark").count(), 2);
  assert.equal(await two.locator(".solo-note .by").getAttribute("data-hint"), "Pico soloed Kick, Moss soloed Bass");
  assert.equal(await two.locator(".solo-note .who").count(), 0);
});

test("at 1080 the song’s name and tempo stay while there’s room, without dawai the bar is as it was, and the tempo panel stands in columns", async () => {
  // The window on a song that a program sends it, as only there the bar has the song’s name.
  const at = async () => {
    const { page } = await open("view=Song&pretend");
    await page.setViewportSize({ width: 1080, height: 720 });
    await page.locator(".song-name").waitFor();
    await settled(page);
    return page;
  };
  const shown = (page: Page) => Promise.all([".song-name > .button", ".tempo .bpm", ".goto-start button", ".goto-on button", ".stop-agents button", ".keeps button"].map((s) => page.locator(`.topbar ${s}`).isVisible()));
  // Not the names: dawai tells who's here, and lost it can't.
  const places = (page: Page) => page.locator(".topbar .button:visible").evaluateAll((all) => all.filter((e) => !e.closest(".people")).map((e) => `${e.textContent} ${Math.round(e.getBoundingClientRect().left)}`));
  const over = (page: Page) => page.locator(".topbar").evaluate((e) => e.scrollWidth > e.clientWidth);
  const loop = (page: Page) => pretend(page, (p) => p.looping({ now: { from: 8, to: 16, on: true, by: "a2" } }));
  const solo = (page: Page) => page.getByRole("button", { name: "Solo Bass" }).click();
  for (const does of [loop, solo]) {
    const page = await at();
    await does(page);
    await answered(page);
    // Beside a solo the song's name and the button to the next section are the things here that give way.
    assert.deepEqual(await shown(page), [does === loop, true, true, does === loop, true, true]);
    assert.equal(await over(page), false);
    const was = await places(page);
    await pretend(page, (p) => p.cut(true));
    await page.getByText("Reconnecting to the sound…").waitFor();
    await settled(page);
    assert.deepEqual(await places(page), was);
    await gallery.done(page);
  }
  const page = await at();
  await page.getByRole("button", { name: /: tempo, signature and key$/ }).click();
  const panel = page.locator(".times-panel"), boxes = () => panel.locator(".box, select").evaluateAll((all) => all.map((e) => e.getBoundingClientRect()));
  await panel.locator(".box").first().waitFor();
  await settled(page);
  const all = await boxes();
  assert.deepEqual(new Set(all.map((r) => r.height)).size, 1, "one height");
  assert.equal(new Set([all[0]!.left, all[1]!.left, all[2]!.left]).size, 1, "Now, In the song and the signature in one column");
  assert.ok(await panel.evaluate((e) => e.scrollWidth <= e.clientWidth));
  await gallery.done(page);
  // The fullest there is, with a long name: the name has given way, and the moved tempo hasn’t.
  const full = await at();
  await loop(full);
  await solo(full);
  await pretend(full, (p) => { p.saving = { saving: "failing", why: "The disk is full." }; p.say({ is: "saving", saving: p.saving }); });
  await answered(full);
  const b = (await full.getByRole("button", { name: /: tempo, signature and key$/ }).boundingBox())!;
  await full.mouse.move(b.x + 20, b.y + b.height / 2);
  await full.mouse.down();
  await full.mouse.move(b.x + 20, b.y - 20, { steps: 4 });
  await full.mouse.up();
  await full.locator(".tempo-back").waitFor();
  await answered(full);
  await full.locator(".song-name .name").evaluate((e) => { e.textContent = "The long evening song about rain on the window"; dispatchEvent(new Event("resize")); });
  assert.deepEqual((await shown(full)).slice(0, 2), [false, true]);
  assert.equal(await over(full), false);
  await gallery.done(full);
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
