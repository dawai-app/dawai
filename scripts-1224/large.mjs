// Real use of `project`: a real dawai without a sound device, two agents over MCP, and the real window in Chrome.
import { chromium } from "/work/m655/app/node_modules/playwright/index.mjs";
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { mkdirSync, readFileSync, readdirSync, rmSync, existsSync } from "node:fs";
import { createInterface } from "node:readline";
import { extname, join } from "node:path";
import { tmpdir } from "node:os";
const R = join(tmpdir(), "real-project"), W = "app/dist/window", BIN = "target/debug/dawai", bad = [];
const must = (what, is) => { console.log(is ? "ok " : "BAD", what); if (!is) bad.push(what); };
rmSync(R, { recursive: true, force: true }); mkdirSync(R + "/songs", { recursive: true });
let at;
const secret = () => readdirSync(R + "/data").map((f) => { try { return JSON.parse(readFileSync(join(R, "data", f), "utf8")).window_secret; } catch {} }).find(Boolean);
const types = { ".js": "text/javascript", ".css": "text/css", ".html": "text/html", ".woff2": "font/woff2" };
const web = createServer((q, a) => {
  const u = new URL(q.url, "http://x").pathname;
  if (u === "/where") { a.setHeader("content-type", "application/json"); return a.end(JSON.stringify({ port: at.window_port, secret: secret() })); }
  const f = W + (u === "/" ? "/index.html" : u);
  if (!existsSync(f)) { a.statusCode = 404; return a.end(); }
  a.setHeader("content-type", types[extname(f)] ?? "application/octet-stream"); a.end(readFileSync(f));
});
await new Promise((r) => web.listen(0, "127.0.0.1", r));
const page0 = `http://127.0.0.1:${web.address().port}`;
const d = spawn(BIN, ["--data", R + "/data", "--agents-port", "0", "--window-port", "0", "--stepped", "--songs", R + "/songs", "--window-page", page0], { env: { ...process.env, HOME: R } });
d.stderr.on("data", (x) => console.log("STDERR", String(x)));
const lines = createInterface({ input: d.stdout }), waits = [];
lines.on("line", (l) => waits.shift()?.(JSON.parse(l)));
const next = () => new Promise((r) => waits.push(r)), out = (m) => { const n = next(); d.stdin.write(JSON.stringify(m) + "\n"); return n; };
at = await next(); console.log("READY", Object.keys(at).join(" "));
const key = readFileSync(R + "/data/agents-key", "utf8").trim();
let last = false;
const call = async (name, fields, show = 3) => {
  const t = Date.now(), r = await (await fetch(`http://127.0.0.1:${at.agents_port}/mcp/${key}`, { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: fields } }) })).json();
  const x = r.result.content[0].text; last = !!r.result.isError; console.log(`--- ${fields.me ?? "new"}: ${name} ${JSON.stringify({ ...fields, me: undefined }).slice(0, 150)}: ${Date.now() - t} ms${r.result.isError ? " REFUSED" : ""}`); console.log(x.split("\n").slice(0, show).map((l) => l.slice(0, 420)).join("\n")); return x;
};
const beating = setInterval(() => void out({ do: "go on", samples: 1600 }), 33);
const browser = await chromium.launch(), page = await browser.newPage({ viewport: { width: 1080, height: 800 } }), faults = [];
page.on("pageerror", (e) => faults.push(e.message)); page.on("console", (m) => m.type() === "error" && faults.push(m.text()));
await page.addInitScript(() => { window.gaps = []; let gone; const W = window.WebSocket; window.WebSocket = class extends W { constructor(...x) { super(...x);
  this.addEventListener("close", () => { gone ??= performance.now(); });
  this.addEventListener("message", (e) => { if (gone !== undefined && e.data.startsWith('{') && e.data.includes('"is":"whole"')) { const t = gone; gone = undefined; const at = performance.now(), size = e.data.length; requestAnimationFrame(() => requestAnimationFrame(() => window.gaps.push({ song: Math.round(at - t), drawn: Math.round(performance.now() - t), size }))); } }); } }; });
