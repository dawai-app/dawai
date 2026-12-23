// Trials for saving (#326, #406): the built window on a REAL dawai. Written by reviewer-102 by reading; never run by them.
//
//   cp <this file> app/scratch/window.trial.ts        (never commit it there)
//   cd app && DAWAI=<path of the built dawai> node --test scratch/window.trial.ts
//
// It needs a browser and a dawai built from the commit that's tried. Every folder is made for it, in the system's
// temporary one. Both ports are 0, so any free ones. It never opens ~/.dawai or ~/Music, and nothing is heard (--stepped).
//
// `Start` below stands in for whatever hands out the window: it answers /where and /first-song and starts dawai. The
// `start` that people use isn't in the repository, so trial 5 says what the window does, not what that `start` does.
import assert from "node:assert/strict";
import { spawn, type ChildProcess } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { chromium, type Browser, type Page, type WebSocketRoute } from "playwright";
import { build, preview, type PreviewServer } from "vite";

const DAWAI = process.env.DAWAI ?? "";
const configFile = fileURLToPath(new URL("../window/vite.config.ts", import.meta.url));
const all = realpathSync(mkdtempSync(join(tmpdir(), "dawai-trial-326-")));
const starts: Start[] = [];
let browser: Browser, server: PreviewServer, address = "", origin = "";

before(async () => {
  assert.ok(existsSync(DAWAI), "say where the built dawai is: DAWAI=/path/to/target/debug/dawai");
  const outDir = join(all, "window");
  await build({ configFile, logLevel: "error", build: { outDir } });
  browser = await chromium.launch();
  server = await preview({ configFile, logLevel: "error", preview: { host: "127.0.0.1", port: 5331, strictPort: false }, build: { outDir } });
  address = server.resolvedUrls!.local[0]!;
  origin = new URL(address).origin;
});
after(async () => {
  for (const s of starts) s.child?.kill("SIGKILL");
  await browser?.close();
  await server?.close();
  rmSync(all, { recursive: true, force: true });
});

const wait = (ms: number) => new Promise<void>((r) => { setTimeout(r, ms); });
async function until(what: string, so: () => boolean, most = 20_000) {
  for (const since = Date.now(); !so(); await wait(5)) assert.ok(Date.now() - since < most, `waited too long until ${what}`);
}

