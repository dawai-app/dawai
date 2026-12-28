// A rack in the graphs, on the window with a program that stands in for dawai.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import type { Id } from "../link/records.ts";
import { mastered, racked, unjoined } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { settled, theGallery } from "./open.ts";
import { answered, says, type Its } from "./pretending.ts";

const gallery = theGallery(), ids = racked();
const rack = (page: Page, id: string) => page.locator(`section[data-rack][data-box-id="${id}"]`);
const device = (page: Page, id: string) => page.locator(`[data-part="chain"][data-box-id="${id}"]`);
const asked = (page: Page) => page.evaluate(() => (window as unknown as Its).pretend.heard.flatMap((m) => (m.is === "edit" ? m.steps : m.is === "turn" ? m.all : [])));
const focused = (page: Page) => page.evaluate(() => document.activeElement?.closest("[data-box-id]")?.getAttribute("data-box-id"));
/** A menu's key on the rack's name. */
const key = async (page: Page, id: string, press: string) => {
  await rack(page, id).locator(".rack-name").focus();
  await page.keyboard.press(press);
  await answered(page);
};

test("folded and open in the large graph, its knobs turn, and its menu works from the keyboard", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  const growl = rack(page, ids.growl);
  await growl.waitFor();
  assert.equal(await growl.locator(".rack-inside").innerText(), "EQ, Echo");
  assert.equal(await device(page, ids.eq).count(), 0, "folded, its devices aren't drawn by themselves");
  assert.deepEqual(await problems(page), []);
  await growl.getByRole("button", { name: "Open Growl" }).click();
  await settled(page);
  assert.equal(await growl.locator('[data-part="chain"]').count(), 2, "open, they're inside the frame");
  assert.equal(await page.locator(`.macro[data-macro="${ids.dirt}"]`).count(), 0, "a rack's knob isn't pinned");
  // Its knob turns.
  await growl.getByRole("slider", { name: "Dirt" }).focus();
  await page.keyboard.press("ArrowUp");
  await answered(page);
  assert.ok((await asked(page)).some((s) => "set" in s && s.set === ids.dirt && s.field === "set.value"));
  assert.deepEqual(await problems(page), []);
  // Enter folds it again.
  await key(page, ids.growl, "Enter");
  assert.equal(await device(page, ids.eq).count(), 0);
  await key(page, ids.growl, "Meta+r");
  await page.keyboard.type("Snarl");
  await page.keyboard.press("Enter");
  await answered(page);
  assert.deepEqual((await asked(page)).at(-1), { set: ids.growl, field: "name", now: "Snarl" });
  await key(page, ids.growl, "Meta+d");
  assert.deepEqual((await asked(page)).at(-1), { do: "copy_rack", as: "?copy", id: ids.growl });
  await page.evaluate(({ growl, eq, echo }) => {
    const p = (window as unknown as Its).pretend, gone = [...p.song.values()].filter((t) => [growl, eq, echo].includes(t.id) || (t.kind === "cable" && [eq, echo].some((id) => t.from === id || t.to === id)));
    p.acts = { did: gone.map((one) => ({ gone: one })) };
  }, ids);
  await key(page, ids.growl, "Backspace");
  await says(page, "Removed Snarl and the 2 devices in it.");
  assert.equal(await growl.count(), 0);
  assert.equal(await focused(page), ids.filter, "the keyboard goes to the device before");
  assert.deepEqual(faults, []);
});

