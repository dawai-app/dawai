// The browser at the left and Agents at the right: how they open and shut, what the window remembers of it, and the
// pictures of each. The pages here are asked for with `layout=first`, as when dawai is first opened.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, type Its } from "./pretending.ts";

const gallery = theGallery();
const LARGE = { width: 1440, height: 900 }, SMALL = { width: 1080, height: 600 };
const button = (page: Page, name: "Browser" | "Agents") => page.getByRole("button", { name, exact: true });
// The one at the right is named by its tab.
const panel = (page: Page, name: "Browser" | "Agents") => page.locator(name === "Browser" ? "aside.browser" : "aside.side");
/** Which of the two are open, with each button pressed exactly when its panel is there. */
async function open(page: Page) {
  await settled(page);
  const names: ("Browser" | "Agents")[] = [];
  for (const name of ["Browser", "Agents"] as const) {
    const there = (await panel(page, name).count()) > 0;
    assert.equal(await button(page, name).getAttribute("aria-pressed"), String(there), name);
    if (there) names.push(name);
  }
  return names.join(" and ");
}
const clean = async (page: Page) => { await settled(page); assert.deepEqual(await problems(page), []); };
const wide = async (page: Page, name: "Browser" | "Agents") => (await panel(page, name).boundingBox())!.width;
/** Set to keep what it has been told over a reload: the gallery empties it after each test. */
const reopen = async (page: Page) => { await page.reload(); await page.locator("main").waitFor(); await settled(page); };
const first = (more = "") => gallery.open(`view=Song&pretend&layout=first${more}`);

test("first opened the browser is open and Agents is shut, and after that the window remembers", async () => {
  const { page, faults } = await first();
  await button(page, "Browser").waitFor();
  await panel(page, "Browser").getByRole("list", { name: "Devices" }).waitFor();
  assert.equal(await open(page), "Browser");
  assert.equal(await wide(page, "Browser"), 256);
  await clean(page);
  await button(page, "Agents").click();
  assert.equal(await open(page), "Browser and Agents", "a wide window has room for both");
  assert.equal(await wide(page, "Agents"), 236);
  await clean(page);
  await button(page, "Browser").click();
  assert.equal(await open(page), "Agents");
  await reopen(page);
  assert.equal(await open(page), "Agents", "as it was left");
  await button(page, "Agents").click();
  assert.equal(await open(page), "");
  await clean(page);
  // In all three views.
  for (const view of ["Clips", "Sound"]) {
    await page.getByRole("tab", { name: view, exact: true }).first().click();
    await button(page, "Browser").click();
    assert.equal(await open(page), "Browser", view);
    await button(page, "Browser").click();
  }
  // "/" opens the browser with the search ready, and what brings you to a tab of Agents opens that.
  await page.keyboard.press("/");
  await page.waitForFunction(() => document.activeElement?.matches(".browser input") ?? false);
  assert.equal(await open(page), "Browser");
  assert.deepEqual(faults, []);
});

test("a narrow window starts with both shut and has one at a time, and doesn't forget what a wide one had open", async () => {
  const { page, faults } = await gallery.own("view=Song&pretend&layout=first", (page) => page.setViewportSize(SMALL));
  await button(page, "Browser").waitFor();
  await answered(page);
  assert.equal(await open(page), "");
  await clean(page);
  await button(page, "Browser").click();
  assert.equal(await open(page), "Browser");
  assert.equal(await wide(page, "Browser"), 206);
  await clean(page);
  await button(page, "Agents").click();
  assert.equal(await open(page), "Agents", "opening one shuts the other");
  await clean(page);
  // Both were pressed open, so a wide window that's opened now has both, though this one shows one.
  await page.setViewportSize(LARGE);
  await reopen(page);
  assert.equal(await open(page), "Browser and Agents");
  // Made narrow, Agents shuts under the keyboard, which goes to its button. Wide again, it's back.
  await panel(page, "Agents").locator("button").first().focus();
  await page.setViewportSize(SMALL);
  await panel(page, "Agents").waitFor({ state: "detached" });
  assert.equal(await open(page), "Browser");
  assert.equal(await button(page, "Agents").evaluate((e) => e === document.activeElement), true);
  await page.setViewportSize(LARGE);
  await panel(page, "Agents").waitFor();
  assert.equal(await open(page), "Browser and Agents");
  assert.deepEqual(faults, []);
});

test("in a narrow window a song with one track or none starts with the browser open", async () => {
  const { page, faults } = await gallery.own("view=Song&state=empty&layout=first", (page) => page.setViewportSize(SMALL));
  await button(page, "Browser").waitFor();
  assert.equal(await open(page), "Browser");
  await clean(page);
  assert.deepEqual(faults, []);
});

test("Agents says how many changes are upcoming", async () => {
  const { page, faults } = await gallery.open("view=Song&pretend=coming&layout=first");
  const rows = page.getByRole("list", { name: "Upcoming changes" }).getByRole("listitem");
  await button(page, "Agents").waitFor();
  await answered(page);
  await button(page, "Agents").click();
  await rows.first().waitFor();
  const upcoming = await rows.count();
  assert.equal(await button(page, "Agents").innerText(), String(upcoming));
  await button(page, "Agents").click();
  assert.equal(await button(page, "Agents").innerText(), String(upcoming), "also while it's shut");
  await button(page, "Agents").click();
  assert.equal(await open(page), "Browser and Agents");
  await clean(page);
  await page.setViewportSize(SMALL);
  await clean(page);
  assert.deepEqual(faults, []);
});

