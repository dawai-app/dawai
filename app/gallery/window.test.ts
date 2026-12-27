// The window a person opens, as it's built: it finds dawai through /where, keeps trying, and can be opened again.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { chromium, type Browser, type WebSocketRoute } from "playwright";
import { build, preview, type PreviewServer } from "vite";
import type { Line } from "../link/dawai.ts";
import type { HelloAgain, HelloFolders, WindowHello } from "../link/messages.ts";
import { Pretend } from "../link/pretend.ts";
import { NODES, small } from "../link/songs.ts";

const configFile = fileURLToPath(new URL("../window/vite.config.ts", import.meta.url)), outDir = mkdtempSync(join(tmpdir(), "dawai-window-"));
let browser: Browser, server: PreviewServer;
before(async () => {
  await build({ configFile, logLevel: "error", build: { outDir } });
  browser = await chromium.launch();
  server = await preview({ configFile, logLevel: "error", preview: { host: "127.0.0.1", port: 5321, strictPort: false }, build: { outDir } });
});
after(async () => {
  await browser?.close();
  await server?.close();
  rmSync(outDir, { recursive: true });
});

/** `there`: whether anyone says where dawai is. `port`: where it is, which is another one each time it starts. */
async function open(set: { there: boolean; wrong?: { wrong?: string; first_song?: boolean; ended?: boolean } } = { there: true }, first?: (p: Pretend) => void) {
  const page = await (await browser.newContext()).newPage(), faults: string[] = [], pretend = new Pretend(small().song, NODES), here = { ...set, port: 5001, asked: 0, anew: [] as string[], slow: undefined as Promise<void> | undefined };
  first?.(pretend);
  page.on("pageerror", (e) => faults.push(e.message));
  page.on("console", (m) => { if (m.type() === "error" && !/\b503\b/.test(m.text())) faults.push(m.text()); }); // the browser says that itself
  await page.route("**/where", (r) => { here.asked++; return here.there ? r.fulfill({ json: { port: here.port, secret: pretend.secret } }) : r.fulfill({ status: 503, ...(here.wrong && { json: here.wrong }) }); });
  await page.route(/\/(first-song|start)$/, async (r) => { await here.slow; assert.equal(r.request().method(), "POST"); here.anew.push(new URL(r.request().url()).pathname); delete here.wrong; return r.fulfill({ status: 204 }); });
  await page.routeWebSocket(/^ws:/, (ws: WebSocketRoute) => {
    if (new URL(ws.url()).host !== `127.0.0.1:${here.port}`) return void ws.close();
    let line: Line | undefined;
    ws.onMessage((text) => {
      if (line) return line.send(String(text));
      const { window, folders } = JSON.parse(String(text)) as WindowHello & HelloAgain & Partial<HelloFolders>, l = pretend.connect[folders ? "folders" : window ? "place" : "all"]({ opened: () => l.send(String(text)), heard: (t) => ws.send(t), closed: () => void ws.close() }); // the first thing it says is `hello`
      line = l;
    });
  });
  await page.goto(server.resolvedUrls!.local[0]!);
  return { page, faults, pretend, here };
}

test("it shows the song that's in dawai, and what's done there gets to dawai", async () => {
  const { page, faults, pretend } = await open(), track = small().song.find((x) => x.kind === "track" && x.id !== "main") as { name: string };
  await page.getByRole("button", { name: track.name, exact: true }).waitFor();
  assert.equal(await page.title(), "Rain song");
  await page.getByRole("button", { name: "Play", exact: true }).click();
  await page.getByRole("button", { name: "Pause", exact: true }).waitFor();
  assert.deepEqual(pretend.heard.map((m) => m.is), ["hello", "play"]);
  assert.equal(pretend.again.length, 1, "the second connection too");
  assert.deepEqual(faults, []);
});

test("it's dark before anything has loaded", async () => {
  const { page } = await open();
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  const [html, body] = await page.evaluate(() => [document.documentElement, document.body].map((e) => getComputedStyle(e).backgroundColor));
  assert.equal(html, body);
});

test("opened again, or loaded again: the same song, still playing", async () => {
  const { page, faults, pretend } = await open();
  await page.getByRole("button", { name: "Play", exact: true }).click();
  const pause = page.getByRole("button", { name: "Pause", exact: true });
  await pause.waitFor();
  await page.reload();
  await pause.waitFor();
  assert.deepEqual(pretend.heard.map((m) => m.is), ["hello", "play", "hello"], "nothing else was asked for");
  assert.equal(pretend.playback.playing, true);
  assert.deepEqual(faults, []);
});

