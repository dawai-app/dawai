// A box's menu moves it into a Notes box of its track, or out of the one it's in, and says what that did.
import assert from "node:assert/strict";
import { test } from "node:test";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import type { Its } from "./pretending.ts";

const gallery = theGallery();

test("a box goes into a Notes box and out again from its menu, and what stops working is said", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend");
  await page.setViewportSize({ width: 1080, height: 900 });
  await settled(page);
  // Bass is Saw and Filter. A Notes box beside them, a Reverb, and a Compressor that the Filter triggers.
  const ids = await page.evaluate(() => {
    const p = (window as unknown as Its).pretend, named = (name: string) => [...p.song.values()].find((t) => t.kind === "node" && t.name === name)!;
    const filter = named("Filter"), track = (filter as unknown as { in: never }).in;
    const node = (id: `?${string}`, is: string, name: string) => ({ make: { id, kind: "node" as const, in: track, is, name, on: true, x: 0, y: 0 } });
    p.by("a1", node("?v", "notes", "Voice"), node("?r", "reverb", "Reverb"), node("?c", "compressor", "Compressor"));
    const [voice, reverb, compressor] = ["Voice", "Reverb", "Compressor"].map((name) => named(name).id as never);
    const out = [...p.song.values()].find((t) => t.kind === "cable" && t.from === filter.id)! as unknown as { id: never; to: never };
    // Filter, Reverb and Compressor in a line, with a Saw in the box beside them.
    p.by("a1", { make: { id: "?s", kind: "node", in: voice!, is: "saw", name: "Saw 2", on: true, x: 0, y: 0 } });
    p.by("a1", { set: out.id, field: "to", now: reverb! },
      { make: { id: "?w1", kind: "cable", from: reverb!, to: compressor!, into: "sound" } },
      { make: { id: "?w2", kind: "cable", from: compressor!, to: out.to, into: "sound" } },
      { make: { id: "?w3", kind: "cable", from: named("Saw 2").id as never, to: voice!, into: "out" } },
      { make: { id: "?w4", kind: "cable", from: voice!, to: out.to, into: "sound" } },
      { make: { id: "?w", kind: "cable", from: filter.id as never, to: compressor!, into: "trigger" } });
    const trigger = [...p.song.values()].find((t) => t.kind === "cable" && t.from === filter.id && t.into === "trigger")!;
    return { filter: filter.id as string, voice: named("Voice").id as string, track: track as string, trigger: trigger.id as string };
  });
  await settled(page);
  const row = page.getByRole("group", { name: "Bass: sound" }), menu = page.getByRole("menu");
  const items = async (name: string) => {
    await row.getByRole("button", { name: new RegExp(`^${name}(,|$)`) }).focus();
    await page.keyboard.press("ControlOrMeta+Enter");
    await menu.waitFor();
    const all = await menu.getByRole("menuitem").evaluateAll((all) => all.map((e) => `${e.children[1]!.textContent}${e.hasAttribute("data-cannot") ? ` (${e.getAttribute("title")})` : ""}`));
    return all.filter((x) => /^Move (into|out)/.test(x));
  };
  const close = async () => { await page.keyboard.press("Escape"); await menu.waitFor({ state: "detached" }); };
  /** Chooses one in the open menu. `did`: what the pretend program then does. */
  const choose = async (item: string, did: unknown, outcome?: unknown) => {
    await page.evaluate(([did, outcome]) => { (window as unknown as Its).pretend.acts = { did: did as never, ids: {}, outcome: outcome as never }; }, [did, outcome]);
    await menu.getByRole("menuitem", { name: item }).focus();
    const sent = await page.evaluate(() => (window as unknown as Its).pretend.changes.length);
    await page.keyboard.press("Enter");
    await page.waitForFunction((sent) => (window as unknown as Its).pretend.changes.length > sent && !(window as unknown as Its).pretend.acts, sent);
    await settled(page);
    return page.evaluate(() => (window as unknown as Its).pretend.changes.flatMap((m) => ("steps" in m ? m.steps : [])).at(-1));
  };
  assert.deepEqual(await items("Reverb"), ["Move into Voice (Reverb works on the whole track, so not in a Notes box.)"]);
  assert.deepEqual(await problems(page), []);
  await close();
  assert.deepEqual(await items("Filter"), ["Move into Voice"]);
  const gone = await page.evaluate((id) => (window as unknown as Its).pretend.song.get(id as never), ids.trigger);
  const did = [{ set: ids.filter, field: "in", was: ids.track, now: ids.voice }, { gone }];
  assert.deepEqual(await choose("Move into Voice", did, { cleared: [{ id: ids.trigger }] }), { do: "move_node", id: ids.filter, in: ids.voice });
  await page.locator(".notice", { hasText: "Moved Filter into Voice. Only Voice goes through it now. Filter no longer triggers Compressor." }).waitFor();
  // The Sound tab has the same menu, also for what's in a box.
  await row.getByRole("button", { name: /^Voice(,|$)/ }).click();
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: /’s sound/ }).click();
  await page.locator(".patch").getByRole("button", { name: /^Filter(,|$)/ }).first().focus();
  await page.keyboard.press("ControlOrMeta+Enter");
  await menu.waitFor();
  assert.deepEqual(await choose("Move out of Voice", [{ set: ids.filter, field: "in", was: ids.voice, now: ids.track }]), { do: "move_node", id: ids.filter, after: ids.voice });
  await page.locator(".notice", { hasText: "Moved Filter out of Voice." }).waitFor();
  assert.deepEqual(faults, []);
});