test("in the low graph it shows a failed device inside, and what an agent removes there", async () => {
  const { page, faults } = await gallery.open(`view=Clips&pretend=racks&selected=${ids.bass}&tab=sound`);
  const growl = rack(page, ids.growl);
  await growl.waitFor();
  await page.evaluate((eq) => (window as unknown as Its).pretend.fails(eq), ids.eq);
  await growl.getByText("Failed, switched off").waitFor();
  assert.deepEqual(await problems(page), []);
  await page.evaluate(({ bass, echo, duck, eq }) => {
    const p = (window as unknown as Its).pretend, cables = [...p.song.values()].flatMap((t) => (t.kind === "cable" && (t.from === echo || t.to === echo) ? [t] : []));
    p.say({ is: "waiting", waiting: (p.waiting = [{ number: p.number + 1, who: "a2", title: "removed Echo", tracks: [bass], cue: false, asked: "bar", lands: { at: 76, running: p.playback.place.running + 35.5 }, held: false, needs: [], loading: [] }]) });
    p.by("a2", ...cables.map((c) => ({ remove: c.id })), { remove: echo }, { make: { id: "?c", kind: "cable", from: eq, to: duck } });
  }, ids);
  await growl.getByText("Echo: Goes at bar 20").waitFor();
  assert.deepEqual(await problems(page), []);
  await growl.getByRole("button", { name: "Open Growl" }).click();
  await settled(page);
  assert.equal(await growl.locator(".node.going").count(), 1, "open, it's still in its place");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("in the whole song a rack is one device, and pressing it goes to its track", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  await page.getByRole("tab", { name: "Whole song" }).click();
  const card = page.locator(`.song-card [data-box-id="${ids.glue}"]`);
  await card.waitFor();
  assert.equal(await page.locator(`.song-card [data-node]`).count(), 3, "only Saw, Filter and Duck are devices of their own");
  assert.deepEqual(await problems(page), []);
  await card.locator("[data-item]").click();
  await rack(page, ids.glue).waitFor();
  assert.equal(await focused(page), ids.glue);
  assert.deepEqual(faults, []);
});

/** What the pretend dawai answers the next action with: it knows no music, so it's told what the switch comes to. */
const comesTo = (page: Page, id: Id, on: boolean) => page.evaluate(({ id, on }) => {
  (window as unknown as Its).pretend.acts = { did: [{ set: id, field: "on", was: on ? false : undefined, now: on ? undefined : false }] };
}, { id, on });

test("the whole rack is switched off and on, folded, open and from its menu in the whole song", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  const growl = rack(page, ids.growl), button = growl.getByRole("button", { name: "Growl on" });
  await button.waitFor();
  assert.deepEqual([await button.innerText(), await button.getAttribute("aria-pressed")], ["On", "true"]);
  await comesTo(page, ids.growl, false);
  await button.focus();
  await page.keyboard.press("Enter");
  await answered(page);
  assert.deepEqual((await asked(page)).at(-1), { do: "switch_rack", id: ids.growl, on: false });
  assert.deepEqual([await button.innerText(), await button.getAttribute("aria-pressed")], ["Off", "false"]);
  assert.match((await growl.locator(".rack-name").getAttribute("aria-label"))!, /, rack, Off,/);
  assert.deepEqual(await problems(page), []);
  await growl.getByRole("button", { name: "Open Growl" }).click();
  await settled(page);
  assert.equal(await growl.locator('[data-part="chain"] .node.idle').count(), 0, "what's inside keeps its own switch");
  const stepsBack = page.locator(".patch .cables path.sound.faded");
  await stepsBack.first().waitFor({ state: "attached" });
  assert.deepEqual(await problems(page), []);
  await comesTo(page, ids.growl, true);
  await button.click();
  await answered(page);
  assert.deepEqual((await asked(page)).at(-1), { do: "switch_rack", id: ids.growl, on: true });
  assert.equal(await button.innerText(), "On");
  assert.equal(await stepsBack.count(), 0, "on again, its cables are as bright as the others");

  await page.getByRole("tab", { name: "Whole song" }).click();
  const card = page.locator(`.song-card [data-box-id="${ids.glue}"]`);
  await card.waitFor();
  await comesTo(page, ids.glue, false);
  await card.locator("[data-item]").focus();
  await page.keyboard.press("0");
  await answered(page);
  assert.deepEqual((await asked(page)).at(-1), { do: "switch_rack", id: ids.glue, on: false });
  await card.getByText("Off").waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("in the low graph the rack's switch says why dawai refuses", async () => {
  const { page, faults } = await gallery.open(`view=Clips&pretend=racks&selected=${ids.bass}&tab=sound`);
  const button = rack(page, ids.growl).getByRole("button", { name: "Growl on" });
  await button.waitFor();
  await page.evaluate(() => { (window as unknown as Its).pretend.refusal = { wrong: "what comes into Growl would be heard twice, and louder", fix: "Take out the split first" }; });
  await button.click();
  await answered(page);
  await says(page, "“Growl” wasn’t switched off. what comes into Growl would be heard twice, and louder. Take out the split first.");
  assert.equal(await button.innerText(), "On");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

/** Takes hold of a device by its name and holds it over a spot, `side` of the way along another thing. */
const hold = async (page: Page, what: ReturnType<typeof device>, over: ReturnType<typeof device>, side: number) => {
  const from = (await what.locator(".node > [data-item]").boundingBox())!, to = (await over.boundingBox())!;
  await page.mouse.move(from.x + 12, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width * side, to.y + 14, { steps: 4 });
  await page.locator(".move-line").waitFor();
};
const lineAt = async (page: Page) => (await page.locator(".move-line").boundingBox())!.x;
/** Lets go, and gives the last step asked for. The pretend song stays as it was. */
const drop = async (page: Page) => {
  await page.evaluate(() => { (window as unknown as Its).pretend.acts = { did: [], ids: {} }; });
  await page.mouse.up();
  await page.waitForFunction(() => !(window as unknown as Its).pretend.acts);
  return (await asked(page)).at(-1);
};

test("a device moves past a folded rack and within an open one, by mouse and keyboard", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  const growl = rack(page, ids.growl);
  await growl.waitFor();
  const frame = async () => (await growl.boundingBox())!;
  // Dropped just before a folded rack, the line stands left of it, and just after, the device is out of it.
  await hold(page, device(page, ids.duck), growl, 0.1);
  assert.ok((await lineAt(page)) < (await frame()).x);
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(await drop(page), { do: "move_node", id: ids.duck, after: ids.filter });
  await hold(page, device(page, ids.filter), device(page, ids.duck), 0.05);
  assert.deepEqual(await drop(page), { do: "move_node", id: ids.filter, after: ids.echo });
  // Option with an arrow steps over the whole rack.
  await page.evaluate(() => { (window as unknown as Its).pretend.acts = { did: [], ids: {} }; });
  await device(page, ids.duck).locator(".node > [data-item]").focus();
  await page.keyboard.press("Alt+ArrowLeft");
  await page.waitForFunction(() => !(window as unknown as Its).pretend.acts);
  assert.deepEqual((await asked(page)).at(-1), { do: "move_node", id: ids.duck, after: ids.filter });
  // Open: a device can be put between two of its own.
  await growl.getByRole("button", { name: "Open Growl" }).click();
  await settled(page);
  await hold(page, device(page, ids.duck), device(page, ids.echo), 0.1);
  assert.ok((await lineAt(page)) > (await frame()).x);
  assert.deepEqual(await drop(page), { do: "move_node", id: ids.duck, after: ids.eq });
  // Before the first of them is before the frame.
  await hold(page, device(page, ids.duck), device(page, ids.eq), 0.1);
  assert.ok((await lineAt(page)) < (await frame()).x);
  assert.deepEqual(await drop(page), { do: "move_node", id: ids.duck, after: ids.filter });
  assert.deepEqual(faults, []);
});

test("at 60 % a folded rack is only its name, and an open one's devices are", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  const growl = rack(page, ids.growl);
  await growl.waitFor();
  await page.getByRole("button", { name: "Zoom out" }).click();
  await page.locator(".patch[data-far]").waitFor();
  await settled(page);
  assert.equal(await growl.locator(".knob, .rack-inside, .rack-switch").count(), 0);
  assert.deepEqual(await problems(page), []);
  await growl.getByRole("button", { name: "Open Growl" }).click();
  await settled(page);
  assert.equal(await growl.locator(".knob").count(), 0);
  assert.equal(await growl.locator('[data-part="chain"]').count(), 2);
  assert.deepEqual(await problems(page), []);
  await page.getByRole("button", { name: "Zoom in" }).click();
  await growl.getByRole("slider", { name: "Dirt" }).waitFor();
  assert.deepEqual(faults, []);
});

const bar = (page: Page) => page.locator(".about-bar.ask");
const cables = (page: Page) => page.locator(".patch .cables path.control").count();
/** What dawai comes to when it's asked for a knob. */
const makesKnob = (page: Page, knob: Id) => page.evaluate(({ knob, bass, growl }) => {
  (window as unknown as Its).pretend.acts = { did: [{ made: { id: knob, kind: "node", in: bass, is: "macro", name: "Knob 1", on: true, rack: growl } }], ids: { "?knob": knob } };
}, { knob, bass: ids.bass, growl: ids.growl });
const menu = async (page: Page, on: ReturnType<typeof device>, item: string) => {
  await on.click({ button: "right" });
  await page.getByRole("menuitem", { name: item }).click();
  await answered(page);
};

test("+ Knob makes a knob, and knobs inside the rack are then mapped to it, by keyboard", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  const growl = rack(page, ids.growl);
  await growl.waitFor();
  // Filter is put in the rack too, so there are two things to map.
  await page.evaluate(({ filter, growl }) => (window as unknown as Its).pretend.by("a2", { set: filter, field: "rack", now: growl }), ids);
  // "Add a knob" in a folded rack's menu opens it.
  await makesKnob(page, "n901");
  await menu(page, growl.locator(".rack-name"), "Add a knob");
  await bar(page).getByText("Map Knob 1: click a knob.").waitFor();
  assert.equal(await growl.getByRole("button", { name: "Fold Growl" }).count(), 1);
  await bar(page).getByRole("button", { name: "Cancel" }).click();
  assert.equal(await bar(page).count(), 0);
  const was = await cables(page);
  await page.evaluate(() => (window as unknown as Its).pretend.by("a2", { remove: "n901" }));
  // By keyboard, from "+ Knob": the keyboard goes to a knob that can be picked.
  await makesKnob(page, "n902");
  await growl.getByRole("button", { name: "Add a knob" }).press("Enter");
  await bar(page).getByText("Map Knob 1: click a knob.").waitFor();
  await answered(page);
  assert.equal(await focused(page), ids.filter);
  assert.equal(await device(page, ids.duck).locator(".knob[data-pick=can]").count(), 0);
  assert.equal(await growl.locator(`[data-rack-knob="${ids.dirt}"] .knob`).getAttribute("data-pick"), "cannot");
  assert.deepEqual(await problems(page), []);
  // Outside the rack, it says why not.
  await page.locator(".graph-end .level .slot").first().click({ force: true });
  await bar(page).getByText("Only knobs in this rack.").waitFor();
  // The first one mapped names the knob, and picking goes on.
  await device(page, ids.filter).getByRole("slider", { name: "Cutoff" }).press("Enter");
  await answered(page);
  await bar(page).getByText("Map Cutoff: click a knob.").waitFor();
  await growl.getByRole("slider", { name: "Cutoff" }).first().waitFor();
  await device(page, ids.eq).getByRole("slider", { name: "Bass" }).press("Enter");
  await answered(page);
  await bar(page).getByRole("button", { name: "Done" }).waitFor();
  assert.equal(await cables(page), was + 2);
  assert.deepEqual(await problems(page), []);
  await page.keyboard.press("Escape");
  await answered(page);
  assert.equal(await bar(page).count(), 0);

  // What it moves is taken off again from its menu, which asks which when there are several.
  const knob = growl.locator('[data-rack-knob="n902"] [role=slider]');
  await menu(page, knob, "Disconnect");
  await page.getByRole("menuitem", { name: /EQ bass/i }).click();
  await answered(page);
  assert.equal(await cables(page), was + 1);
  // And from the device's side.
  await menu(page, device(page, ids.filter).getByRole("slider", { name: "Cutoff" }), "Disconnect");
  // Energy moves it too, so it asks which.
  await page.getByRole("menu", { name: "Disconnect" }).getByRole("menuitem", { name: "Cutoff" }).press("Enter");
  await answered(page);
  assert.equal(await cables(page), was);
  await menu(page, knob, "Rename");
  await page.keyboard.type("Bite");
  await page.keyboard.press("Enter");
  await answered(page);
  assert.deepEqual((await asked(page)).at(-1), { set: "n902", field: "name", now: "Bite" });
  await menu(page, knob, "Map to…");
  await page.mouse.move(0, 0); // over a knob the bar says what a click does
  await bar(page).getByText("Map Bite: click a knob.").waitFor();
  // One pick ends it.
  await device(page, ids.eq).getByRole("slider", { name: "Bass" }).click();
  await answered(page);
  assert.equal(await bar(page).count(), 0);
  assert.equal(await cables(page), was + 1);
  await menu(page, knob, "Remove");
  assert.equal(await knob.count(), 0);
  assert.equal(await cables(page), was);
  assert.equal(await growl.locator(".rack-knob [role=slider]:focus").count(), 1, "the keyboard goes to the knob before");
  assert.deepEqual(faults, []);
});

const name = (page: Page, id: string) => page.locator(`[data-part][data-box-id="${id}"] > .node > [data-item]`);
const pressed = (page: Page) => page.locator('[data-part] > .node > [data-item][aria-pressed="true"]').evaluateAll((all) => all.map((x) => x.closest("[data-box-id]")!.getAttribute("data-box-id")));
/** What dawai does when Saw and Filter are grouped. */
const groups = (page: Page) => page.evaluate(({ bass, saw, filter }) => {
  const p = (window as unknown as Its).pretend, set = (id: typeof saw) => ({ set: id, field: "rack", was: undefined, now: "k900" });
  p.acts = { did: [{ made: { id: "k900", kind: "rack", in: bass, name: "Rack" } }, set(saw), set(filter)] as never, ids: { "?rack": "k900" } };
}, ids);

test("devices are selected with Shift and grouped, by the button and by Cmd G", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  await rack(page, ids.growl).waitFor();
  await name(page, ids.saw).click();
  await name(page, ids.filter).click({ modifiers: ["Shift"] });
  assert.deepEqual(await pressed(page), [ids.saw, ids.filter]);
  assert.deepEqual(await problems(page), []);
  await name(page, ids.filter).click({ modifiers: ["Shift"] });
  assert.deepEqual(await pressed(page), [ids.saw], "Shift-click again lets it go");
  await name(page, ids.filter).click({ modifiers: ["Shift"] });
  await groups(page);
  await page.getByRole("button", { name: /Group into rack/ }).click();
  await answered(page);
  assert.deepEqual((await asked(page)).at(-1), { do: "group", as: "?rack", nodes: [ids.saw, ids.filter] });
  await says(page, "2 devices grouped into a rack.");
  assert.equal(await rack(page, "k900").locator('[data-part="chain"]').count(), 2, "a new rack is open");
  assert.equal(await focused(page), "k900");
  assert.deepEqual(await problems(page), []);
  // With the keyboard: "Select" in each menu, Escape lets them go, and Cmd G.
  const select = async (id: string) => {
    await name(page, id).focus();
    await page.keyboard.press("Meta+Enter");
    await page.getByRole("menuitem", { name: "Select" }).press("Enter");
  };
  await select(ids.duck);
  await page.keyboard.press("Escape");
  assert.deepEqual(await pressed(page), []);
  await select(ids.duck);
  assert.deepEqual(await pressed(page), [ids.duck]);
  await name(page, ids.duck).focus();
  const groupings = async () => (await asked(page)).filter((step) => (step as { do?: string }).do === "group").length, before = await groupings();
  await page.keyboard.press("Meta+g");
  await answered(page);
  assert.deepEqual((await asked(page)).at(-1), { do: "group", as: "?rack", nodes: [ids.duck] });
  assert.equal(await groupings(), before + 1, "asked once, though the device's menu has these keys too");
  assert.deepEqual(faults, []);
});

