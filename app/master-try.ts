// The real window on a real dawai: an agent's level waits, and a person presses an arrow key and drags.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { mkdtempSync, readFileSync, existsSync, mkdirSync } from "node:fs";
import { createInterface } from "node:readline";
import { extname, join } from "node:path";
import { chromium } from "playwright";
const pass = (ms: number) => new Promise((r) => setTimeout(r, ms));
const out = process.env.SHOTS!; mkdirSync(out, { recursive: true });
const browser = await chromium.launch();
for (const way of ["Clips", "Sound"]) {
const data = mkdtempSync("/tmp/dawai-"), dist = "dist/window";
const server = createServer((ask, answer) => {
  const path = (ask.url ?? "/").split("?")[0]!;
  if (path === "/where") {
    try { const at = JSON.parse(readFileSync(join(data, "running.json"), "utf8")); answer.setHeader("content-type", "application/json"); return void answer.end(JSON.stringify({ port: at.window_port, secret: at.window_secret })); }
    catch { answer.statusCode = 503; return void answer.end(); }
  }
  const file = join(dist, path === "/" ? "index.html" : path);
  if (!existsSync(file)) { answer.statusCode = 404; return void answer.end(); }
  answer.setHeader("content-type", ({ ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2" } as Record<string, string>)[extname(file)] ?? "application/octet-stream");
  answer.end(readFileSync(file));
});
await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
const page = `http://127.0.0.1:${(server.address() as { port: number }).port}`;
const dawai = spawn("../target/debug/dawai", ["--data", data, "--first-song", "--songs", mkdtempSync("/tmp/songs-"), "--stepped", "--agents-port", "0", "--window-port", "0", "--window-page", page], { stdio: ["pipe", "pipe", "inherit"] });
const lines = createInterface({ input: dawai.stdout })[Symbol.asyncIterator]();
const first = JSON.parse((await lines.next()).value);
const _does = async (what: object) => { dawai.stdin.write(JSON.stringify(what) + "\n"); return JSON.parse((await lines.next()).value) as { loudest?: number }; };
const key = readFileSync(join(data, "agents-key"), "utf8").split("\n")[0];
let me: string | undefined;
const agent = async (name: string, fields: object) => {
  const reply = await (await fetch(`http://127.0.0.1:${first.agents_port}/mcp/${key}`, { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: { ...fields, ...(me && { me }) } } }) })).json() as { result: { content: { text: string }[] } };
  return reply.result.content[0]!.text;
};
me = /^You are ([^.,]+)/.exec(await agent("look", {}))?.[1];
const tab = await browser.newPage({ viewport: { width: 1080, height: 720 } });
tab.setDefaultTimeout(8000);
tab.on("pageerror", (e) => console.log("PAGE ERROR", e.message));
await tab.goto(page);
let n = 0;
const picture = async (what: string) => { await pass(350); await tab.screenshot({ path: `${out}/${way}-${++n}-${what}.png` }); };
const step = async (what: string, does: () => Promise<unknown>) => { try { await does(); console.log(`${way}: ${what}: done`); } catch (e) { console.log(`${way}: ${what}: NOT POSSIBLE: ${String(e).split("\n")[0]}`); } await picture(what.replace(/[^A-Za-z]+/g, "-")); };
const says = async () => {
  await pass(300);
  console.log("   panel:", JSON.stringify(await tab.evaluate(() => ({
    editor: document.querySelector(".editor")?.getAttribute("aria-label"), view: [...document.querySelectorAll('.topbar [aria-pressed="true"], .topbar [aria-selected="true"], .topbar .on')].map((e) => e.textContent), tabs: [...document.querySelectorAll('[role="tab"][aria-selected="true"]')].map((e) => e.textContent),
    boxes: [...document.querySelectorAll(".editor .patch .node")].map((e) => ({ x: Math.round(e.getBoundingClientRect().x), says: (e as HTMLElement).innerText.replace(/\s+/g, " ").slice(0, 60) })).sort((a, b) => a.x - b.x),
    masterRow: [...document.querySelectorAll(".sound-row.master [data-box]")].map((e) => (e as HTMLElement).innerText.replace(/\s+/g, " ")), where: [...document.querySelectorAll(".sounds .where, .sounds .effects-go")].map((e) => e.textContent), notice: [...document.querySelectorAll(".notice")].map((e) => (e as HTMLElement).innerText.replace(/\s+/g, " ")) }))));
};
const view = (name: string) => tab.getByRole("tab", { name: new RegExp("^" + name) }).first().click();
await tab.locator(".song-track").first().waitFor({ timeout: 20_000 });
await step(`open ${way}`, () => view(way));
await says();
await step("press Master", () => tab.getByRole("button", { name: "Master: show its sound" }).first().click());
await says();
await step("open Sounds", () => tab.getByRole("tab", { name: "Sounds" }).click());
await says();
for (const effect of ["Filter", "Echo"]) { await step(`Add ${effect}`, () => tab.locator(".sounds").getByRole("button", { name: `Add ${effect}`, exact: true }).click()); await pass(500); await says(); }
await step("open the Master tab at the right", () => tab.getByRole("tab", { name: /^Master/ }).click());
for (const other of ["Song", "Clips", "Sound"]) { await step(`then look in ${other}`, () => view(other)); await says(); }
console.log("agent reads Master:", await agent("look", { at: ["Master"] }));
await tab.close(); dawai.kill(); server.close();
}
await browser.close();
process.exit(0);
