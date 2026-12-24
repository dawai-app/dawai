// #697: player-1's own calls, with three notes and three vibratos.
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { createInterface } from "node:readline";
const R = "/work/realpc", BIN = "/work/pieces/target/debug/dawai";
rmSync(R, { recursive: true, force: true }); mkdirSync(R + "/songs", { recursive: true });
const d = spawn(BIN, ["--data", R + "/data", "--agents-port", "0", "--window-port", "0", "--stepped", "--songs", R + "/songs"], { env: { ...process.env, HOME: R } });
d.stderr.on("data", (x) => console.log("STDERR", String(x)));
const at = await new Promise((r) => createInterface({ input: d.stdout }).once("line", (l) => r(JSON.parse(l))));
const key = readFileSync(R + "/data/agents-key", "utf8").trim();
const call = async (name, args) => (await (await fetch(`http://127.0.0.1:${at.agents_port}/mcp/${key}`, { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } }) })).json()).result.content[0].text;
try {
  const me = /You are (\w+)/.exec(await call("look", {}))[1];
  await call("project", { me, do: "new", name: "Birds" });
  await call("look", { me });
  for (const [i, by] of ["+0.1 st", "+0.25 st", "+0.5 st"].entries()) {
    const t = "bird" + i;
    const r = await call("edit", { me, steps: [{ add: "track", name: t }, { add: "node", is: "notes", name: "Whistle", to: t, inside: [{ is: "tone", name: "Sine", set: { level: "-14 dB" } }, { is: "free_lfo", name: "Flutter", set: { speed: "11 Hz" } }] }, { connect: t + "/flutter", to: t + "/sine.tune", by }] });
    if (!/is in the song/.test(r)) console.log(r);
    for (const n of ["A5", "C7", "G7"]) console.log(by, n, "->", (await call("hear", { me, what: [t], note: n + " 4 v105" })).split("\n").filter((l) => /pitch/.test(l)).join(" "));
  }
} finally { d.kill("SIGTERM"); await new Promise((r) => d.on("exit", r)); }