test("ungrouping leaves a knob as a small device, with the menu it had in Pinned", async () => {
  const { page, faults } = await gallery.open(`view=Clips&pretend=racks&selected=${ids.bass}&tab=sound`);
  await rack(page, ids.growl).waitFor();
  assert.equal(await page.locator(`[data-part="control"][data-box-id="${ids.dirt}"]`).count(), 0, "a rack's knob is on the rack");
  await page.evaluate(({ eq, echo, dirt, space, growl }) => {
    const p = (window as unknown as Its).pretend, set = (id: typeof eq) => ({ set: id, field: "rack", was: growl, now: undefined });
    p.acts = { did: [set(dirt), set(eq), set(echo), { gone: p.song.get(space)! }, { gone: p.song.get(growl)! }] as never };
  }, ids);
  await rack(page, ids.growl).locator(".rack-name").focus();
  await page.keyboard.press("Meta+Enter");
  await page.getByRole("menuitem", { name: "Ungroup" }).press("Enter");
  await answered(page);
  assert.deepEqual((await asked(page)).at(-1), { do: "ungroup", id: ids.growl });
  await says(page, "Ungrouped Growl.");
  assert.equal(await focused(page), ids.eq, "the keyboard goes to what was first in it");
  const dirt = page.locator(`[data-part="control"][data-box-id="${ids.dirt}"]`);
  await dirt.getByRole("slider").focus();
  await page.keyboard.press("Meta+Enter");
  const items = await page.getByRole("menuitem").allInnerTexts();
  for (const item of ["Rename", "Map to…", "Fade to…", "Type a value…", "Automation…", "Remove"]) assert.ok(items.some((x) => x.startsWith(item)), `${item} is in ${items}`);
  // "Fade to…" starts at 90 %, as it did in Pinned.
  await page.getByRole("menuitem", { name: "Fade to…" }).press("Enter");
  assert.equal(await page.locator(".fade input").first().inputValue(), "90");
  await page.keyboard.press("Escape");
  // "Map to macro…" on another knob, then this one, which is pressed where it stands in the graph.
  await device(page, ids.filter).getByRole("slider", { name: "Cutoff" }).focus();
  await page.keyboard.press("Meta+Enter");
  await page.getByRole("menuitem", { name: "Map to macro…" }).press("Enter");
  await dirt.getByRole("slider").press("Enter");
  await answered(page);
  assert.equal(await bar(page).count(), 0);
  assert.ok((await asked(page)).some((step) => { const made = (step as { make?: { from?: string; to?: string } }).make; return made?.from === ids.dirt && made.to === ids.filter; }));
  // Last, since it presses Escape, which shuts what's below.
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("on a rack wider than the window, Fold and On/Off stand beside its name", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  await page.setViewportSize({ width: 1280, height: 800 });
  const growl = rack(page, ids.growl);
  await growl.waitFor();
  // Twelve more devices in it, after Echo, and it's off, with a long name.
  await page.evaluate(({ bass, echo, duck, growl }) => {
    const p = (window as unknown as Its).pretend, cable = [...p.song.values()].find((t) => t.kind === "cable" && t.from === echo && t.to === duck)!;
    const more = Array.from({ length: 12 }, (_, n) => `?${n}` as const), row = [echo, ...more, duck];
    p.by("a2", { remove: cable.id }, ...more.map((id, n) => ({ make: { id, kind: "node" as const, in: bass, is: "eq", name: `EQ ${n + 2}`, on: true, rack: growl } })),
      ...row.slice(1).map((to, n) => ({ make: { id: `?c${n}` as const, kind: "cable" as const, from: row[n]!, to } })), { set: growl, field: "on", now: false }, { set: growl, field: "name", now: "Growl with a very long name that goes on and on" });
  }, ids);
  await growl.locator(".rack-fold").click();
  await settled(page);
  assert.ok((await growl.boundingBox())!.width > 1280);
  const name = (await growl.locator(".rack-name").boundingBox())!, fold = (await growl.locator(".rack-fold").boundingBox())!, power = (await growl.locator(".rack-switch").boundingBox())!;
  assert.ok(fold.x - (name.x + name.width) < 16, "Fold is right after the name");
  assert.ok(power.x - (fold.x + fold.width) < 16 && power.x + power.width < 1280, "On/Off is right after Fold, in sight");
  assert.equal(await growl.locator(".rack-switch").innerText(), "Off");
  assert.ok(name.width < 230, "a long name gives way");
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("on Master a rack is one button with its name, in Song's row and in Clips, and pressing it opens it below", async () => {
  const { eq } = mastered();
  for (const view of ["Song", "Clips"]) {
    const { page, faults } = await gallery.open(`view=${view}&pretend=master`), list = page.getByRole("group", { name: "Master’s devices" });
    await list.getByRole("button", { name: "EQ, EQ", exact: true }).waitFor();
    // A second effect after the EQ, and both in a rack. The program gives what's made its own ids.
    const [glue, filter] = await page.evaluate((eq) => {
      const p = (window as unknown as Its).pretend, all = () => [...p.song.values()], out = all().find((t) => t.kind === "cable" && t.from === eq)! as unknown as { id: Id; to: Id };
      p.by("a2", { make: { id: "?r", kind: "rack", in: "main" as Id, name: "Warm glue" } });
      const glue = all().find((t) => t.kind === "rack" && t.name === "Warm glue")!.id as Id;
      p.by("a2", { set: eq, field: "rack", now: glue }, { make: { id: "?f", kind: "node", in: "main" as Id, is: "filter", name: "Filter", on: true, x: 0, y: 0, rack: glue } });
      const filter = all().find((t) => t.kind === "node" && t.is === "filter" && t.in === "main")!.id as Id;
      p.by("a2", { set: out.id, field: "to", now: filter }, { make: { id: "?c", kind: "cable", from: filter, to: out.to, into: "sound" } });
      return [glue, filter] as const;
    }, eq);
    const rack = list.getByRole("button", { name: "Warm glue, rack, with EQ, Filter", exact: true });
    await rack.waitFor();
    assert.deepEqual(await list.getByRole("button").allTextContents(), ["Warm glue", "Limiter"]);
    await settled(page);
    assert.deepEqual(await problems(page), []);
    // A change that waits and adds devices to the rack marks its button, until it lands.
    assert.equal(await rack.getAttribute("class"), "");
    await page.evaluate((filter) => {
      const p = (window as unknown as Its).pretend, lands = { at: 76, running: p.playback.place.running + 35.5 };
      p.say({ is: "waiting", waiting: (p.waiting = [{ number: p.number, who: "a2", title: "added Filter to Master", tracks: ["main"], makes: [filter], cue: false, asked: "bar", lands, held: false, needs: [], loading: [] }]) });
    }, filter);
    // Only some of it is new: its edge stays whole, and it's said which.
    const some = list.locator("button[data-some-new]:not(.coming)", { hasText: "Warm glue" });
    await some.waitFor();
    assert.match((await some.getAttribute("aria-label"))!, /with EQ, Filter, new in it: Filter, [^:]+: bar 20$/);
    await settled(page);
    assert.deepEqual(await problems(page), []);
    await page.evaluate(([eq, filter]) => {
      const p = (window as unknown as Its).pretend;
      p.say({ is: "waiting", waiting: (p.waiting = [{ ...p.waiting[0]!, makes: [eq!, filter] }]) });
    }, [eq, filter] as const);
    await list.locator("button.coming:not([data-some-new])", { hasText: "Warm glue" }).waitFor();
    await page.evaluate(() => { const p = (window as unknown as Its).pretend; p.say({ is: "waiting", waiting: (p.waiting = []) }); });
    await list.locator("button:not(.coming, [data-some-new])", { hasText: "Warm glue" }).waitFor();

    await page.evaluate((glue) => (window as unknown as Its).pretend.by("a2", { set: glue, field: "on", now: false }), glue);
    await list.getByRole("button", { name: "Warm glue, rack, Off, with EQ, Filter", exact: true }).waitFor();
    await page.evaluate((filter) => (window as unknown as Its).pretend.fails(filter), filter);
    const broke = list.getByRole("button", { name: "Warm glue, rack, Failed, switched off, with EQ, Filter", exact: true });
    await broke.waitFor();
    assert.equal(await broke.getAttribute("class"), "bad");
    await settled(page);
    assert.deepEqual(await problems(page), []);

    await broke.click();
    const below = page.locator(`.editor section[data-rack][data-box-id="${glue}"]`);
    await below.waitFor();
    await below.locator('.rack-name[aria-pressed="true"]').waitFor();
    assert.equal(await broke.getAttribute("aria-pressed"), "true");
    // The graph goes away with the rack chosen in it, and the window stays.
    await page.getByRole("tab", { name: view === "Song" ? "Clips" : "Song", exact: true }).click();
    await settled(page);
    await list.waitFor();
    assert.deepEqual(faults, []);
  }
});

test("a rack with a device that isn't joined up stops its frame before the track's level, folded and open", async () => {
  const { bass, duck, added } = unjoined();
  const { page, faults } = await gallery.open("view=Sound&pretend=unjoined"), level = page.locator(".patch [data-mixer]");
  await device(page, added).waitFor();
  const made = await page.evaluate(({ bass, duck, added }) => {
    const p = (window as unknown as Its).pretend;
    p.by("a2", { make: { id: "?r", kind: "rack", in: bass, name: "Glue" } });
    const glue = [...p.song.values()].find((t) => t.kind === "rack" && t.name === "Glue")!.id as Id;
    p.by("a2", { set: duck, field: "rack", now: glue }, { set: added, field: "rack", now: glue });
    return glue;
  }, { bass, duck, added });
  const frame = rack(page, made);
  await frame.getByRole("button", { name: "Glue, rack, with Duck, New filter", exact: true }).waitFor();
  await settled(page);
  assert.equal(await level.count(), 1, "folded, the level is still there");
  assert.equal(await device(page, added).count(), 0, "folded, it's inside");
  assert.deepEqual(await problems(page), []);
  await frame.getByRole("button", { name: "Open Glue" }).click();
  await device(page, added).waitFor();
  await settled(page);
  assert.equal(await frame.locator('[data-part="chain"]').count(), 1, "only what's joined up is in the frame");
  const box = async (of: ReturnType<typeof frame.locator>) => (await of.boundingBox())!;
  const [around, mixer, aside] = [await box(frame), await box(level), await box(device(page, added))];
  assert.ok(around.x + around.width <= mixer.x, "the frame ends before the level");
  assert.ok(aside.x > mixer.x, "the other stands after the level, outside the frame");
  // The bar at the bottom says its name, and then which rack it's in and what's wrong.
  await device(page, added).getByRole("button", { name: /^New filter, Filter, In Glue\. / }).waitFor();
  assert.deepEqual(await problems(page), []);
  assert.deepEqual(faults, []);
});

test("a rack's knob is pinned from its menu, is in the track's colour in Pinned, shows its rack and is unpinned there", async () => {
  const { page, faults } = await gallery.open("view=Sound&pretend=racks");
  const row = page.getByRole("region", { name: "Pinned" }), pinned = row.locator(`.macro[data-macro="${ids.dirt}"]`);
  const choose = async (knob: ReturnType<typeof row.getByRole>, item: string) => {
    await knob.click({ button: "right" });
    await page.getByRole("menuitem", { name: item }).click();
    await answered(page);
  };
  const dirt = rack(page, ids.growl).getByRole("slider", { name: "Dirt" });
  await dirt.waitFor();
  await choose(dirt, "Pin");
  assert.deepEqual((await asked(page)).at(-1), { set: ids.dirt, field: "pinned", now: true });
  await pinned.waitFor();
  await says(page, "Pinned Dirt.");
  assert.equal(await pinned.getAttribute("aria-label"), "Dirt, Growl on Bass");
  const stroke = (at: ReturnType<typeof row.locator>) => at.locator(".face .value").evaluate((e) => getComputedStyle(e).stroke);
  assert.notEqual(await stroke(pinned), await stroke(row.locator(`.macro[data-macro]:not([data-macro="${ids.dirt}"])`).first()), "a macro of the song has no track's colour");
  assert.deepEqual(await problems(page), []);
  // While another macro is mapped, a rack's knob is dim in Pinned, as on its rack, and a press on it maps nothing.
  const other = row.locator(`.macro[data-macro]:not([data-macro="${ids.dirt}"])`).first();
  await other.locator("[popovertarget]").click();
  await page.getByRole("button", { name: "+ Map to…" }).click();
  assert.equal(await pinned.locator(".knob").getAttribute("data-pick"), "cannot");
  const before = (await asked(page)).length;
  await pinned.getByRole("slider", { name: "Dirt" }).click({ force: true }); // it's out of the way while picking
  await answered(page);
  assert.equal((await asked(page)).length, before, JSON.stringify((await asked(page)).at(-1)));
  await page.keyboard.press("Escape");
  // It isn't removed from here, and "Show its rack" goes to the rack, from Song too: in the panel below.
  await page.keyboard.press("1");
  await rack(page, ids.growl).waitFor({ state: "detached" });
  const knob = pinned.getByRole("slider", { name: "Dirt" });
  await knob.click({ button: "right" });
  const items = await page.getByRole("menuitem").allInnerTexts();
  assert.ok(!items.some((i) => i.startsWith("Remove") || i.startsWith("Map to macro")), items.join());
  await page.getByRole("menuitem", { name: "Show its rack" }).click();
  await page.waitForFunction((id) => document.activeElement?.closest("[data-box-id]")?.getAttribute("data-box-id") === id, ids.growl);
  // Unpinned, it's still on its rack.
  await choose(knob, "Unpin");
  assert.deepEqual((await asked(page)).at(-1), { set: ids.dirt, field: "pinned" });
  await pinned.waitFor({ state: "detached" });
  await dirt.waitFor();
  assert.deepEqual(faults, []);
});

// A graph that was asked to show a rack has to be able to go, however it goes: the window once went blank.
test("with a rack or a device in one chosen, the views change and the rack goes, and the window stays", async () => {
  type Ids = typeof ids;
  const goes = (page: Page, view: string) => page.locator(".topbar").getByRole("tab", { name: view, exact: true }).click().then(() => settled(page));
  /** A newer browser answers this with a promise. Here it does in any. */
  const promises = (page: Page) => page.evaluate(() => {
    const was = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = function (this: Element, how?: boolean | ScrollIntoViewOptions) { was.call(this, how); return Promise.resolve(); } as typeof was;
  });
  /** A view with the rack asked for by "Show its rack", which chooses it below or in the graph. */
  const shown = async (view: string) => {
    const opened = await gallery.open(`view=${view}&pretend=racks&selected=${ids.bass}`), { page } = opened;
    await promises(page);
    const knob = page.getByRole("region", { name: "Pinned" }).locator(`.macro[data-macro="${ids.dirt}"]`).getByRole("slider");
    await page.evaluate((dirt) => (window as unknown as Its).pretend.by("a2", { set: dirt, field: "pinned", now: true }), ids.dirt);
    await knob.click({ button: "right" });
    await page.getByRole("menuitem", { name: "Show its rack" }).click();
    await page.waitForFunction((id) => document.activeElement?.closest("[data-box-id]")?.getAttribute("data-box-id") === id, ids.growl);
    return opened;
  };
  const stays = async ({ page, faults }: Awaited<ReturnType<typeof shown>>, after: string) => {
    await settled(page);
    assert.deepEqual(faults, [], after);
    assert.equal(await page.locator(".topbar").count(), 1, after);
  };
  const views = ["Song", "Clips", "Sound"];
  for (const from of views) {
    for (const to of views.filter((v) => v !== from)) {
      const at = await shown(from);
      await goes(at.page, to);
      await stays(at, `from ${from} to ${to}`);
    }
  }
  // A device inside it, chosen after that, through all the views and round again.
  for (const from of views) {
    const at = await shown(from), { page } = at;
    await rack(page, ids.growl).getByRole("button", { name: "Open Growl" }).click();
    await name(page, ids.eq).click();
    for (const to of [...views, ...views].filter((v) => v !== from)) await goes(page, to);
    await stays(at, `a device inside, from ${from}`);
  }
  // From its card in "Whole song", and away three ways.
  for (const [how, leaves] of [
    ["to Clips", (page: Page) => goes(page, "Clips")],
    ["to Song", (page: Page) => goes(page, "Song")],
    ["to another track", (page: Page) => page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name: /^Bass(,|$)/ }).click()],
  ] as const) {
    const at = await gallery.open("view=Sound&pretend=racks"), { page } = at;
    await promises(page);
    await page.getByRole("tab", { name: "Whole song" }).click();
    await page.locator(`.song-card [data-box-id="${ids.glue}"] [data-item]`).click();
    await rack(page, ids.glue).waitFor();
    await leaves(page);
    // The graph that was asked for the rack is gone: the large one, or with another track that rack.
    await (how === "to another track" ? rack(page, ids.glue) : page.locator(".graph-main")).waitFor({ state: "detached" });
    await stays(at, `from its card, ${how}`);
  }
  const takenApart = ({ eq, echo, dirt, space, growl }: Ids) => {
    const p = (window as unknown as Its).pretend, free = [eq, echo, dirt, space].map((id) => ({ set: id, field: "rack", was: growl, now: undefined }));
    p.by("a2", ...free, { remove: growl });
  };
  const removed = ({ filter, eq, echo, duck, dirt, space, growl }: Ids) => {
    const p = (window as unknown as Its).pretend, gone = [eq, echo, dirt, space, growl];
    const cables = [...p.song.values()].filter((t) => t.kind === "cable" && gone.some((id) => t.from === id || t.to === id));
    p.by("a2", ...[...cables.map((c) => c.id), ...gone].map((id) => ({ remove: id as Id })), { make: { id: "?c", kind: "cable", from: filter, to: duck, into: "sound" } });
  };
  for (const [how, does] of [
    ["ungrouped from its menu", async (page: Page) => {
      // The stand-in knows no music, so it's told what "Ungroup" comes to.
      await page.evaluate(({ eq, echo, dirt, space, growl }) => {
        const p = (window as unknown as Its).pretend;
        p.acts = { did: [...[eq, echo, dirt, space].map((id) => ({ set: id, field: "rack", was: growl, now: undefined })), { gone: p.song.get(growl)! }] as never };
      }, ids);
      await key(page, ids.growl, "Meta+Enter");
      await page.getByRole("menuitem", { name: "Ungroup" }).press("Enter");
      await answered(page);
    }],
    ["grouping undone", async (page: Page) => { await page.evaluate(takenApart, ids); }],
    ["removed by an agent", async (page: Page) => { await page.evaluate(removed, ids); }],
    ["another track chosen", async (page: Page) => { await page.getByRole("button", { name: /^Drums(:|$)/ }).first().click(); }],
  ] as const) {
    for (const view of views) {
      const at = await shown(view), { page } = at;
      await does(page);
      // It did happen: otherwise there'd be nothing to see.
      await rack(page, ids.growl).waitFor({ state: "detached" });
      await stays(at, `${how} in ${view}`);
      for (const to of views.filter((v) => v !== view)) await goes(page, to);
      await stays(at, `${how} in ${view}, and then the other views`);
    }
  }
});