await page.addInitScript(() => { window.lost = 0; addEventListener("DOMContentLoaded", () => new MutationObserver(() => { if (document.body.textContent.includes("Reconnecting")) window.lost++; }).observe(document.body, { childList: true, subtree: true, characterData: true })); });
const picture = async (name) => console.log(`PICTURE ${name} ${(await page.screenshot({ type: "jpeg", quality: 75 })).toString("base64")}`);
const history = (song) => { try { return readFileSync(`${R}/songs/${song}.dawai/history.jsonl`, "utf8").split("\n").filter(Boolean); } catch { return []; } };
const notices = () => page.locator(".notice").allTextContents(), said = (t) => page.locator(".notice", { hasText: t }).waitFor({ timeout: 8000 }), wait = (ms) => new Promise((r) => setTimeout(r, ms));
try {
  await page.goto(page0); await page.locator(".song-track").first().waitFor();
  const a = /You are (\w+)/.exec(await call("look", {}, 1))[1], b = /You are (\w+)/.exec(await call("look", {}, 1))[1];
  const add = (n) => ({ steps: [{ add: "track", name: n }, { add: "node", is: "notes", to: n, inside: [{ is: "saw" }] }] });
  const refused = async (...a) => { const x = await call(...a); must("refused: " + JSON.stringify(a[1]).slice(0, 90), last); return x; }, done = async (...a) => { const x = await call(...a); must("done: " + JSON.stringify(a[1]).slice(0, 90), !last); return x; };
  must("the list has First song, open", (await done("project", { me: a, do: "list" })).includes("First song (open)"));
  must("asked first: the other agent and the person are named", /person/i.test(await refused("project", { me: a, do: "copy", name: "Try" })));
  await page.getByRole("button", { name: "Play", exact: true }).click(); await wait(500);
  must("never while the person listens", /listening/.test(await refused("project", { me: a, do: "copy", name: "Try", anyway: true })));
  await page.getByRole("button", { name: "Pause", exact: true }).click(); await wait(500);
  must("nothing was made", readdirSync(R + "/songs").join() === "First song.dawai");
  await done("edit", { me: b, ...add("Mine") });

  // A level is held while the other song opens.
  console.log("SLIDERS", await page.getByRole("slider").evaluateAll((all) => all.map((e) => e.getAttribute("aria-label")).slice(0, 12)));
  const level = page.getByRole("slider", { name: /level/i }).first(), box = await level.boundingBox(), x = box.x + box.width / 2, y = box.y + box.height / 2;
  console.log("HOLDS", await level.getAttribute("aria-label"));
  await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.move(x - 12, y - 6, { steps: 4 }); await wait(400);
  must("the drag changes the song that's open", history("First song").some((l) => l.includes("set.level")));
  const before = Date.now(); await done("project", { me: a, do: "copy", name: "Try", anyway: true }); await said("opened “Try”");
  console.log("THE WINDOW SAYS SO AFTER", Date.now() - before, "ms", await notices());
  await picture("after-the-change");
  const still = await out({ do: "what's sounding" }); must("the new song is paused and not heard", still.playing === false && !still.heard);
  must("its title", await page.title() === "Try"); must("one notice", (await notices()).length === 1);
  await page.mouse.move(x - 40, y - 40, { steps: 8 }); await wait(300); await page.mouse.up(); await wait(600);
  must("the held drag changed nothing in the new song", !history("Try").some((l) => l.includes("set.level")));
  must("nothing is selected", await page.locator(".song-track.selected, .track-name[aria-pressed=true]").count() === 0);
  await page.getByRole("button", { name: "Play", exact: true }).click(); await wait(500);
  const now = await out({ do: "what's sounding" }); must("the new song plays when the person presses Play", now.playing === true);
  await page.getByRole("button", { name: "Pause", exact: true }).click(); await wait(400);

  must("the other agent hears which song has its edits", /"Try"[^]*all in "First song"/.test(await refused("edit", { me: b, ...add("Lost") })));
  must("and nothing was added", !history("Try").some((l) => l.includes("Lost")));
  must("the copy has its track", (await done("look", { me: b }, 5)).includes("Mine"));
  await done("edit", { me: b, ...add("Found") }); await done("look", { me: a }, 3);
  await refused("undo", { me: b, change: 1 });
  await done("project", { me: a, do: "new", name: "Rain", anyway: true }); await said("opened “Rain”"); await wait(400); await picture("an-empty-song");
  await refused("project", { me: a, do: "new", name: "Try", anyway: true });
  await done("project", { me: a, do: "open", name: "First song", anyway: true }); await said("opened “First song”");
  for (const f of [{ do: "open", name: "../data" }, { do: "new", name: "a/b" }, { do: "copy", name: "../Out" }]) await refused("project", { me: b, ...f, anyway: true });
  // What it thinks is open: First song was before Try, and Found went in Try.
  await refused("edit", { me: b, ...add("Lost") });
  const first = await done("look", { me: b }, 4); must("First song is as it was", first.includes("Mine") && !first.includes("Found") && !first.includes("Lost"));
  await done("undo", { me: b }); must("an edit from before can still be undone", !(await done("look", { me: b }, 3)).includes("Mine"));
  console.log("LEVELS OF EACH", history("First song").length, history("Try").length, history("Rain").length);
  // A large song: how long the window is without one, and whether it says that it lost dawai.
  await done("project", { me: b, do: "new", name: "Large", anyway: true });
  await done("look", { me: b }, 1);
  for (let i = 0; i < 24; i++) {
    const steps = [];
    for (let t = 0; t < 4; t++) {
      const n = `T${i}x${t}`; steps.push({ add: "track", name: n }, { add: "node", is: "notes", to: n, inside: [{ is: "saw" }] });
      for (let c = 0; c < 4; c++) steps.push({ add: "clip", to: n, name: `Part ${"ABCD"[c]}`, at: `${1 + c * 16}|1`, loop: "8 bars", for: "16 bars", notes: Array.from({ length: 64 }, (_, k) => `${1 + (k >> 3)}|${1 + (k % 8) / 2} C2 .25 v90`).join("\n") });
    }
    await done("edit", { me: b, steps }, 2); if (last) throw new Error("the large song was refused");
  }
  await done("project", { me: b, do: "open", name: "Rain", anyway: true }, 1); await said("opened “Rain”"); await wait(500);
  for (let i = 0; i < 6; i++) {
    const t = Date.now(); await done("project", { me: b, do: "open", name: "Large", anyway: true }, 1); const answered = Date.now() - t; await said("opened “Large”");
    console.log("LARGE: answered after", answered, "ms, the window has it after", Date.now() - t, "ms, 'Reconnecting' seen", await page.evaluate(() => window.lost), "times"); await wait(700); console.log("LARGE GAP", JSON.stringify(await page.evaluate(() => window.gaps.at(-1))));
    await done("project", { me: b, do: "open", name: "Rain", anyway: true }, 1); await said("opened “Rain”"); await wait(700);
  }
  rmSync(R + "/songs/Large.dawai", { recursive: true });
  must("three songs and nothing else", readdirSync(R + "/songs").sort().join() === "First song.dawai,Rain.dawai,Try.dawai");
  const how = await out({ do: "how are you" }); must("dawai has nothing to say", JSON.stringify(how.notes) === "[]");
  console.log("HOW", JSON.stringify(how).slice(0, 600)); console.log("LARGE ALL GAPS", JSON.stringify(await page.evaluate(() => window.gaps))); console.log("SEEN AS LOST", await page.evaluate(() => window.lost), "times");
  must("no faults in the window: " + JSON.stringify(faults.slice(0, 4)), !faults.length);
} catch (e) { bad.push(String(e)); console.log("BROKE", e); await picture("where-it-broke").catch(() => {});
} finally { clearInterval(beating); await browser.close(); web.close(); d.kill("SIGTERM"); const code = await new Promise((r) => d.on("exit", r)); console.log("ENDED", code); must("it ended well", code === 0); console.log(bad.length ? `FAILED: ${bad.join("; ")}` : "PASSED: the real use"); process.exit(bad.length ? 1 : 0); }
