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
const ws = new WebSocket(`ws://127.0.0.1:${at.window_port}`), answers = new Map(); let n = 0, hi;
const hello = new Promise((r) => (hi = r)); ws.onmessage = async (e) => { const m = JSON.parse(typeof e.data === "string" ? e.data : await e.data.text()); if (m.is === "hello" || m.is === "no") hi(m); if (m.ask) answers.get(m.ask)?.(m); };
await new Promise((r) => (ws.onopen = r)); ws.send(JSON.stringify({ is: "hello", version: 1, secret })); must("the window is let in", (await hello).is === "hello");
const win = (is, f = {}) => { const ask = ++n; ws.send(JSON.stringify({ is, ask, ...f })); return Promise.race([new Promise((r) => answers.set(ask, r)), new Promise((r) => setTimeout(() => r({ none: true }), 3000))]); };
const tool = async (name, a) => { const r = await (await fetch(`http://127.0.0.1:${at.agents_port}/mcp/${key}`, { method: "POST", body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: a } }) })).json(); if (r.result.isError) console.log("REFUSED", r.result.content[0].text.slice(0, 300)); return r.result.content[0].text; };
const go = (samples) => out({ do: "go on", samples }), place = async () => { const s = await out({ do: "what's sounding" }); return (s.bar - 1) * 4 + s.beat - 1; }, near = (a, b, by = 0.06) => Math.abs(a - b) <= by;
const look = await tool("look", {}), me = /You are ([^.,]+)/.exec(look)[1]; const beat = 60 / Number(/(\d+(?:\.\d+)?) bpm/i.exec(look)?.[1] ?? 120) * 48000; console.log("a beat is", beat, "samples");
const a1 = await win("play"); console.log("   the window's answer:", JSON.stringify(a1)); await go(96000);
must("two seconds on", near(await place(), 96000 / beat), await place());
let worst = 0; for (const to of [8, 1.5, 20.25, 3, 12]) { await win("jump", { at: to }); await go(24000); worst = Math.max(worst, Math.abs((await place()) - to - (24000 - 464) / beat)); }
must("five jumps by hand, and each is where it should be half a second later", worst < 0.05, worst);
await win("jump", { at: 8 }); await win("jump", { at: 16 }); await go(24000); must("two jumps in a row: the last counts", near(await place(), 16 + 23536 / beat), await place());
const edits = []; for (let i = 0; i < 12; i++) { edits.push(tool("edit", { me, when: "now", steps: [{ set: { "bass.level": `${-3 - (i % 5)} dB` } }] })); await edits.at(-1); if (i % 3 === 0) await win("jump", { at: 4 * i }); await go(1700); }
await go(24000); must("edits and jumps mixed: it's where the last jump leads", near(await place(), 36 + (2 * 1700 + 1700 + 24000 - 464) / beat, 0.08), await place());
await tool("edit", { me, when: "bar", steps: [{ set: { "bass.mute": true } }] }); await go(Math.round(4 * beat) + 2000);
await tool("cue", { me, do: [{ play: "2|1" }] }); await go(100); await win("jump", { at: 0 }); await go(Math.round(4.2 * beat)); must("a jump by hand takes out the agent's cue", (await place()) > 4, await place());
await win("pause"); const b = await place(); await go(20000); must("a pause stays", near(await place(), b, 0.001)); await win("jump", { at: 10 }); await win("play"); await go(24000); must("jump while paused, then Play", near(await place(), 10 + 24000 / beat), await place());
for (const wait of [0, 480]) { await win("jump", { at: 24 }); await tool("edit", { me, when: "now", steps: [{ set: { "bass.level": `-${5 + wait / 480} dB` } }] }); await win("jump", { at: 6 }); if (wait) await go(wait); await win("pause"); must(`a jump, then Pause after ${wait / 48} ms: it stands there`, near(await place(), 6, 0.03), await place()); await win("play"); await go(4800); must("and goes on from there", near(await place(), 6 + 4800 / beat, 0.05), await place()); }

const sounding = async () => JSON.stringify(await out({ do: "what's sounding" }));
await tool("edit", { me, when: "now", steps: [{ add: "clip", to: "bass", name: "Three", row: true, loop: "3 beats", notes: "1|1 E2 1.5 v100\n1|3 G2 1 v100" }] }); await go(4800);
console.log("   ", (await tool("cue", { me, do: [{ launch: "bass/Three" }], when: "beat" })).slice(0, 200)); await go(Math.round(beat * 2)); console.log("   ", (await sounding()).slice(0, 300));
let still = true, there = 0; for (const to of [0, 30, 7.5, 16]) { await win("jump", { at: to }); await go(24000); there = Math.max(there, Math.abs((await place()) - to - (24000 - 464) / beat)); still &&= /"name":"Three"/.test(await sounding()); }
must("a launched clip plays on over four jumps", still && there < 0.05, there);
await tool("edit", { me, when: "now", steps: [{ set: { "bass/Three.loop": "2 beats" } }] }); await go(9600); await win("jump", { at: 4 }); await go(9600); must("its loop changed, and another jump", /"name":"Three"/.test(await sounding()));
await win("pause"); await go(4800); await win("play"); await go(48000); must("and it's there after a pause", /"name":"Three"/.test(await sounding()));
await tool("cue", { me, do: [{ back: "bass" }], when: "beat" }); await go(Math.round(beat * 2)); console.log("   ", (await sounding()).slice(0, 300));
const h = await out({ do: "how are you" }); must("nothing is switched off", !h.switched_off?.length, JSON.stringify({ late: h.late, off: h.switched_off, cant: h.cant_be_heard })); must("everything has landed", JSON.stringify(await out({ do: "has everything landed" })).includes("true"));
console.log(bad ? `FAILED ${bad}` : "PASSED"); p.kill(); process.exit(bad ? 1 : 0);
