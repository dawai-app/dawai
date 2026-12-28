// A track's devices on its card in the whole song: their menus and names by keyboard, and a muted track.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import type { Its } from "./pretending.ts";
import { wholeSong } from "./wholesong.ts";

const gallery = theGallery();
const open = async (ask: string) => {
  const shown = await gallery.open(ask);
  await shown.page.setViewportSize({ width: 1080, height: 900 });
  await wholeSong(shown.page);
  await settled(shown.page);
  return shown;
};

test("renaming a box on a card keeps it in sight, with its field open", async () => {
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

test("a muted track says so on its card, and a press hears it again", async () => {
  const { page, faults } = await open("view=Sound&state=rows"), card = page.locator(".song-card", { has: page.getByRole("group", { name: "Hats: sound" }) });
  const mute = card.getByRole("button", { name: "Mute Hats" });
  assert.equal(await mute.textContent(), "Muted");
  await mute.click();
  await settled(page);
  assert.equal(await mute.count(), 0);
  assert.equal(await card.locator(".song-head > .track-name").evaluate((e) => e === document.activeElement), true);
  assert.deepEqual(faults, []);
});

test("a box’s menu moves, duplicates and removes it from the keyboard, and the keyboard goes where the box went", async () => {
  const { page, faults } = await open("view=Sound&pretend"), row = page.getByRole("group", { name: "Bass: sound" });
  // Bass is Saw and Filter. A Compressor and a Stutter after them make three effects.
  const [filter, compressor, stutter] = await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, all = [...p.song.values()];
    const filter = all.find((t) => t.kind === "node" && t.name === "Filter")!, out = all.find((t) => t.kind === "cable" && t.from === filter.id)!;
    const of = (filter as unknown as { in: never }).in, to = (out as unknown as { to: never }).to;
    // Saw stands in for a sampler, with a recording.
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
    const all = await menu.getByRole("menuitem").evaluateAll((all) => all.map((e) => `${e.children[1]!.textContent}${e.hasAttribute("data-cannot") ? ` (${e.getAttribute("data-hint")})` : ""}`));
    return all.filter((x) => /Duplicate|Move|Remove/.test(x));
  };
  assert.deepEqual(await items("Filter"), ["Duplicate", "Move earlier (It’s first already.)", "Move later", "Move to…", "Remove"]);
  assert.deepEqual(await problems(page), []);
  await close();
  assert.deepEqual(await items("Compressor"), ["Duplicate", "Move earlier", "Move later", "Move to…", "Remove"]);
  await close();
  assert.deepEqual(await items("Stutter"), ["Duplicate", "Move earlier", "Move later (It’s last already.)", "Move to…", "Remove"]);
  await close();
  assert.deepEqual(await items("Saw"), ["Duplicate", "Move to… (Only effects and whole Notes boxes can move to another track.)", "Remove"], "a source has no place in the order");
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
