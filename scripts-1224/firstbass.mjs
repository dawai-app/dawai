import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { createInterface } from "node:readline";
const BIN = process.argv[2], R = "/work/realfb" + process.pid; mkdirSync(R + "/songs", { recursive: true });
const d = spawn(BIN, ["--data", R + "/data", "--agents-port", "0", "--window-port", "0", "--stepped", "--first-song", "--songs", R + "/songs"], { env: { ...process.env, HOME: R } });
d.stderr.on("data", (x) => console.log("STDERR", String(x)));
const at = await new Promise((r) => createInterface({ input: d.stdout }).once("line", (l) => r(JSON.parse(l))));
const key = readFileSync(R + "/data/agents-key", "utf8").trim();
const call = async (name, args) => (await (await fetch(`http://127.0.0.1:${at.agents_port}/mcp/${key}`, { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } }) })).json()).result.content[0].text;
try { const f = await call("look", {}); console.log(f); const me = /You are (\w+)/.exec(f)[1];
  for (const w of process.argv.slice(3)) console.log("=====", w, "\n" + await call("look", { me, at: [w] }));
} finally { d.kill("SIGTERM"); await new Promise((r) => d.on("exit", r)); rmSync(R, { recursive: true, force: true }); }
