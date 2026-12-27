// The end of a track in Sound: its level never shrinks, and the boxes that don't fit beside it become “3 more”.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import type { Its } from "./pretending.ts";

const gallery = theGallery();
const open = async (ask: string) => {
  const shown = await gallery.open(ask);
  await shown.page.setViewportSize({ width: 1080, height: 900 });
  await settled(shown.page);
  return shown;
};

const rows = (page: Page) => page.locator(".sound-row").evaluateAll((all) => all.map((row) => {
  const view = row.closest(".sound")!, out = row.querySelector(".out")!.getBoundingClientRect(), more = row.querySelector("[data-nodes] button");
  const shown = [...row.querySelectorAll("[data-node]")].map((e) => e.getBoundingClientRect());
  return {
    track: row.getAttribute("data-track")!, wide: out.width, left: out.left, boxesFrom: row.querySelector(".row-nodes")!.getBoundingClientRect().left,
    fits: view.scrollWidth <= view.clientWidth && row.scrollWidth <= row.clientWidth && [...shown, ...(more ? [more.getBoundingClientRect()] : [])].every((r) => r.right <= out.left),
    all: row.querySelectorAll("[data-box]").length, shown: shown.length, hidden: more ? Number(/^\d+/.exec(more.getAttribute("aria-label")!)![0]) : 0,
    more: more && { says: more.textContent!, aloud: more.getAttribute("aria-label")!, names: more.getAttribute("title")! },
  };
}));
/** Every level is as wide and as far along as the others, every box starts in line, and none is lost. */
async function inLine(page: Page) {
  const all = await rows(page);
  assert.deepEqual([...new Set(all.map((r) => `${r.wide} ${r.left} ${r.boxesFrom}`))].length, 1, JSON.stringify(all));
  assert.equal(all[0]!.wide, 128);
  for (const r of all) assert.ok(r.fits && r.shown + r.hidden === r.all, JSON.stringify(r));
  return Object.fromEntries(all.map((r) => [r.track, r]));
}

test("at 1080 px every level is whole and in line, and five boxes fit", async () => {
  const { page, faults } = await open("view=Sound&state=full");
  await inLine(page);
  assert.deepEqual(await problems(page), []);
  const usual = await open("view=Sound");
  assert.equal((await inLine(usual.page)).bass!.shown, 5);
  assert.deepEqual([...faults, ...usual.faults], []);
});

test("boxes that don't fit are “3 more”, which says what failed or is missing, and cables end there", async () => {
  const { page, faults } = await open("view=Sound&state=rows");
  await page.addStyleTag({ content: ".frame { min-width: 0; }" }); // as wide as the view was at 1080 beside the left column
  await page.setViewportSize({ width: 956, height: 900 });
  await settled(page);
  const at = await inLine(page);
  assert.deepEqual(await problems(page), []);
  assert.match(at.lead!.more!.says, /^\d more1 failed$/);
  assert.match(at.lead!.more!.aloud, /on Lead: .*Stutter, failed, switched off, Tremolo$/);
  assert.match(at.lead!.more!.names, /Stutter, Tremolo$/);
  assert.match(at.chords!.more!.says, /^\d more2 not working$/);
  assert.match(at.chords!.more!.aloud, /on Chords: .*Ring mod, failed, switched off, Stereo width, sample missing/);
  assert.match(at.perc!.more!.says, /^\d more1 missing$/);
  assert.equal(at.hats!.more!.says, `${at.hats!.hidden} more`);
  // Every cable that goes down to a box ends on one that's in sight, or on “3 more”.
  const loose = await page.evaluate(() => {
    const boxes = [...document.querySelectorAll(".sound-rows :is([data-node], [data-nodes])")].map((e) => e.getBoundingClientRect());
    return [...document.querySelectorAll<SVGPathElement>(".sound-rows .cable")].filter((c) => {
      const p = c.getPointAtLength(c.getTotalLength());
      return !boxes.some((r) => Math.abs(r.top - p.y) < 6 && p.x >= r.left && p.x <= r.right);
    }).length;
  });
  assert.equal(loose, 0);
  assert.deepEqual(faults, []);
});

