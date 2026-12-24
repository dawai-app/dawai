// The real program with First song on a stepped clock: a window that plays, pauses and jumps, and an agent that edits.
import { spawn } from "node:child_process"; import { mkdtempSync, mkdirSync, readFileSync, readdirSync } from "node:fs"; import { createInterface } from "node:readline"; import { tmpdir } from "node:os";
const R = mkdtempSync(tmpdir() + "/real-"); mkdirSync(R + "/songs"); let bad = 0;
const must = (what, is, more = "") => { console.log(is ? "ok " : "BAD", what, more); if (!is) bad++; };
const p = spawn(process.argv[2], ["--data", R + "/data", "--agents-port", "0", "--window-port", "0", "--songs", R + "/songs", "--first-song", "--stepped"], { cwd: R, env: { ...process.env, HOME: R } });
p.stderr.on("data", (x) => console.log("STDERR", String(x)));
const waits = []; createInterface({ input: p.stdout }).on("line", (l) => waits.shift()?.(JSON.parse(l)));
const next = () => new Promise((r) => waits.push(r)), out = (m) => { const n = next(); p.stdin.write(JSON.stringify(m) + "\n"); return n; };
const at = await next(), key = readFileSync(R + "/data/agents-key", "utf8").trim();
const secret = readdirSync(R + "/data").map((f) => { try { return JSON.parse(readFileSync(R + "/data/" + f, "utf8")).window_secret; } catch {} }).find(Boolean);
const heard = []; const ws = new WebSocket(`ws://127.0.0.1:${at.window_port}`), answers = new Map(); let n = 0, hi;
const hello = new Promise((r) => (hi = r)); ws.onmessage = async (e) => { const m = JSON.parse(typeof e.data === "string" ? e.data : await e.data.text()); heard.push(m); if (m.is === "hello" || m.is === "no") hi(m); if (m.ask) answers.get(m.ask)?.(m); };
await new Promise((r) => (ws.onopen = r)); ws.send(JSON.stringify({ is: "hello", version: 1, secret })); must("the window is let in", (await hello).is === "hello");
const win = (is, f = {}) => { const ask = ++n; ws.send(JSON.stringify({ is, ask, ...f })); return Promise.race([new Promise((r) => answers.set(ask, r)), new Promise((r) => setTimeout(() => r({ none: true }), 3000))]); };
const tool = async (name, a) => { const r = await (await fetch(`http://127.0.0.1:${at.agents_port}/mcp/${key}`, { method: "POST", body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: a } }) })).json(); if (r.result.isError) console.log("REFUSED", r.result.content[0].text.slice(0, 300)); return r.result.content[0].text; };
const go = (samples) => out({ do: "go on", samples }), place = async () => { const s = await out({ do: "what's sounding" }); return (s.bar - 1) * 4 + s.beat - 1; }, near = (a, b, by = 0.06) => Math.abs(a - b) <= by;
const look = await tool("look", {}), me = /You are ([^.,]+)/.exec(look)[1]; const beat = 60 / Number(/(\d+(?:\.\d+)?) bpm/i.exec(look)?.[1] ?? 120) * 48000; console.log("a beat is", beat, "samples");
const last = (is) => heard.filter((m) => m.is === is).at(-1), bar = async () => Math.floor((await place()) / 4 + 0.02) + 1, B = Math.round(beat * 4);
const show = async (what, a) => { const t = await tool(what, a); console.log("   >", t.split("\n").slice(0, 5).join(" / ").slice(0, 420)); return t; };
await win("play"); await win("jump", { at: 64 }); await win("loop", { from: 64, to: 80 }); await go(B + 3000); console.log("in bar", await bar());
const level = async () => /(-?[\d.]+) (?:dB)/.exec((await tool("look", { at: "bass.level" })).split("\n").find((x) => /level/i.test(x)) ?? "")?.[1];
await show("edit", { me, when: "bar 17", steps: [{ set: { "bass.level": "-20 dB" } }] });
const still = async () => { const w = [...heard].reverse().find((m) => m.is === "waiting" || m.waiting); return (w?.waiting ?? []).length; };
let seen = [], last_n = await still();
for (let k = 0; k < 40 && seen.length < 1; k++) { await go(B / 8 | 0); await new Promise((r) => setTimeout(r, 40)); const n = await still(), p = await place() / 4 + 1; console.log("  at bar", p.toFixed(2), "waiting", n); if (n < last_n) seen.push(p); last_n = n; }
must("the change landed at the top of the next round", seen[0] >= 16.9 && seen[0] < 17.2, seen[0]);
await show("look", { at: "bass.level" });
p.kill(); process.exit(bad);