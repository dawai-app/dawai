// Starts the real dawai on the first song, serves the built window, and does the steps given in STEPS.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { readFileSync, existsSync, mkdtempSync } from "node:fs";
import { join, extname } from "node:path";
import { chromium } from "/work/dawai/app/node_modules/playwright/index.mjs";
const data = mkdtempSync("/tmp/r154/data/d"), songs = mkdtempSync("/tmp/r154/songs/s"), dist = "/work/dawai/app/dist/window";
let dawai;
const types = { ".js": "text/javascript", ".css": "text/css", ".html": "text/html", ".woff2": "font/woff2" };
const server = createServer((q, r) => {
  const path = q.url.split("?")[0];
  if (path === "/where") {
    const f = join(data, "running.json");
    if (!existsSync(f)) { r.writeHead(503); return r.end(); }
    let j; try { j = JSON.parse(readFileSync(f, "utf8")); } catch { r.writeHead(503); return r.end(); }
    return r.end(JSON.stringify({ port: j.window_port, secret: j.window_secret }));
  }
  const file = join(dist, path === "/" ? "index.html" : path);
  if (!existsSync(file)) { r.writeHead(404); return r.end(); }
  r.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream" });
  r.end(readFileSync(file));
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
const page_at = `http://127.0.0.1:${server.address().port}`;
dawai = spawn("/tmp/r154/bin/x/dawai", ["--data", data, "--songs", songs, "--agents-port", "0", "--window-port", "0", "--first-song", "--stepped", "--window-page", page_at], { stdio: ["pipe", "ignore", "pipe"], cwd: data });
let err = ""; dawai.stderr.on("data", (d) => (err += d));
setInterval(() => dawai.stdin.write(JSON.stringify({ do: "go on", samples: 1600 }) + "\n"), 33).unref();
const browser = await chromium.launch(), page = await browser.newPage({ viewport: { width: 1440, height: 800 } });
const faults = []; page.on("pageerror", (e) => faults.push(e.message));
try {
  await page.goto(page_at);
  await page.locator("[data-lane]").first().waitFor({ timeout: 30000 });
  const { steps } = await import(process.argv[2]);
  await steps(page);
} catch (e) { console.log("ERR", e.message, err.slice(-600)); await page.screenshot({ path: "/tmp/r154/err.png" }); }
console.log("faults", faults);
await browser.close(); dawai.kill(); server.close();
