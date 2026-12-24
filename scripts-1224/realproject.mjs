// Real use of `project`: a real dawai without a sound device, two agents over MCP, and the real window in Chrome.
import { chromium } from "/work/note/app/node_modules/playwright/index.mjs";
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { mkdirSync, readFileSync, readdirSync, rmSync, existsSync } from "node:fs";
import { createInterface } from "node:readline";
import { extname } from "node:path";
const R = "/work/realp", W = "/work/join/app/dist/window", BIN = process.argv[2] ?? "/work/join/target/debug/dawai";
rmSync(R, { recursive: true, force: true }); mkdirSync(R + "/songs", { recursive: true });
let at;
const types = { ".js": "text/javascript", ".css": "text/css", ".html": "text/html", ".woff2": "font/woff2" };
const web = createServer((q, a) => {
  const u = new URL(q.url, "http://x").pathname;
  if (u === "/where") { a.setHeader("content-type", "application/json"); return a.end(JSON.stringify({ port: at.window_port, secret: readFileSync(R + "/data/window-secret", "utf8").trim() })); }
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
const call = async (name, fields, show = 3) => {
  const t = Date.now(), r = await (await fetch(`http://127.0.0.1:${at.agents_port}/mcp/${key}`, { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: fields } }) })).json();
  const x = r.result.content[0].text; console.log(`--- ${fields.me ?? "new"}: ${name} ${JSON.stringify({ ...fields, me: undefined }).slice(0, 150)}: ${Date.now() - t} ms${r.result.isError ? " REFUSED" : ""}`); console.log(x.split("\n").slice(0, show).map((l) => l.slice(0, 420)).join("\n")); return x;
};
const beating = setInterval(() => void out({ do: "go on", samples: 1600 }), 33);
const browser = await chromium.launch(), page = await browser.newPage({ viewport: { width: 1080, height: 800 } }), faults = [];
page.on("pageerror", (e) => faults.push(e.message)); page.on("console", (m) => m.type() === "error" && faults.push(m.text()));
const notices = () => page.locator(".notice").allTextContents(), said = (t) => page.locator(".notice", { hasText: t }).waitFor({ timeout: 8000 }), wait = (ms) => new Promise((r) => setTimeout(r, ms));
try {
  await page.goto(page0); await page.locator(".song-track").first().waitFor();
  const a = /You are (\w+)/.exec(await call("look", {}, 1))[1], b = /You are (\w+)/.exec(await call("look", {}, 1))[1];
  const add = (n) => ({ steps: [{ add: "track", name: n }, { add: "node", is: "notes", to: n, inside: [{ is: "saw" }] }] });
  await call("project", { me: a, do: "list" });
  await call("project", { me: a, do: "copy", name: "Try" });
  await page.getByRole("button", { name: "Play", exact: true }).click(); await wait(400);
  await call("project", { me: a, do: "copy", name: "Try", anyway: true });
  await page.getByRole("button", { name: "Pause", exact: true }).click(); await wait(400);
  await call("edit", { me: b, ...add("Mine") });
  // A knob is held while the other song opens.
  const knob = page.getByRole("slider").first(), box = await knob.boundingBox(); console.log("HOLDS", await knob.getAttribute("aria-label"));
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2); await page.mouse.down(); await page.mouse.move(box.x + 20, box.y - 10, { steps: 4 }); await wait(200);
  const t0 = Date.now(); await call("project", { me: a, do: "copy", name: "Try", anyway: true });
  await said("opened “Try”"); console.log("WINDOW SAYS SO AFTER", Date.now() - t0, "ms:", await notices(), "TITLE", await page.title());
  await page.screenshot({ path: "/work/project-1080.png" });
  await page.mouse.move(box.x + 20, box.y - 60, { steps: 6 }); await wait(300); await page.mouse.up(); await wait(300);
  await call("project", { me: a, do: "list" });
  const look = await call("look", { me: a }, 14); console.log("CHANGED IN THE NEW SONG BY THE HELD KNOB:", /[Tt]he person|You.*changed/.test(look) ? "look above" : "nothing named");
  console.log("HISTORY OF TRY:", readFileSync(R + "/songs/Try.dawai/history.jsonl", "utf8").split("\n").filter(Boolean).length, "lines");
  await call("edit", { me: b, ...add("Lost") });
  await call("look", { me: b }, 5);
  await call("edit", { me: b, ...add("Found") });
  await call("project", { me: a, do: "new", name: "Rain", anyway: true }); await said("opened “Rain”"); await wait(300); await page.screenshot({ path: "/work/project-empty.png" });
  await call("project", { me: a, do: "open", name: "First song", anyway: true }); await said("opened “First song”");
  await call("project", { me: b, do: "open", name: "../data" }); await call("project", { me: b, do: "new", name: "a/b" });
  await call("undo", { me: b }); await call("look", { me: b }, 3); await call("undo", { me: b });
  await page.getByRole("button", { name: "Play", exact: true }).click(); await wait(500);
  const how = await out({ do: "how are you" }); console.log("HOW", JSON.stringify(how).slice(0, 500));
  console.log("SONGS", readdirSync(R + "/songs"), "NOTICES", await notices(), "FAULTS", faults);
} finally { clearInterval(beating); await browser.close(); web.close(); d.kill("SIGTERM"); const code = await new Promise((r) => d.on("exit", r)); console.log("ENDED", code); }