test("every hidden box is reached through “3 more”, by mouse and by keyboard, and the number follows the boxes", async () => {
  const { page, faults } = await open("view=Sound&state=rows"), row = page.getByRole("group", { name: "Lead: sound" }), more = row.getByRole("button", { name: /more on Lead/ });
  const patch = page.locator(".patch"), held = () => page.evaluate(() => `${document.activeElement?.closest(".patch") ? "patch " : ""}${document.activeElement?.querySelector("b")?.textContent}`);
  const before = (await inLine(page)).lead!, first = before.more!.names.split(", ")[0]!;
  await more.click();
  assert.equal(await patch.getByRole("button", { name: new RegExp(`^${first}`) }).getAttribute("aria-pressed"), "true");
  assert.equal(await held(), `patch ${first}`);
  assert.equal(await more.getAttribute("aria-pressed"), "true", "it has the mark of the box that's chosen");
  // By keyboard: along the row to the end, then Enter.
  await row.locator("[data-item]").first().focus();
  await page.keyboard.press("End");
  assert.equal(await held(), `${before.hidden} more`);
  await page.keyboard.press("ArrowLeft");
  assert.equal(await row.locator("[data-node]").last().evaluate((e) => e.contains(document.activeElement)), true, "no hidden box on the way");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  await settled(page);
  assert.equal(await held(), `patch ${first}`);
  // One more box: the number follows, and the keyboard keeps its place.
  const kept = row.locator("[data-node] button").first(), name = await kept.locator("b").textContent();
  await kept.focus();
  await page.keyboard.press("ControlOrMeta+d");
  await settled(page);
  const after = (await inLine(page)).lead!;
  assert.equal(after.all, before.all + 1);
  assert.equal(await held(), name);
  // The box it's on goes into “more”: the keyboard goes there.
  await row.locator("[data-node] button").last().focus();
  await page.addStyleTag({ content: '[aria-label="Lead: sound"] { margin-right: 120px; }' }); // as when boxes before it need the room
  await settled(page);
  assert.equal(await held(), `${(await inLine(page)).lead!.hidden} more`);
  // And with room for all of them it isn't there.
  await page.setViewportSize({ width: 2400, height: 900 });
  await settled(page);
  assert.equal(await page.locator("[data-nodes]").count(), 0);
  assert.deepEqual(faults, []);
});

test("renaming the last box of a full row keeps it in sight, with its field open", async () => {
  const { page, faults } = await open("view=Sound&state=rows"), row = page.getByRole("group", { name: "Bass: sound" }), last = row.locator("[data-node] button").last();
  await last.focus();
  await page.keyboard.press("ControlOrMeta+r");
  await settled(page);
  const field = page.getByRole("textbox", { name: "Name of Compressor" });
  assert.equal(await field.count() && await field.evaluate((e) => e === document.activeElement), true);
  await page.keyboard.press("Escape");
  await settled(page);
  assert.equal(await last.evaluate((e) => e === document.activeElement && e.textContent), "Compressor");
  assert.deepEqual(faults, []);
});

test("the name field of a cut box is wide enough to read, and renaming moves no box", async () => {
  const { page, faults } = await open("view=Sound&state=rows");
  const cut = await page.locator(".sound-row [data-node] button").evaluateAll((all) => all.findIndex((b) => { const name = b.querySelector("b")!; return name.scrollWidth > name.clientWidth && b.getBoundingClientRect().width < 80; }));
  assert.ok(cut >= 0, "a box is cut");
  const lefts = () => page.locator(".sound-row [data-box]").evaluateAll((all) => all.map((e) => e.getBoundingClientRect().left));
  const was = await lefts();
  await page.locator(".sound-row [data-node] button").nth(cut).focus();
  await page.keyboard.press("ControlOrMeta+r");
  const field = page.locator(".sound-row [data-node] .rename");
  await field.waitFor();
  await settled(page);
  assert.ok((await field.boundingBox())!.width >= 140);
  assert.deepEqual(await lefts(), was);
  await page.keyboard.press("Escape");
  await field.waitFor({ state: "detached" });
  assert.deepEqual(faults, []);
});

