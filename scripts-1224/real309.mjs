// #309 for real: a window's panel starts its group again five times over First song. node real309.mjs <dawai>
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { createInterface } from "node:readline";
const BIN = process.argv[2], R = "/work/real309-" + process.pid, page = "http://127.0.0.1:45671";
mkdirSync(R + "/songs", { recursive: true });
const d = spawn(BIN, ["--data", R + "/data", "--agents-port", "0", "--window-port", "0", "--first-song", "--stepped", "--songs", R + "/songs", "--window-page", page], { env: { ...process.env, HOME: R } });
d.stderr.on("data", (x) => console.log("STDERR", String(x)));
setTimeout(() => { console.log("TOO LONG"); d.kill("SIGKILL"); process.exit(1); }, 15000).unref();
await new Promise((r) => createInterface({ input: d.stdout }).once("line", r));
const run = JSON.parse(readFileSync(R + "/data/running.json", "utf8"));
const ws = new WebSocket(`ws://127.0.0.1:${run.window_port}`, { headers: { origin: page } });
const waits = [], all = [];
ws.onmessage = (m) => { if (process.env.ALL && typeof m.data === "string") console.log("<", m.data.slice(0,300)); if (typeof m.data !== "string") return; const j = JSON.parse(m.data); all.push(j); for (const w of [...waits]) if (w.f(j)) { waits.splice(waits.indexOf(w), 1); w.r(j); } };
const until = (f) => new Promise((r) => waits.push({ f, r }));
const say = (j) => ws.send(JSON.stringify(j));
await new Promise((r, no) => { ws.onopen = r; ws.onerror = (e) => no(e.message ?? e); });
let n = 0;
const ask = async (j) => { const a = ++n; const has = (x) => x && typeof x === "object" && (x.ask === a && (x.is === undefined || x.is === "answer" || x.is === "refused") ? x : Object.values(x).map(has).find(Boolean)); const got = until(has); say({ ...j, ask: a }); const m = await got; const { number, wrong, fix, causes } = has(m); return { number: number ?? m.change?.edit, wrong, fix, causes, lines: m.change?.lines, group: m.change?.group, title: m.change?.title }; };
try {
  const whole = until((j) => j.is === "whole");
  say({ is: "hello", version: 1, secret: run.window_secret });
  const w = await whole;
  const text = JSON.stringify(w); console.log("whole has", Object.keys(w).join(" "));
  const recs = w.records ?? w.song?.records ?? w.song; const list = Array.isArray(recs) ? recs : Object.entries(recs).map(([id, r]) => ({ id, ...r }));
  const notes = list.filter((r) => /^x\d+/.test(r.id)); console.log(notes.length, "notes; the first", JSON.stringify(notes[0]));
  const [a, b] = notes; const start = a.vel ?? a.fields?.vel;
  for (const vel of [90, 70, 50, 30, 20]) console.log(vel, JSON.stringify(await ask({ is: "edit", group: "swing 1", again: vel !== 90, steps: [{ set: a.id, field: "vel", now: vel }, ...(vel === 70 ? [{ remove: b.id }] : [])] })));
  const last = await ask({ is: "edit", group: "swing 1", again: true, steps: [] }); console.log("back to nothing", JSON.stringify(last));
  const one = await ask({ is: "edit", group: "swing 1", again: true, steps: [{ set: a.id, field: "vel", now: 11 }] }); console.log("once more", JSON.stringify(one));
  console.log("undo", JSON.stringify(await ask({ is: "undo", number: one.number })));
  console.log("without a group", JSON.stringify(await ask({ is: "edit", again: true, steps: [] })));
  console.log("start velocity", start);
  const said = all.filter((j) => JSON.stringify(j).includes(`"${a.id}"`) && j.is !== "whole"); for (const s of said) console.log(JSON.stringify(s).slice(0, 420));
} finally { d.kill("SIGTERM"); await new Promise((r) => d.on("exit", r)); rmSync(R, { recursive: true, force: true }); }