test("dawai starts again somewhere else, with another secret: the window finds it", async () => {
  const { page, pretend, here } = await open();
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  const asked = here.asked;
  here.port = 5002;
  pretend.restart(small().song);
  await page.locator(".notice", { hasText: "dawai stopped and started again." }).waitFor();
  assert.ok(here.asked > asked);
  assert.equal(await page.getByText("Reconnecting to the sound…").count(), 0);
});

test("the window's title is the song's name, as it is now", async () => {
  const { page, pretend } = await open(), title = (is: string) => page.waitForFunction((is) => document.title === is, is);
  await title("Rain song");
  pretend.by("a2", { set: "song", field: "name", now: "Snow song" });
  await title("Snow song");
  pretend.say({ is: "fault", wrong: "A fault", fix: "Quit" });
  await title("dawai");
});

// Side by side, as both wait for about ten seconds.
test("dawai isn't there, or is slow", { concurrency: 2 }, async (t) => {
  await Promise.all([
    t.test("dawai isn't there: nothing at first, then that it's opening, then that it can't be reached. Once it's there, the song", async () => {
      const { page, here, faults } = await open({ there: false });
      await page.getByRole("alert").getByText("Opening your song…").waitFor();
      await page.getByRole("alert").getByText("This window keeps trying. If it stays like this, quit dawai and open it again. To quit dawai, press Cmd Q.").waitFor({ timeout: 15_000 });
      assert.equal(await page.title(), "dawai");
      here.there = true;
      await page.getByRole("button", { name: "Play", exact: true }).waitFor();
      assert.deepEqual(faults, []);
    }),
    t.test("dawai is there, but sends no song: it says that it's slow, and not that it's gone", async () => {
      const { page, pretend } = await open({ there: true }, (p) => { p.whole = () => {}; });
      await page.getByRole("alert").getByText("dawai is taking longer than usual").waitFor({ timeout: 15_000 });
      assert.equal(await page.getByText("Can’t reach dawai").count(), 0);
      delete (pretend as Partial<Pretend>).whole; // it's itself again
      await page.getByRole("button", { name: "Play", exact: true }).waitFor();
    }),
  ]);
});

test("the last song can't be opened: it says why, and First song opens in this window", async () => {
  const { page, here, faults } = await open({ there: false, wrong: { wrong: "“Rain song” is damaged", first_song: true } });
  await page.getByRole("alert").getByText("“Rain song” is damaged.").waitFor();
  await page.getByRole("button", { name: "Open First song" }).click();
  await page.getByText("Opening your song…").waitFor();
  assert.deepEqual(here.anew, ["/first-song"]);
  here.there = true;
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  assert.deepEqual(faults, []);
});

test("First song is asked for once: an older answer doesn't bring the button back", async () => {
  const { page, here, faults } = await open({ there: false, wrong: { wrong: "“Rain song” is damaged", first_song: true } }), button = page.getByRole("button", { name: "Open First song" });
  await button.waitFor();
  let old!: () => void, asked!: () => void, begun!: () => void;
  const late = new Promise<void>((r) => { asked = r; });
  await page.route("**/where", async (r) => { asked(); await new Promise<void>((go) => { old = go; }); await r.fulfill({ status: 503, json: here.wrong ?? { wrong: "“Rain song” is damaged", first_song: true } }); }, { times: 1 });
  await late; // asked before the press, and answered after it
  here.slow = new Promise((r) => { begun = r; });
  const before = here.asked;
  await button.evaluate((e: HTMLElement) => { e.click(); e.click(); });
  await button.waitFor({ state: "detached" });
  old();
  await page.waitForTimeout(2500); // it would have asked again by now
  assert.deepEqual([await button.count(), here.asked - before], [0, 0], "not until dawai has heard it");
  begun();
  here.there = true;
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  assert.deepEqual([here.anew, faults], [["/first-song"], []]);
});

test("dawai stops, and then can't start: the window says why", async () => {
  const { page, pretend, here } = await open();
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  Object.assign(here, { there: false, wrong: { wrong: "No sound output was found" } });
  pretend.cut();
  await page.getByRole("alert").getByText("No sound output was found.").waitFor();
  assert.equal(await page.title(), "dawai");
  await page.getByRole("button", { name: "Try again" }).click();
  while (!here.anew.length) await page.waitForTimeout(20);
  assert.deepEqual(here.anew, ["/start"]);
  here.there = true;
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
});

test("dawai ends by itself: the window says so, and starts it again", async () => {
  const { page, pretend, here } = await open();
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  Object.assign(here, { there: false, wrong: { ended: true } });
  pretend.cut();
  await page.getByRole("button", { name: "Restart dawai" }).click();
  await page.getByRole("button", { name: "Restart dawai" }).waitFor({ state: "detached" });
  here.there = true;
  await page.getByRole("button", { name: "Play", exact: true }).waitFor();
  assert.deepEqual(here.anew, ["/start"]);
});