test("a muted track says so beside its level, which can still be changed", async () => {
  const { page, faults } = await open("view=Sound&state=rows"), row = page.locator(".sound-row", { has: page.getByRole("group", { name: "Hats: sound" }) });
  const mute = row.getByRole("button", { name: "Mute Hats" }), level = row.getByRole("slider", { name: "Hats level" });
  assert.equal(await mute.textContent(), "Muted");
  const short = (await level.boundingBox())!.width, was = await level.getAttribute("aria-valuetext");
  await level.press("ArrowUp");
  assert.notEqual(await level.getAttribute("aria-valuetext"), was);
  await mute.click();
  await settled(page);
  assert.equal(await mute.count(), 0);
  assert.ok((await level.boundingBox())!.width > short);
  assert.equal(await level.evaluate((e) => e === document.activeElement), true);
  await inLine(page);
  assert.deepEqual(faults, []);
});

test("a box’s menu moves, duplicates and removes it from the keyboard, and the keyboard goes where the box went", async () => {
  const { page, faults } = await open("view=Sound&pretend"), row = page.getByRole("group", { name: "Bass: sound" });
  // Bass is Saw and Filter. A Compressor and a Stutter after them make three effects.
  const [filter, compressor, stutter] = await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()];
    const filter = all.find((t) => t.kind === "node" && t.name === "Filter")!, out = all.find((t) => t.kind === "cable" && t.from === filter.id)!;
    const of = (filter as unknown as { in: never }).in, to = (out as unknown as { to: never }).to;
    // Saw stands in for a sampler. With a recording its box says nothing more, so the row has room for all of them.
    const saw = all.find((t) => t.kind === "node" && t.name === "Saw")!.id as never;
    p.by("a1", { make: { id: "?r", kind: "sample", name: "Rain", file: "r.wav", rate: 48000, frames: 48000, channels: 1 } });
    const rain = [...p.song.values()].find((t) => t.kind === "sample" && t.name === "Rain")!.id as never;
    p.by("a1", { make: { id: "?l", kind: "entry", in: saw, list: "samples", order: 1, set: { sample: { id: rain } } } });
    p.by("a1", { make: { id: "?c", kind: "node", in: of, is: "compressor", name: "Compressor", on: true, x: 0, y: 0 } }, { make: { id: "?s", kind: "node", in: of, is: "stutter", name: "Stutter", on: true, x: 0, y: 0 } });
    const [c, s] = ["Compressor", "Stutter"].map((name) => [...p.song.values()].find((t) => t.kind === "node" && t.name === name)!.id as never);
    p.by("a1", { set: out.id as never, field: "to", now: c! }, { make: { id: "?w1", kind: "cable", from: c!, to: s!, into: "sound" } }, { make: { id: "?w2", kind: "cable", from: s!, to, into: "sound" } });
    return [filter.id as string, c! as string, s! as string];
  });
  await settled(page);
  const box = (name: string) => row.getByRole("button", { name: new RegExp(`^${name}(,|$)`) }), menu = page.getByRole("menu");
  const held = () => page.evaluate(() => document.activeElement?.querySelector("b")?.textContent);
  const close = async () => { await page.keyboard.press("Escape"); await menu.waitFor({ state: "detached" }); };
  const items = async (name: string) => {
    await box(name).focus();
    await page.keyboard.press("ControlOrMeta+Enter");
    await menu.waitFor();
    const all = await menu.getByRole("menuitem").evaluateAll((all) => all.map((e) => `${e.children[1]!.textContent}${e.hasAttribute("data-cannot") ? ` (${e.getAttribute("title")})` : ""}`));
    return all.filter((x) => /Duplicate|Move|Remove/.test(x));
  };
  assert.deepEqual(await items("Filter"), ["Duplicate", "Move earlier (It’s first already.)", "Move later", "Remove"]);
  assert.deepEqual(await problems(page), []);
  await close();
  assert.deepEqual(await items("Compressor"), ["Duplicate", "Move earlier", "Move later", "Remove"]);
  await close();
  assert.deepEqual(await items("Stutter"), ["Duplicate", "Move earlier", "Move later (It’s last already.)", "Remove"]);
  await close();
  assert.deepEqual(await items("Saw"), ["Duplicate", "Remove"], "a source has no place in the order");
  await close();
  /** Chooses one in a box’s menu with the keyboard. `did`: what the pretend program then does. */
  const choose = async (name: string, item: string, did: unknown = []) => {
    await page.evaluate((did) => { (window as unknown as Its).pretend.acts = { did: did as never, ids: { "?copy": "n900" as never } }; }, did);
    await items(name);
    await menu.getByRole("menuitem", { name: item }).focus();
    const sent = await page.evaluate(() => (window as unknown as Its).pretend.changes.length);
    await page.keyboard.press("Enter");
    // The program has it, and has answered.
    await page.waitForFunction((sent) => (window as unknown as Its).pretend.changes.length > sent && !(window as unknown as Its).pretend.acts, sent);
    await settled(page);
    return page.evaluate(() => (window as unknown as Its).pretend.changes.flatMap((m) => ("steps" in m ? m.steps : [])).at(-1));
  };
  assert.deepEqual(await choose("Compressor", "Move earlier"), { do: "move_node", id: filter, after: compressor });
  assert.equal(await held(), "Compressor");
  /** The cable from one node, as dawai has it, and a change to where one of its ends is. */
  const cable = (from: string) => page.evaluate((from) => [...(window as unknown as Its).pretend.song.values()].find((t) => t.kind === "cable" && t.from === from)! as { id: string; to: string }, from);
  const end = (of: { id: string }, field: "from" | "to", now: string) => ({ set: of.id, field, now });
  const [one, two, three] = [await cable(filter!), await cable(compressor!), await cable(stutter!)];
  assert.deepEqual(await choose("Compressor", "Move later", [end(one, "to", stutter!), end(two, "from", stutter!), end(two, "to", compressor!), end(three, "from", compressor!)]), { do: "move_node", id: compressor, after: stutter });
  assert.deepEqual(await row.locator("[data-box] b").allTextContents(), ["Saw", "Filter", "Stutter", "Compressor"]);
  assert.equal(await held(), "Compressor", "it stays on the box that was moved");
  const copy = { id: "n900", kind: "node", in: await page.evaluate((id) => ((window as unknown as Its).pretend.song.get(id as never) as { in: string }).in, filter), is: "filter", name: "Filter 2", on: true, x: 0, y: 0 };
  assert.deepEqual(await choose("Filter", "Duplicate", [{ made: copy }, end(one, "from", "n900"), { made: { id: "w900", kind: "cable", from: filter, to: "n900", into: "sound" } }]), { do: "copy_node", as: "?copy", id: filter });
  assert.equal(await held(), "Filter 2");
  await page.locator(".notice", { hasText: "Duplicated Filter as Filter 2." }).waitFor();
  const gone = await page.evaluate((id) => (window as unknown as Its).pretend.song.get(id as never), stutter);
  const [before, after] = [await cable("n900"), await cable(stutter!)];
  assert.deepEqual(await choose("Stutter", "Remove", [end(before, "to", after.to), { gone: after }, { gone }]), { do: "take_out", id: stutter });
  assert.equal(await held(), "Filter 2", "the box before the one that went");
  await page.locator(".notice", { hasText: "Removed Stutter." }).waitFor();
  // The Sound tab has the same menu on its boxes.
  await box("Compressor").click();
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: /’s sound/ }).click();
  const inTab = page.locator(".patch").getByRole("button", { name: /^Compressor/ }).first();
  await inTab.focus();
  await page.keyboard.press("ControlOrMeta+Enter");
  await menu.waitFor();
  assert.equal(await menu.getByRole("menuitem", { name: "Move later" }).count(), 1);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a box’s menu opens again at once after it was closed", async () => {
  const { page, faults } = await open("view=Sound&pretend");
  const saw = page.getByRole("group", { name: "Bass: sound" }).getByRole("button", { name: /^Saw(,|$)/ });
  await saw.focus();
  await page.keyboard.press("ControlOrMeta+Enter");
  await page.getByRole("menu").waitFor();
  // The browser reports a closed popover a little later, and the key can be quicker than that. So it's pressed from the page,
  // with nothing but React in between.
  await saw.evaluate(async (box) => {
    document.querySelector<HTMLElement>("[role=menu]:popover-open")!.hidePopover();
    for (let i = 0; i < 5; i++) await null;
    box.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", code: "Enter", ctrlKey: true, bubbles: true }));
  });
  await settled(page);
  assert.equal(await page.getByRole("menu").count(), 1);
  await page.keyboard.press("Escape");
  await page.getByRole("menu").waitFor({ state: "detached" });
  assert.equal(await saw.evaluate((box) => box === document.activeElement), true, "the keyboard is back on the box");
  assert.deepEqual(faults, []);
});
