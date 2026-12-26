// A real dawai and the real window: a person brings two files, then lists, adds, changes, removes and undoes.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { mkdtempSync, readFileSync, writeFileSync, readdirSync, statSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, extname } from "node:path";
import { chromium } from "playwright";

const d = mkdtempSync(join(tmpdir(), "try-")), site = "dist/window", page_at = "http://127.0.0.1:8899/";
const wav = (hz) => {
  const n = 24000, b = Buffer.alloc(44 + n * 2);
  b.write("RIFF", 0); b.writeUInt32LE(36 + n * 2, 4); b.write("WAVEfmt ", 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22);
  b.writeUInt32LE(48000, 24); b.writeUInt32LE(96000, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write("data", 36); b.writeUInt32LE(n * 2, 40);
  for (let i = 0; i < n; i++) b.writeInt16LE(Math.round(8000 * Math.sin((2 * Math.PI * hz * i) / 48000)), 44 + i * 2);
  return b;
};
writeFileSync(join(d, "rain on tin.wav"), wav(440));
writeFileSync(join(d, "Snare.wav"), wav(220));

createServer((req, res) => {
  const path = req.url.split("?")[0];
  if (path === "/where") {
    try {
      const r = JSON.parse(readFileSync(join(d, "data/running.json"), "utf8"));
      res.end(JSON.stringify({ port: r.window_port ?? r.port, secret: r.window_secret }));
    } catch { res.statusCode = 503; res.end(); }
    return;
  }
  const file = join(site, path === "/" ? "index.html" : path);
  if (!existsSync(file)) { res.statusCode = 404; return res.end(); }
  res.setHeader("Content-Type", { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2" }[extname(file)] ?? "application/octet-stream");
  res.end(readFileSync(file));
}).listen(8899, "127.0.0.1");

const dawai = spawn("../target/debug/dawai", ["--stepped", "--first-song", "--songs", join(d, "songs"), "--data", join(d, "data"), "--agents-port", "0", "--window-port", "0", "--window-page", page_at], { stdio: ["ignore", "inherit", "inherit"] });
const browser = await chromium.launch(), page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
const faults = [];
page.on("pageerror", (e) => faults.push(e.message));
const say = (...a) => console.log("TRY", ...a);
const shot = async (name) => { const p = join(d, name + ".png"); await page.screenshot({ path: p }); console.log(`PNG ${name} ${readFileSync(p).toString("base64")}`); };
const pause = () => page.waitForTimeout(800);
/** The entries of samplers' lists, as the song's folder has them now. */
const saved = () => {
  const all = [], walk = (at) => { for (const f of readdirSync(at)) { const p = join(at, f); if (statSync(p).isDirectory()) walk(p); else if (!/\.(wav|flac)$/.test(f)) all.push(...readFileSync(p, "utf8").split("\n").filter((l) => l.includes("samples"))); } };
  walk(join(d, "songs"));
  return all.slice(-8).join("\n");
};
try {
  await page.goto(page_at);
  await page.getByRole("button", { name: /Sounds/ }).first().click();
  const sounds = page.getByRole("complementary", { name: "Sounds" });
  for (const name of ["rain on tin", "Snare"]) {
    await sounds.locator("input[type=file]").setInputFiles(join(d, name + ".wav"));
    await page.waitForTimeout(3000);
    if (!(await sounds.count())) await page.getByRole("button", { name: /Sounds/ }).first().click();
  }
  await shot("imported");
  await page.getByRole("button", { name: "rain on tin: show its sound" }).click();
  await pause();
  await page.locator(".editor").getByRole("tab", { name: "Sound", exact: true }).click();
  await page.locator(".editor .patch").getByRole("button", { name: "Sampler", exact: true }).dblclick();
  const panel = page.locator(".box-panel"), rows = panel.getByRole("list", { name: "Recordings" }).getByRole("listitem");
  await rows.first().waitFor();
  const picks = async () => (await panel.locator("button.pick").evaluateAll((all) => all.map((b) => b.getAttribute("aria-label")))).join(" | ");
  say("as imported:", await picks());
  await panel.getByRole("button", { name: "+ Add a recording" }).click();
  await page.getByRole("menuitem", { name: "Snare", exact: true }).click();
  await pause();
  say("after add:", await picks(), "| notice:", await page.locator(".notice").allInnerTexts());
  for (const [name, key] of [["Highest key", "ArrowUp"], ["Level", "ArrowDown"], ["Tune", "ArrowUp"]]) {
    await panel.getByRole("group", { name: /^Settings of/ }).getByRole("slider", { name, exact: true }).focus();
    await page.keyboard.press(key);
    await pause();
  }
  say("after turning:", await picks());
  say("saved:\n" + saved());
  await shot("panel");
  await panel.getByRole("button", { name: "Remove Snare" }).click();
  await pause();
  say("after remove:", await picks(), "| notice:", await page.locator(".notice").allInnerTexts());
  await page.locator(".notice", { hasText: "Removed" }).getByRole("button", { name: "Undo" }).click();
  await pause();
  say("after undo:", await picks());
  await page.setViewportSize({ width: 1080, height: 700 });
  await pause();
  await shot("small");
  say("faults:", faults.join("; ") || "none");
} catch (e) {
  say("stopped:", e.message);
  await shot("stopped");
}
await browser.close();
dawai.kill();
process.exit(0);
