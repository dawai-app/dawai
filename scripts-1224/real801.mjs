// #801 for real: an agent's change waits on a clip that plays, and a cut comes. node real801.mjs <dawai>
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { createInterface } from "node:readline";
const BIN = process.argv[2], R = "/work/real801-" + process.pid, page = "http://127.0.0.1:45672";
mkdirSync(R + "/songs", { recursive: true });
const d = spawn(BIN, ["--data", R + "/data", "--agents-port", "0", "--window-port", "0", "--first-song", "--stepped", "--songs", R + "/songs", "--window-page", page], { env: { ...process.env, HOME: R } });
d.stderr.on("data", (x) => console.log("STDERR", String(x).slice(0, 300)));
setTimeout(() => { console.log("TOO LONG"); d.kill("SIGKILL"); process.exit(1); }, 25000).unref();
const lines = createInterface({ input: d.stdout }); const at = await new Promise((r) => lines.once("line", (l) => r(JSON.parse(l))));
const run = JSON.parse(readFileSync(R + "/data/running.json", "utf8")), key = readFileSync(R + "/data/agents-key", "utf8").trim();
const go = (samples) => new Promise((r) => { lines.once("line", r); d.stdin.write(JSON.stringify({ do: "go on", samples }) + "\n"); setTimeout(r, 700); });
let me; const call = async (name, args) => { const r = await (await fetch(`http://127.0.0.1:${at.agents_port}/mcp/${key}`, { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: { ...args, me } } }) })).json(); return (r.result.isError ? "REFUSED " : "") + r.result.content[0].text; };
const ws = new WebSocket(`ws://127.0.0.1:${run.window_port}`, { headers: { origin: page } }); const waits = [], all = [];
ws.onmessage = (m) => { if (typeof m.data !== "string") return; const j = JSON.parse(m.data); all.push(j); for (const w of [...waits]) if (w.f(j)) { waits.splice(waits.indexOf(w), 1); w.r(j); } };
const until = (f) => new Promise((r) => waits.push({ f, r })); await new Promise((r) => (ws.onopen = r));
let n = 0; const ask = async (j) => { const a = ++n; const got = until((x) => JSON.stringify(x).includes(`"ask":${a}`)); ws.send(JSON.stringify({ ...j, ask: a })); return got; };
const short = (x) => JSON.stringify(x).slice(0, 500);
try {
  me = /You are (\w+)/.exec(await call("look", {}))[1];
  const whole = until((j) => j.is === "whole"); ws.send(JSON.stringify({ is: "hello", version: 1, secret: run.window_secret })); const { song } = await whole;
  const clip = song.find((r) => r.kind === "clip" && r.at === 0 && r.for >= 32 && song.some((x) => x.kind === "note" && x.in === r.id)); const track = song.find((r) => r.id === clip.in);
  console.log("clip", short(clip), "on", track.name);
  console.log("play", short(await ask({ is: "play" }))); await go(130000); await go(4800);
  console.log("AGENT:", await call("edit", { when: "4 bars", steps: [{ shape: clip.id, with: "octave up" }] }));
  const seen = all.length;
  console.log("SPLIT:", short(await ask({ is: "edit", steps: [{ do: "split_clip", as: "?second", id: clip.id, at: clip.at + 20 }] })));
  await go(4800); await new Promise((r) => setTimeout(r, 200));
  for (const j of all.slice(seen)) if (!["levels", "moving"].includes(j.is)) console.log("<", short(j));
  console.log("AGENT LOOKS:", (await call("look", {})).slice(0, 900));
  // Now the other way: the agent's own cut waits with its change.
  console.log("AGENT 2:", await call("edit", { when: "4 bars", steps: [{ shape: clip.id, with: "octave down" }] }));
  console.log("AGENT CUTS:", await call("edit", { when: "bar", steps: [{ clear: track.name, bars: "3" }] }));
} finally { d.kill("SIGTERM"); await new Promise((r) => d.on("exit", r)); rmSync(R, { recursive: true, force: true }); }