/** Hands out dawai, as `start` does: one at a time, with its songs in a folder of its own. */
class Start {
  songs: string;
  data: string;
  child: ChildProcess | undefined;
  ready: { port: number; secret: string; song: string } | undefined;
  wrong: { wrong: string; first_song: boolean } | undefined;
  code: number | null | undefined;
  spawned = 0;
  posts = 0;
  constructor() {
    const place = mkdtempSync(join(all, "place-"));
    this.songs = join(place, "songs");
    this.data = join(place, "data");
    mkdirSync(this.songs);
    starts.push(this);
  }
  /** Comes back once it's ready, or has said why it isn't. */
  async start(...more: string[]) {
    assert.equal(this.child, undefined, "one at a time");
    this.ready = this.wrong = this.code = undefined;
    this.spawned++;
    const child = (this.child = spawn(DAWAI, ["--data", this.data, "--agents-port", "0", "--window-port", "0", "--songs", this.songs, "--window-page", origin, "--stepped", ...more], { stdio: ["pipe", "pipe", "pipe"] }));
    let out = "", err = "";
    child.stdout!.on("data", (d) => { out += d; });
    child.stderr!.on("data", (d) => { err += d; });
    child.on("close", (code) => {
      this.code = code ?? -1;
      this.child = this.ready = undefined;
      if (!out) this.wrong = { wrong: err.trim().split("\n").at(-1)!.replace(/^dawai didn't start: /, ""), first_song: code === 3 };
    });
    await until("dawai is ready, or has said why not", () => out.includes("\n") || this.code !== undefined);
    if (this.code !== undefined) return;
    const said = JSON.parse(out.split("\n")[0]!) as { window_port: number; song: string };
    const { window_secret } = JSON.parse(readFileSync(join(this.data, "running.json"), "utf8")) as { window_secret: string };
    this.ready = { port: said.window_port, secret: window_secret, song: said.song };
  }
  async ends(how: "SIGTERM" | "SIGKILL") {
    this.child!.kill(how);
    await until("dawai has ended", () => this.code !== undefined);
    return this.code;
  }
}

type Said = { to: "dawai" | "window"; at: number; is: string; ask?: number; steps?: { set?: string; field?: string; now?: unknown }[]; answer?: { ask: number } };

/** The built window on this dawai. `slow`: so many milliseconds until it hears what dawai says. */
async function open(start: Start, slow = 0) {
  const page = await (await browser.newContext()).newPage(), faults: string[] = [], wire: Said[] = [], lines = new Set<() => void>(), net = { down: false };
  page.setDefaultTimeout(20_000);
  page.on("pageerror", (e) => faults.push(e.message));
  await page.route("**/where", (r) => (start.ready && !net.down ? r.fulfill({ json: { port: start.ready.port, secret: start.ready.secret } }) : r.fulfill({ status: 503, ...(start.wrong && { json: start.wrong }) })));
  await page.route("**/first-song", async (r) => {
    start.posts++;
    const begun = start.start("--first-song"); // it refuses a second one while there's one
    await r.fulfill({ status: 204 });
    await begun;
  });
  await page.routeWebSocket(/^ws:/, (ws: WebSocketRoute) => {
    const to = ws.connectToServer();
    let over = false;
    const end = () => { if (over) return; over = true; lines.delete(end); void ws.close(); void to.close(); };
    lines.add(end);
    ws.onMessage((text) => { if (over) return; wire.push({ to: "dawai", at: Date.now(), ...JSON.parse(String(text)) }); to.send(text); });
    to.onMessage((text) => {
      const pass = () => { if (over) return; wire.push({ to: "window", at: Date.now(), ...JSON.parse(String(text)) }); ws.send(text); };
      if (slow) setTimeout(pass, slow); else pass();
    });
    ws.onClose(end);
    to.onClose(() => { if (slow) setTimeout(end, slow); else end(); });
  });
  await page.goto(address);
  const cut = () => { net.down = true; for (const end of [...lines]) end(); };
  return { page, faults, wire, cut, mend: () => { net.down = false; } };
}
type Its = Awaited<ReturnType<typeof open>>;

const knob = (page: Page) => page.getByRole("slider", { name: "Energy" });
const reads = async (page: Page) => (await knob(page).getAttribute("aria-valuetext"))!.split(",")[0]!;
const drawn = (page: Page) => page.evaluate(async () => { for (let i = 0; i < 4; i++) await new Promise(requestAnimationFrame); });
const notices = (page: Page) => page.locator(".notice").allInnerTexts();
const isSaved = (page: Page) => page.locator(".notice", { hasText: "Saved. dawai also saves by itself as you go." }).waitFor();

/** The last save the window asked for, and what it had sent before. Everything the person saw has to be in that. */
function theLastSaveHas(wire: Said[], shown: string) {
  const at = wire.findLastIndex((m) => m.to === "dawai" && m.is === "save");
  assert.ok(at >= 0, "a save was asked for");
  const last = wire.slice(0, at).findLast((m) => m.to === "dawai" && m.is === "edit"), now = last?.steps?.at(-1)?.now;
  assert.equal(`${Number(Number(now).toFixed(1))} %`, shown.replace(/\s/g, " "), "the change that was on the screen was sent before the save");
  assert.ok(wire.slice(at).some((m) => m.to === "window" && m.is === "answer" && m.ask === wire[at]!.ask), "and dawai said that it's saved");
}

/** What the knob says in a new window, after dawai was killed and started again. */
async function afterACrash(start: Start) {
  if (start.child) await start.ends("SIGKILL");
  await start.start();
  assert.ok(start.ready, start.wrong?.wrong);
  const { page } = await open(start);
  await knob(page).waitFor();
  const text = await reads(page);
  await page.context().close();
  return text;
}

async function hold(page: Page) {
  const b = (await knob(page).boundingBox())!, x = b.x + b.width / 2, y = b.y + b.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  return (up: number) => page.mouse.move(x, y - up, { steps: 5 });
}
const cmdS = (page: Page) => page.keyboard.press("Meta+s");

for (const slow of [0, 80]) test(`1. Cmd S during a drag, with answers ${slow} ms late: what's on the screen then is saved, and the drag goes on`, async () => {
  const start = new Start();
  await start.start();
  const { page, faults, wire } = await open(start, slow);
  await knob(page).waitFor();
  const first = await reads(page), up = await hold(page);
  await up(30);
  await cmdS(page);
  await isSaved(page);
  const during = await reads(page);
  assert.notEqual(during, first);
  theLastSaveHas(wire, during);
  // Still the same drag.
  await up(60);
  await page.mouse.up();
  await drawn(page);
  const end = await reads(page);
  assert.notEqual(end, during, "the knob still goes with the hand");
  const saves = () => { const asks = wire.filter((m) => m.to === "dawai" && m.is === "save").map((m) => m.ask); return asks.filter((a) => wire.some((m) => m.to === "window" && m.is === "answer" && m.ask === a)).length; }, before = saves();
  await cmdS(page);
  await until("the second save is answered", () => saves() > before);
  theLastSaveHas(wire, end);
  assert.equal(await page.getByRole("button", { name: "Not saved" }).count(), 0);
  assert.deepEqual(faults, []);
  assert.equal(await afterACrash(start), end);
});

test("2. dawai is killed while the hand is still on the knob, right after Saved: that's there again", async () => {
  const start = new Start();
  await start.start();
  const { page, wire } = await open(start, 80);
  await knob(page).waitFor();
  const up = await hold(page);
  await up(40);
  await cmdS(page);
  await isSaved(page);
  const shown = await reads(page);
  theLastSaveHas(wire, shown);
  assert.equal(await afterACrash(start), shown);
  await page.mouse.up();
});

// `before`: the change is on its way as the connection breaks. Otherwise it's made during the break.
for (const before of [true, false]) test(`3. a change ${before ? "just before" : "during"} a short break, then Cmd S: "Saved" is only said if the change is in it`, async () => {
  const start = new Start();
  await start.start();
  const its: Its = await open(start, 20), { page, wire, faults } = its;
  await knob(page).focus();
  let good = 0;
  for (let n = 0; n < 8; n++) {
    const was = wire.length, key = n % 2 ? "ArrowDown" : "ArrowUp";
    if (before) await page.keyboard.press(key);
    const since = Date.now();
    its.cut();
    if (!before) await page.keyboard.press(key);
    await cmdS(page);
    const shown = await reads(page);
    await wait(Math.max(0, 120 - (Date.now() - since)));
    its.mend();
    const long = Date.now() - since;
    // Either it says that it's saved, or something else. Never nothing.
    const said = page.locator(".notice");
    await said.first().waitFor();
    await until("dawai is there again", () => wire.slice(was).some((m) => m.to === "window" && m.is === "whole"));
    await until("each save has an answer", () => wire.slice(was).filter((m) => m.to === "dawai" && m.is === "save").every((s) => wire.some((m) => m.to === "window" && ["answer", "refused"].includes(m.is) && m.ask === s.ask)));
    await drawn(page);
    const texts = (await notices(page)).join(" | "), saved = texts.includes("Saved. dawai also");
    console.log(`   try ${n + 1}: the break took ${long} ms, the knob said ${shown}, the window said: ${texts}`);
    if (saved && (await said.count()) === 1) {
      good++;
      // Nothing else is said, so the change that was on the screen has to be there still, and in what was saved.
      assert.equal(await reads(page), shown, "the change was dropped, and all that's said is Saved");
      theLastSaveHas(wire, shown);
    }
    // The next try begins with no message.
    for (const close of await said.getByRole("button", { name: "Close", exact: true }).all()) await close.click({ timeout: 1000 }).catch(() => {});
    await page.keyboard.press("Escape");
    await page.waitForFunction(() => !document.querySelector(".notice"), undefined, { timeout: 30_000 });
    await knob(page).focus();
  }
  assert.ok(good > 0, "no break was short enough to be saved: try again on a quieter computer");
  assert.deepEqual(faults, []);
  const end = await reads(page);
  await cmdS(page);
  await isSaved(page);
  assert.equal(await afterACrash(start), end);
});

test("4. dawai stops while saving fails: the window says that the last changes are gone, and they are", async () => {
  const start = new Start();
  await start.start();
  const { page, faults, wire } = await open(start), song = start.ready!.song, away = `${song}.away`;
  await knob(page).focus();
  await page.keyboard.press("ArrowUp");
  await cmdS(page);
  await isSaved(page);
  const kept = await reads(page);
  renameSync(song, away);
  await page.keyboard.press("ArrowUp");
  const failing = page.getByRole("button", { name: "Not saved" });
  await failing.waitFor();
  const lost = await reads(page);
  assert.notEqual(lost, kept);
  await cmdS(page);
  await page.locator(".says", { hasText: "Put it back" }).waitFor();
  console.log(`   the panel: ${await page.locator(".says", { hasText: "Put it back" }).innerText()}`);
  assert.equal(await start.ends("SIGTERM"), 4, "it ends with: not everything is saved");
  await page.getByText("Your last changes couldn’t be saved, and are gone.").waitFor();
  const text = await page.locator("body").innerText();
  console.log(`   after it stopped: ${(await page.locator(".road").innerText()).replace(/\s+/g, " ")}`);
  assert.ok(!/Your song is saved|Your song was saved/.test(text), text);
  const last = wire.filter((m) => m.to === "window").map((m) => m.is);
  assert.ok(last.lastIndexOf("saving") < last.lastIndexOf("stopping"), "saving is told before the end");
  // Put back, and started again: what was saved is there, also in the window that stayed open.
  renameSync(away, song);
  await start.start();
  await page.getByText("dawai has stopped").waitFor({ state: "detached" });
  await drawn(page);
  assert.equal(await reads(page), kept);
  assert.equal(await failing.count(), 0);
  assert.deepEqual(faults, []);
  assert.equal(await afterACrash(start), kept);
});

test("5. Open First song, pressed twice: one dawai starts, one song is made, and the broken one stays as it is", async () => {
  const start = new Start();
  await start.start();
  const song = start.ready!.song, file = join(song, "song.jsonl");
  assert.equal(await start.ends("SIGTERM"), 0);
  writeFileSync(file, "broken");
  await start.start();
  assert.equal(start.code, 3, "it's only the last song");
  assert.equal(start.wrong?.first_song, true);
  const before = start.spawned, { page, faults } = await open(start), button = page.getByRole("button", { name: "Open First song" });
  await button.waitFor();
  console.log(`   the window: ${(await page.locator("main").innerText()).replace(/\s+/g, " ")}`);
  // Twice in one turn of the page, which is faster than any hand, and then as a hand does it.
  await button.evaluate((e: HTMLElement) => { e.click(); e.click(); });
  const box = await button.boundingBox({ timeout: 200 }).catch(() => null);
  if (box) await page.mouse.dblclick(box.x + box.width / 2, box.y + box.height / 2);
  await knob(page).waitFor();
  assert.deepEqual([start.posts, start.spawned - before], [1, 1]);
  assert.equal(readFileSync(file, "utf8"), "broken");
  assert.deepEqual(readdirSync(start.songs).sort(), ["First song 2.dawai", "First song.dawai"]);
  assert.equal(await page.title(), "First song 2");
  assert.deepEqual(faults, []);
});
