// #604, part 2, as an agent uses it: five short notes with gaps, then with Room after them.
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { createInterface } from "node:readline";
const R = "/work/realpc", BIN = "/work/pieces/target/debug/dawai";
rmSync(R, { recursive: true, force: true }); mkdirSync(R + "/songs", { recursive: true });
const d = spawn(BIN, ["--data", R + "/data", "--agents-port", "0", "--window-port", "0", "--stepped", "--songs", R + "/songs"], { env: { ...process.env, HOME: R } });
d.stderr.on("data", (x) => console.log("STDERR", String(x)));
const at = await new Promise((r) => createInterface({ input: d.stdout }).once("line", (l) => r(JSON.parse(l))));
const key = readFileSync(R + "/data/agents-key", "utf8").trim();
const call = async (name, args, show = 40) => {
  const t = Date.now(), r = await (await fetch(`http://127.0.0.1:${at.agents_port}/mcp/${key}`, { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } }) })).json();
  const x = r.result.content[0].text; console.log(`--- ${name}: ${Date.now() - t} ms${r.result.isError ? " REFUSED" : ""}\n${x.split("\n").slice(0, show).map((l) => l.slice(0, 400)).join("\n")}`); return x;
};
try {
  const me = /You are (\w+)/.exec(await call("look", {}, 1))[1];
  await call("project", { me, do: "new", name: "Birds" }, 1);
  await call("look", { me }, 3);
  const notes = [1, 2, 3, 4].map((b) => `1|${b} A4 .3 v100`).concat("2|1 A4 .3 v100").join("\n");
  await call("edit", { me, steps: [{ add: "track", name: "Bird" }, { add: "node", is: "notes", to: "bird", name: "Voice", inside: [{ is: "tone" }, { is: "envelope" }] }, { add: "clip", to: "bird", name: "Calls", at: "1|1", loop: "4 bars", for: "4 bars", notes }] }, 6);
  await call("hear", { me, bars: "1-3", what: ["bird"] });
  await call("hear", { me, bars: "1-3" }, 6);
  await call("edit", { me, steps: [{ add: "node", is: "room", to: "bird", name: "Hall", set: JSON.parse(process.argv[2] ?? "{}") }] }, 5);
  await call("hear", { me, bars: "1-3", what: ["bird"] });
  await call("hear", { me, note: "A4 1", what: ["bird"] });
} finally { d.kill("SIGTERM"); await new Promise((r) => d.on("exit", r)); }