test("in the smallest window the bar doesn't run over, also with all that can stand in it", async () => {
  const { page, faults } = await gallery.own("view=Song&pretend", (page) => page.setViewportSize(SMALL));
  await page.locator(".song-name").waitFor();
  await answered(page);
  await page.getByRole("button", { name: "Solo Bass" }).click();
  await answered(page);
  await page.evaluate(() => {
    const p = (window as unknown as Its).pretend;
    p.looping({ now: { from: 8, to: 16, on: true, by: "a2" } });
    p.saving = { saving: "failing", why: "The disk is full." };
    p.say({ is: "saving", saving: p.saving });
    p.clipped = 1;
    p.place(0, 0, undefined, { main: [1.2, 1.2] });
  });
  await page.getByRole("button", { name: "Clipped: Master level. Clear the mark" }).waitFor();
  await settled(page);
  const bar = await page.locator(".topbar").evaluate((e) => ({ over: Math.max(...[...e.children].filter((c) => !c.matches("[popover], .unseen")).map((c) => c.getBoundingClientRect().right)) - (e.getBoundingClientRect().right - parseFloat(getComputedStyle(e).paddingRight)), step: e.dataset.step }));
  assert.ok(bar.over <= 0.5, JSON.stringify(bar));
  await clean(page);
  assert.deepEqual(faults, []);
});

test("with Agents shut a notice floats above the editor's panel, and with it open stands at its foot", async () => {
  const box = async (at: ReturnType<Page["locator"]>) => (await at.boundingBox())!;
  // A page for each size: the screen check presses Escape, which also closes the editor's panel.
  for (const size of [LARGE, SMALL]) {
    const { page, faults } = await gallery.own("view=Song&pretend&layout=first&open=bass", (page) => page.setViewportSize(size));
    await page.getByRole("button", { name: "Mute Bass" }).first().waitFor();
    await answered(page);
    const notice = page.locator(".notice");
    if (await panel(page, "Agents").count()) await button(page, "Agents").click();
    await page.keyboard.press("Control+s");
    await notice.waitFor();
    await settled(page);
    const said = await box(notice), editor = await box(page.locator(".editor"));
    assert.ok(said.y + said.height <= editor.y && said.x + said.width <= size.width && said.x > size.width / 2, JSON.stringify({ said, editor }));
    await button(page, "Agents").click();
    await page.keyboard.press("Control+s");
    await notice.waitFor();
    await settled(page);
    const at = await box(notice), agents = await box(panel(page, "Agents"));
    assert.ok(at.x >= agents.x && at.y >= agents.y + agents.height - 1, JSON.stringify({ at, agents }));
    await clean(page); // after the measuring: it presses Escape, which takes a notice away
    assert.deepEqual(faults, []);
  }
});

/** Nothing is pushed past the edge of Agents, a short word on when is on one line and a long one on two at most. */
async function fits(page: Page) {
  await settled(page);
  assert.ok(await panel(page, "Agents").locator(".scrolls").evaluate((e) => e.scrollWidth <= e.clientWidth), "nothing is pushed past the panel's edge");
  const tall = await panel(page, "Agents").locator(".line:not(.single) .when").evaluateAll((all) => all.map((e) => ({ words: e.textContent!, lines: (() => { const r = document.createRange(); r.selectNodeContents(e); return new Set([...r.getClientRects()].map((x) => Math.round(x.top))).size; })() })).filter((w) => w.lines > (w.words.length > 12 ? 2 : 1)));
  assert.deepEqual(tall, []);
}

test("a long word on when a change lands leaves every button in Agents in sight", async () => {
  // "bar 57, not while looping", the longest there is.
  const { page, faults } = await gallery.open("view=Song&loop=waiting");
  await page.setViewportSize(SMALL);
  await panel(page, "Agents").getByText("bar 57, not while looping").waitFor();
  await fits(page);
  assert.deepEqual(faults, []);
});

test("a long agent's name gives way in Agents, so every button stays in sight, and pointing at it tells it whole", async () => {
  const name = "Claude Code reviewer of the second take"; // names go up to 40
  // A change in History, and one that waits and says who undid it.
  for (const scene of ["later", "undone"]) {
    const { page, faults } = await gallery.open(`view=Song&pretend=${scene}&called=${encodeURIComponent(name)}`);
    await page.setViewportSize(SMALL);
    const who = panel(page, "Agents").locator(".who b", { hasText: name }).first();
    await who.waitFor();
    await fits(page);
    assert.ok(await who.evaluate((e) => e.scrollWidth > e.clientWidth), "it ends in “…”");
    await who.hover();
    assert.equal(await who.getAttribute("data-hint"), name);
    assert.deepEqual(faults, []);
    await gallery.done(page);
  }
});

test("a long agent's name stays inside Agents on the dim line for what was only performed", async () => {
  const name = "Claude Code reviewer of the second take";
  const { page, faults } = await gallery.open("view=Song&state=usual");
  await page.setViewportSize(SMALL);
  await page.evaluate((name) => (window as unknown as { agent: (f: () => object) => void }).agent(() => ({ happened: [{ id: "e9", who: { name, shape: 1 }, text: "looped bars 1–4", when: "", edit: false }] })), name);
  await panel(page, "Agents").getByText("looped bars 1–4").waitFor();
  await fits(page);
  assert.deepEqual(faults, []);
});
