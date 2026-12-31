// The small picture on each device in the large graph, on a song with all of them (devices.ts).
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Page } from "playwright";
import { boxed } from "../link/songs.ts";
import { problems } from "../look/check-screen.ts";
import { pictured } from "./devices.ts";
import { settled, theGallery } from "./open.ts";
import { answered, pretend } from "./pretending.ts";

const gallery = theGallery();
const open = (scene = "pictures") => gallery.open(`graph&pretend=${scene}`);
const clean = async (page: Page, where?: string) => { await settled(page); assert.deepEqual(await problems(page), [], where); };
const tile = (page: Page, name: string) => page.getByRole("navigation", { name: "Tracks" }).getByRole("button", { name, exact: true });
const device = (page: Page, name: string) => page.locator('.graph-main [data-box-id] > .node', { has: page.getByRole("button", { name }) }).first();
const picture = (page: Page, name: string) => device(page, name).locator(".device-picture path");
const line = (page: Page, name: string) => picture(page, name).getAttribute("d");
/** Waits until the picture is another than it was. */
const other = async (page: Page, name: string, was: string | null) => page.waitForFunction(([path, was]) => (path as Element).getAttribute("d") !== was, [await picture(page, name).elementHandle(), was] as const);

const TRACKS: [string, string[]][] = [
  ["Bass", ["Saw", "Filter", "Drive", "Compressor", "LFO", "Envelope"]],
  ["Chords", ["Tone", "EQ", "Chorus", "Phaser", "Width"]],
  ["Lead", ["FM pair", "Echo", "Room", "Delay"]],
  ["Drums", ["Kick", "Metal noise", "Noise", "Gate", "Limiter"]],
  ["Strings", ["Pluck", "Grains", "Stutter"]],
];

test("each device has a picture of what its knobs do, at both sizes", async () => {
  const { page, faults } = await open();
  for (const [track, names] of TRACKS) {
    await tile(page, track).click();
    for (const name of names) {
      await device(page, name).waitFor();
      assert.match((await line(page, name)) ?? "", /^M[-\d. MLHVz]+$/, `${name} has a line, with no broken number in it`);
    }
    assert.equal(await page.locator(".graph-main .device-picture").count(), names.length, track);
    for (const [width, height] of [[1440, 900], [1080, 600]] as const) {
      await page.setViewportSize({ width, height });
      await clean(page, `${track} at ${width} x ${height}`);
      // It's inside its device, and above the knobs.
      for (const name of names) {
        const box = (await device(page, name).boundingBox())!, at = (await device(page, name).locator(".device-picture").boundingBox())!, knob = (await device(page, name).locator(".knob").first().boundingBox())!;
        assert.ok(at.x >= box.x && at.x + at.width <= box.x + box.width + 0.5 && at.height === 36 && at.y + at.height <= knob.y + 0.5, `${name}: ${JSON.stringify({ box, at, knob })}`);
      }
    }
  }
  assert.deepEqual(faults, []);
});

test("a picture follows its knob, turned by hand or moved while it plays, and dims when the device is off", async () => {
  const { page, faults } = await open();
  await tile(page, "Bass").click();
  await device(page, "Filter").waitFor();
  const was = await line(page, "Filter"), drive = await line(page, "Drive");

  await device(page, "Filter").getByRole("slider", { name: "Cutoff" }).press("PageUp");
  await answered(page);
  await other(page, "Filter", was);
  assert.equal(await line(page, "Drive"), drive, "only its own");

  // Something else has it elsewhere than it was left: the picture is of what's heard, and goes back.
  const left = await line(page, "Filter"), id = pictured().filter;
  await pretend(page, `(p) => p.place(1, 1, undefined, {}, { "${id}": { cutoff: 6000 } })` as never);
  await other(page, "Filter", left);
  await pretend(page, (p) => p.place(2, 2));
  await page.waitForFunction(([path, left]) => (path as Element).getAttribute("d") === left, [await picture(page, "Filter").elementHandle(), left] as const);

  assert.equal(await device(page, "Drive").locator(".device-picture").getAttribute("data-off"), null);
  await pretend(page, `(p) => p.by("a2", { set: "${pictured().drive}", field: "on", now: false })` as never);
  await device(page, "Drive").locator(".device-picture[data-off]").waitFor();
  await clean(page, "one off");
  assert.deepEqual(faults, []);
});

