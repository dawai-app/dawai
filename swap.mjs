import fs from "node:fs"; import http from "node:http"; import { spawn } from "node:child_process"; import readline from "node:readline";
const bin = process.argv[2], pause = (ms) => new Promise((d) => setTimeout(d, ms));
class Win { // a window's connection
  constructor(port) { this.all = []; this.n = 0; this.waits = []; this.s = new WebSocket(`ws://127.0.0.1:${port}/`);
    this.s.onmessage = (e) => { const m = JSON.parse(e.data); this.all.push(m); this.waits = this.waits.filter(([f, d]) => !(f(m) && (d(m), true))); };
    this.open = new Promise((d) => { this.s.onopen = d; }); }
  next(f, ms = 15000) { return Promise.race([new Promise((d) => this.waits.push([f, d])), pause(ms).then(() => { throw Error("nothing came: " + f); })]); }
  say(m) { this.s.send(JSON.stringify(m)); }
  ask(m) { const ask = ++this.n, came = this.next((x) => x.ask === ask || x.answer?.ask === ask); this.say({ ...m, ask }); return came; }
}
async function run(what, from, to, starts, hand, after, waits) {
  console.log(`\n== ${what}: ${from} at ${starts}, swapped for ${to}, the hand at ${hand}`);
  const dir = fs.mkdtempSync("/tmp/try/s-"), data = dir + "/data";
  const d = spawn(bin, ["--data", data, "--agents-port", "0", "--window-port", "0", "--test-song", "1", "--stepped"], { env: { PATH: process.env.PATH, HOME: dir }, stdio: ["pipe", "pipe", "inherit"] });
  const lines = [], wants = []; readline.createInterface({ input: d.stdout }).on("line", (l) => { lines.push(l); wants.shift()?.(l); });
  const does = (o) => { const p = new Promise((r) => wants.push(r)); d.stdin.write(JSON.stringify(o) + "\n"); return p.then((l) => { const a = JSON.parse(l); if (!a.ok) throw Error(l); return a; }); };
  try {
    for (let i = 0; !fs.existsSync(data + "/running.json") && i < 200; i++) await pause(50);
    await pause(300); const is = JSON.parse(fs.readFileSync(data + "/running.json")), key = fs.readFileSync(data + "/agents-key", "utf8").trim(); // neither is ever printed
    let me = "";
    const agent = (tool, args) => new Promise((ok, no) => { const body = JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: tool, arguments: me ? { ...args, me } : args } });
      const q = http.request({ port: is.agents_port, host: "127.0.0.1", path: "/mcp/" + key, method: "POST", headers: { "content-length": Buffer.byteLength(body) } }, (r) => { let t = ""; r.on("data", (b) => t += b).on("end", () => { try { ok(JSON.parse(t).result.content[0].text); } catch { no(Error("reply " + r.statusCode + " " + t.slice(0, 200))); } }); }); q.on("error", no); q.end(body); });
    const w = new Win(is.window_port); await w.open; const whole = w.next((m) => m.is === "whole"), hello = w.next((m) => m.is === "hello");
    w.say({ is: "hello", version: 1, secret: is.window_secret }); const h = await hello; await whole;
    const places = new Win(is.window_port); await places.open; places.say({ is: "hello", version: 1, secret: is.window_secret, window: h.window });
    me = (await agent("look", {})).match(/^You are ([^.,]+)/)[1];
    console.log("agent adds:", (await agent("edit", { steps: [{ add: "node", is: from, name: "It", to: "bass", set: { amount: starts } }] })).split("\n")[0]);
    const node = async () => { const x = new Win(is.window_port); await x.open; const all = x.next((m) => m.is === "whole"); x.say({ is: "hello", version: 1, secret: is.window_secret }); const one = (await all).song.find((r) => r.id === id || (!id && r.name === "It")); x.s.close(); return one; };
    let id; const first = await node(); id = first.id;
    const bass = async (samples) => { let most = 0; const seen = places.all.length; for (let n = 0; n < samples; n += 2400) { await does({ do: "go on", samples: 2400 }); await pause(45); }
      for (const p of places.all.slice(seen)) for (const s of Object.values(p.levels ?? {})) most = Math.max(most, ...s); return (20 * Math.log10(Math.max(most, 1e-6))).toFixed(1) + " dB"; };
    const shows = async () => { const n = await node(); return `${n.is}, ${JSON.stringify(n.set ?? Object.fromEntries(Object.entries(n).filter(([k]) => k.startsWith("set"))))}`; };
    const turn = async (kind) => { const a = await w.ask({ is: kind, set: id, field: "set.amount", now: hand, group: "drag 1" }); return JSON.stringify(a); };
    await w.ask({ is: "play" }); console.log("plays:", await bass(48000));
    if (!after) { console.log("hand turns:", await turn("turn")); console.log("  loudest:", await bass(24000)); }
    console.log("agent swaps:", (await agent("edit", { ...(waits ? {} : { when: "now" }), steps: [{ swap: "bass/it", is: to }] })).split("\n").slice(0, 3).join(" | "));
    console.log("  the song has:", await shows());
    if (after) console.log("hand turns:", await turn("turn"));
    console.log("  loudest, hand still on:", await bass(12000), "| held:", JSON.stringify(w.all.filter((m) => m.is === "moved").at(-1)?.moved));
    console.log("lets go:", await turn("let_go")); console.log("  loudest:", await bass(24000)); console.log("  loudest, two bars on:", await bass(255000)); console.log("  the song has:", await shows());
    w.s.close(); places.s.close();
  } finally { d.kill(); await new Promise((r) => d.once("exit", r)); fs.rmSync(dir, { recursive: true }); }
}
await run("holds still, heard at once", "multiply", "drive", "100 %", 30, false, false);
await run("holds still, the swap waits", "multiply", "drive", "100 %", 30, false, true);
await run("moves while the swap waits", "drive", "multiply", "12 dB", 90, true, true);
process.exit(0);
