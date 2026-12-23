// A reviewer's trial for #438, not for main. The window as it's built, on the real dawai: what's copied from the steps lets an agent in.
// In app: node scratch/trial-438.ts <the dawai program> <an empty folder for pictures>. It never prints a key: only "yes" or "NO".
import { spawn, type ChildProcess } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium, type Page } from "playwright";
import { build, preview } from "vite";

const [program, pictures] = process.argv.slice(2).map((p) => resolve(p));
if (!program || !pictures) throw new Error("Give the dawai program and a folder for pictures");
mkdirSync(pictures, { recursive: true });
const home = mkdtempSync(join(tmpdir(), "trial-438-")), data = join(home, "data"), outDir = join(home, "window");
const configFile = fileURLToPath(new URL("../window/vite.config.ts", import.meta.url));
await build({ configFile, logLevel: "error", build: { outDir } });
const server = await preview({ configFile, logLevel: "error", preview: { host: "127.0.0.1", port: 5331, strictPort: false }, build: { outDir } });
const url = server.resolvedUrls!.local[0]!, origin = new URL(url).origin;
const browser = await chromium.launch();

let bad = 0;
const check = (what: string, ok: boolean) => { if (!ok) bad++; console.log(`${ok ? "yes" : "NO "}  ${what}`); };
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const keyNow = () => readFileSync(join(data, "agents-key"), "utf8").trim();
const running = () => JSON.parse(readFileSync(join(data, "running.json"), "utf8")) as { agents_port: number | null; window_port: number; window_secret: string };

let dawai: ChildProcess | undefined, streams = "";
/** Gives once it's ready. */
async function start(agents: number) {
  const d = (dawai = spawn(program!, ["--data", data, "--agents-port", String(agents), "--window-port", "0", "--window-page", origin, "--first-song", "--stepped"], { cwd: home, env: { ...process.env, HOME: home }, stdio: ["pipe", "pipe", "pipe"] }));
  let out = "";
  d.stdout!.on("data", (t) => { out += t; streams += t; });
  d.stderr!.on("data", (t) => { streams += t; });
  for (let i = 0; !out.includes("\n"); i++) {
    if (d.exitCode !== null || i > 600) throw new Error("dawai didn't start"); // what it said may be looked up by hand
    await wait(50);
  }
}
async function stop() {
  const d = dawai!;
  if (d.exitCode === null) { const gone = new Promise((r) => d.once("exit", r)); d.kill("SIGTERM"); await gone; }
}

/** What an agent's app does with the address. */
async function call(address: string, name: string, args: object) {
  const r = await fetch(address, { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } }) });
  const body = r.status === 200 ? ((await r.json()) as { result?: { isError?: boolean; content: { text: string }[] } }) : undefined;
  return { status: r.status, wrong: !body?.result || !!body.result.isError, text: body?.result?.content[0]?.text ?? "" };
}

const urls: string[] = [], logs: string[] = [];
async function open() {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  await context.grantPermissions(["clipboard-read", "clipboard-write"], { origin });
  const page = await context.newPage();
  page.setDefaultTimeout(15_000);
  page.on("request", (r) => urls.push(r.url()));
  page.on("websocket", (w) => urls.push(w.url()));
  page.on("console", (m) => logs.push(m.text()));
  page.on("pageerror", (e) => logs.push(e.message));
  await page.route("**/where", (r) => { try { const { window_port: port, window_secret: secret } = running(); return r.fulfill({ json: { port, secret } }); } catch { return r.fulfill({ status: 503 }); } });
  await page.goto(url);
  return page;
}
const button = (page: Page) => page.locator(".topbar").getByRole("button", { name: "Connect an agent" });
const steps = (page: Page) => page.getByRole("dialog", { name: /^Connect (an|another) agent$/ });
/** Presses the first Copy or the second, and gives what's really on the clipboard. */
async function copied(page: Page, which: 0 | 1) {
  await page.evaluate(() => navigator.clipboard.writeText("nothing"));
  await steps(page).locator(".copybox button").nth(which).click();
  for (let i = 0; i < 100; i++) { const text = await page.evaluate(() => navigator.clipboard.readText()); if (text !== "nothing") return text; await wait(20); }
  return "nothing";
}
const shows = async (page: Page, key: string) => (await page.content()).includes(key) || (await page.evaluate(() => JSON.stringify([location.href, { ...localStorage }, { ...sessionStorage }, document.title]))).includes(key);
const files = (at: string): string[] => readdirSync(at).flatMap((f) => { const p = join(at, f); return statSync(p).isDirectory() ? files(p) : [p]; });