test("a device with nothing to show has no frame, and the panel below has the same devices as Sound", async () => {
  const { page, faults } = await open("");
  await device(page, "Filter").waitFor();
  await tile(page, "Chords").click();
  await device(page, "Pad").waitFor();
  assert.equal(await device(page, "Pad").locator(".device-picture").count(), 0);
  await gallery.done(page);

  // Each device's size, picture and where its knobs stand. An EQ has two rows of six and five, not four of three.
  const devices = (page: Page) => page.locator('[data-part="chain"] .node, [data-part="control"] .node').evaluateAll((all) => all.map((node) => {
    const size = node.getBoundingClientRect(), knobs = [...node.querySelectorAll(".knob")].map((k) => k.getBoundingClientRect());
    return { name: node.querySelector("b")!.textContent, size: `${Math.round(size.width)} x ${Math.round(size.height)}`, pictures: node.querySelectorAll(".device-picture").length, rows: new Set(knobs.map((k) => Math.round(k.top))).size, knobs: knobs.length };
  }));
  const [sound, below] = [await gallery.open("view=Sound&pretend=busytrack"), await gallery.open("view=Song&open=bass&tab=sound&pretend=busytrack")];
  for (const { page } of [sound, below]) await page.locator('[data-part="chain"] .node', { hasText: "EQ" }).waitFor();
  await settled(sound.page);
  await settled(below.page);
  const there = await devices(below.page);
  assert.deepEqual(there, await devices(sound.page));
  assert.ok(there.every((d) => d.rows <= 2), JSON.stringify(there));
  assert.deepEqual([there.find((d) => d.name === "EQ")!.pictures, there.find((d) => d.name === "EQ")!.knobs, there.find((d) => d.name === "EQ")!.rows], [1, 11, 2]);
  assert.deepEqual([...faults, ...sound.faults, ...below.faults], []);
});

// Song's panel below has the track's colour around it, Sound hasn't. Clips has the same panel as Song. The LFO and the
// compressor of this song have one knob each, and are wider than it.
test("a picture is as wide as its device, and an LFO's is neutral in every view, also folded", async () => {
  const track = `selected=${boxed().bass}&tab=sound`;
  for (const url of ["view=Sound&pretend=boxes", `view=Song&pretend=boxes&${track}`, `view=Clips&pretend=boxes&${track}`]) {
    const { page, faults } = await gallery.open(url);
    if (url.startsWith("view=Song")) await page.locator(".panel-shut .track-name").click(); // it starts shut there
    // Bass's: the LFO in its Notes box, and the compressor after that.
    const lfo = page.locator('[data-part="control"] > .node'), compressor = page.locator('[data-part="chain"] > .node', { has: page.getByRole("button", { name: /^compressor/i }) });
    for (const [node, name] of [[lfo, "lfo"], [compressor, "compressor"]] as const) {
      await node.locator(".device-picture").waitFor();
      for (const folded of [false, true]) {
        if (folded) await node.getByRole("button", { name: /^Fold / }).click();
        await settled(page);
        assert.equal(await node.locator(".knob").count(), folded ? 0 : 1, url);
        // The device's own width, less the margin at each side. By offsets, which zooming doesn't change.
        const short = await node.evaluate((n) => { const e = n as HTMLElement; return e.offsetWidth - e.querySelector(".device-picture")!.getBoundingClientRect().width / (e.getBoundingClientRect().width / e.offsetWidth); });
        assert.ok(Math.abs(short - 12) < 1, `${url} ${name}${folded ? ", folded" : ""}: ${short}`);
      }
    }
    const [stroke, ink] = await lfo.locator(".device-picture path").evaluate((path) => {
      const probe = path.ownerDocument.body.appendChild(path.ownerDocument.createElement("i"));
      probe.style.color = "var(--ink)";
      const ink = getComputedStyle(probe).color;
      probe.remove();
      return [getComputedStyle(path).stroke, ink];
    });
    assert.equal(stroke, ink, url);
    assert.deepEqual(faults, [], url);
  }
});

test("in a narrow panel \"Group into rack\" goes first, and \"+ Add\", the zoom and \"Hide\" stay whole", async () => {
  const { page, faults } = await gallery.open("view=Song&open=bass&tab=sound&pretend=busytrack");
  const panel = page.locator(".editor"), group = panel.getByRole("button", { name: /Group into rack/ });
  await group.waitFor();
  await page.setViewportSize({ width: 1080, height: 720 });
  await page.getByRole("button", { name: "Browser" }).click();
  await pretend(page, (p) => p.by("a2", { set: [...p.song.values()].find((t) => t.kind === "track" && t.name === "Bass")!.id, field: "name", now: "A bass with a very long name of its own" }));
  await panel.locator(".track-name", { hasText: "very long name" }).waitFor();
  await settled(page);
  assert.equal(await group.isVisible(), false);
  const cut = await panel.locator(".bar").evaluate((bar) => {
    const all = bar.getBoundingClientRect();
    return [...bar.querySelectorAll("button, [role=tab]")].filter((e) => !e.closest("[data-groups]")).filter((e) => { const r = e.getBoundingClientRect(); return r.right > all.right + 0.5 || r.left < all.left - 0.5 || (!e.classList.contains("track-name") && e.scrollWidth > e.clientWidth); }).map((e) => e.textContent);
  });
  assert.deepEqual(cut, []);
  assert.deepEqual(faults, []);
});
