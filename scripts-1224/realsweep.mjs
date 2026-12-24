// #604 part 1, as an agent uses it: the third round's songs, then the cost of one track of 32 bars.
// node realmoves.mjs <dawai> all|cost
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { createInterface } from "node:readline";
const [BIN, WHAT] = process.argv.slice(2), R = "/work/realmv" + process.pid;
mkdirSync(R + "/songs", { recursive: true });
const d = spawn(BIN, ["--data", R + "/data", "--agents-port", "0", "--window-port", "0", "--stepped", "--songs", R + "/songs"], { env: { ...process.env, HOME: R } });
d.stderr.on("data", (x) => console.log("STDERR", String(x)));
const at = await new Promise((r) => createInterface({ input: d.stdout }).once("line", (l) => r(JSON.parse(l))));
const key = readFileSync(R + "/data/agents-key", "utf8").trim();
let me, took;
const call = async (name, args) => {
  const t = performance.now();
  const r = await (await fetch(`http://127.0.0.1:${at.agents_port}/mcp/${key}`, { method: "POST", headers: { "content-type": "application/json", accept: "application/json, text/event-stream" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: { ...args, me } } }) })).json();
  took = performance.now() - t;
  const x = r.result.content[0].text; if (r.result.isError) console.log("REFUSED", name, x); return x;
};
const show = (what, said, all) => console.log(`-- ${what} (${took.toFixed(0)} ms)\n${all ? said : said.split("\n").filter((l) => /along the bars|loudness|one piece|measure one/.test(l)).map((l) => l.slice(0, 420)).join("\n")}`);
const song = async (s) => {
  await call("project", { do: "new", name: s });
  await call("look", {});
  const calls = readFileSync(`/work/calls/${s}.jsonl`, "utf8").trim().split("\n").map((l) => JSON.parse(l));
  for (const c of calls) if (c.tool === "edit" && !c.code) await call("edit", c.fields);
};
try {
  me = /You are (\w+)/.exec(await call("look", {}))[1];
  for (const s of ["pad", "reese", "synth"]) { await song(s); for (const bars of s === "pad" ? ["1-4", "1-8", "1-12"] : ["1-4"]) show(s + " " + bars, await call("hear", { what: [s], bars })); }
  await song("reese");
  if (WHAT === "all") {
    const long = { notes: "reese/Line", are: "1|1 F1 16 v110" };
    for (const pan of [0, 45, 75]) {
      const set = { set: { "reese/left.pan": `-${pan} %`, "reese/right.pan": `${pan} %` } };
      show(`reese, pan ${pan}, F1 16 over bars`, await call("hear", { what: ["reese"], bars: "1-4", steps: [set, long] }));
      show(`reese, pan ${pan}, as a note`, await call("hear", { what: ["reese"], note: "F1 16", steps: [set] }));
    }
    show("reese, its own line", await call("hear", { what: ["reese"], bars: "1-4" }), true);
    await song("synth");
    show("synth, A2 16 as a note", await call("hear", { what: ["synth"], note: "A2 16" }), true);
    show("synth, 1-8", await call("hear", { what: ["synth"], bars: "1-8" }));
    await song("pad");
    show("pad, 1-8", await call("hear", { what: ["pad"], bars: "1-8" }));
  } else {
    const all = [];
    for (let i = 0; i < 5; i++) { await call("hear", { what: ["reese"], bars: "1-32", steps: [{ notes: "reese/Line", are: "1|1 F1 16 v110" }] }); all.push(took); }
    console.log("one track, 32 bars:", all.map((t) => t.toFixed(0)).join(" "), "ms");
  }
} finally { d.kill("SIGTERM"); await new Promise((r) => d.on("exit", r)); rmSync(R, { recursive: true, force: true }); }