try {
  // 1. The button is there, on the real dawai, and what's copied lets an agent in, which then changes the song.
  await start(0);
  const page = await open(), key = keyNow(), port = running().agents_port!;
  await button(page).waitFor();
  check("the button is there with the real dawai, with its words", (await button(page).innerText()) === "Connect an agent");
  check("the key isn't in the page before it's asked for", !(await shows(page, key)));
  await button(page).click();
  await steps(page).getByRole("listitem").first().waitFor();
  await page.screenshot({ path: join(pictures!, "1-steps.png") });
  const command = await copied(page, 0), address = await copied(page, 1);
  check("the address that's copied is where agents connect", address === `http://127.0.0.1:${port}/mcp/${key}`);
  check("the command that's copied is the one for Claude Code, with that address", command === `claude mcp add --scope user --transport http dawai ${address}`);
  check("the page shows dots, and the key nowhere, while the steps are open", (await steps(page).innerText()).includes("••••••••") && !(await shows(page, key)));
  const first = await call(address, "look", {}), me = /^You are ([^.]+)\./.exec(first.text)?.[1] ?? "";
  check("an agent gets in with it, and gets a name", !first.wrong && !!me);
  await page.locator(".notice", { hasText: `${me} is here.` }).waitFor();
  check("the window says who came, and the steps stay open", await steps(page).isVisible());
  check("the button is a +", (await button(page).innerText()) === "+");
  await page.screenshot({ path: join(pictures!, "2-an-agent-came.png") });
  const edit = await call(address, "edit", { me, steps: [{ set: { "song.tempo": 137 } }], say: "a reviewer's trial" });
  check("it can change the song", !edit.wrong);
  if (edit.wrong) console.log("     it was refused:", edit.text.slice(0, 200));
  await page.keyboard.press("Escape");
  await page.locator(".topbar").getByText("137 bpm").first().waitFor();
  check("and the window shows that", true);
  check("a key that's nearly right is refused", (await call(address.slice(0, -1) + (address.endsWith("0") ? "1" : "0"), "look", {})).status !== 200);

  // 2. dawai starts again, on the same port as the owner's always is.
  await stop();
  await page.getByText("dawai has stopped").first().waitFor();
  await button(page).click();
  await steps(page).getByText("it isn’t answering").waitFor();
  check("while dawai is gone the steps say so, and show no address", (await steps(page).getByRole("listitem").count()) === 0 && !(await shows(page, key)));
  await start(port);
  await steps(page).getByRole("listitem").first().waitFor();
  check("once it's back the steps come by themselves", true);
  check("the address is the same, and Once is enough", (await copied(page, 1)) === address && (await steps(page).innerText()).includes("Once is enough"));
  check("the agent comes back as who it was", (await call(address, "look", { me })).text.startsWith(`You are ${me}, as before`));
  await page.context().close();
  await stop();

  // 3. The key's file is damaged.
  writeFileSync(join(data, "agents-key"), key.slice(1));
  await start(port);
  const again = await open(), second = keyNow();
  check("there's a new key", second !== key && second.length === key.length);
  await button(again).click();
  await steps(again).getByText("The old key was damaged").waitFor();
  await again.screenshot({ path: join(pictures!, "3-new-key.png") });
  const anew = await copied(again, 0), now = await copied(again, 1);
  check("the command takes the old address out first", anew === `claude mcp remove --scope user dawai; claude mcp add --scope user --transport http dawai ${now}`);
  check("the new address lets an agent in, and the old one doesn't", !(await call(now, "look", {})).wrong && (await call(address, "look", {})).status !== 200);
  await again.context().close();
  await stop();

  // 4. Another program has the port.
  const other = createServer().listen(port, "127.0.0.1");
  await new Promise((r) => other.once("listening", r));
  await start(port);
  const taken = await open();
  await button(taken).click();
  await steps(taken).getByText(`Agents can’t connect right now: port ${port} is taken by another program.`).waitFor();
  check("with the port taken it says why, and shows no steps", (await steps(taken).getByRole("listitem").count()) === 0);
  await taken.screenshot({ path: join(pictures!, "4-port-taken.png") });
  await taken.context().close();
  await stop();
  other.close();

  // Where the keys ended up in all of that.
  for (const [name, k] of [["first", key], ["damaged", key.slice(1)], ["second", second]] as const) {
    check(`the ${name} key is in no address the page opened, and nothing it logged`, ![...urls, ...logs].some((t) => t.includes(k)));
    check(`the ${name} key is in nothing dawai said`, !streams.includes(k));
    check(`the ${name} key is in no file but agents-key`, !files(data).some((f) => !f.endsWith("agents-key") && readFileSync(f, "latin1").includes(k)));
  }
} catch (e) {
  bad++;
  // What went wrong could have an address in it.
  let said = String((e as Error).message);
  try { said = said.replaceAll(keyNow(), "(key)"); } catch { /* no key yet */ }
  console.log("NO   it stopped here:", said.replace(/\/mcp\/[0-9a-f]+/g, "/mcp/(key)").slice(0, 1500));
} finally {
  if (dawai && dawai.exitCode === null) dawai.kill("SIGKILL");
  await browser.close();
  await server.close();
  rmSync(home, { recursive: true, force: true });
}
console.log(bad ? `${bad} went wrong` : "All of it is as it should be");
process.exit(bad ? 1 : 0);
