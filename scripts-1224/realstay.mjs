// Real use of `project`: a real dawai without a sound device, two agents over MCP, and the real window in Chrome.
import { chromium } from "/work/note/app/node_modules/playwright/index.mjs";
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { mkdirSync, readFileSync, readdirSync, rmSync, existsSync } from "node:fs";
import { createInterface } from "node:readline";
import { extname } from "node:path";
const R = "/work/reals", W = "/work/stay/app/dist/window", BIN = process.argv[2] ?? "/work/stay/target/debug/dawai";
rmSync(R, { recursive: true, force: true }); mkdirSync(R + "/songs", { recursive: true });
let at;
const types = { ".js": "text/javascript", ".css": "text/css", ".html": "text/html", ".woff2": "font/woff2" };
const web = createServer((q, a) => {
  const u = new URL(q.url, "http://x").pathname;
  if (u === "/where") { a.setHeader("content-type", "application/json"); return a.end(JSON.stringify({ port: at.window_port, secret: JSON.parse(readFileSync(R + "/data/running.json", "utf8")).window_secret })); }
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
  const here = async () => (await page.locator(".people > .name").allTextContents()).join(", ");
  await wait(500); console.log("LISTED IN FIRST SONG:", await here());
  await call("project", { me: a, do: "new", name: "Rain", anyway: true }); await said("opened “Rain”"); await wait(600);
  console.log("LISTED IN RAIN:", await here()); await page.screenshot({ path: "/work/listed.png" });
  await call("look", { me: b }, 12);
  await call("edit", { me: b, steps: [{ add: "track", name: "Drops" }, { add: "node", is: "notes", to: "Drops", inside: [{ is: "saw" }] }] }); await wait(500);
  console.log("AFTER B WORKED:", await here());
  await call("project", { me: a, do: "open", name: "First song", anyway: true }); await wait(900); console.log("BACK IN FIRST SONG:", await here(), "FAULTS", faults);
} finally { clearInterval(beating); await browser.close(); web.close(); d.kill("SIGTERM"); const code = await new Promise((r) => d.on("exit", r)); console.log("ENDED", code); }
