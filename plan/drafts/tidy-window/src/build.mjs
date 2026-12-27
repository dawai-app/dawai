// Puts each drawing in one file that opens by itself: node src/build.mjs <folder with Archivo's woff2>
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
const here = dirname(fileURLToPath(import.meta.url)), read = (f) => readFileSync(join(here, f), "utf8"), font = readFileSync(join(process.argv[2], "archivo-latin-wdth-normal.woff2")).toString("base64");
const NAMES = { a: "A: browser left, devices along the bottom", b: "B: the mixer under every view", c: "C: tracks open where they are", d: "D: one list of tracks, the sound always open", e: "E: calm, one panel for what you choose", f: "F: the one we recommend, the best of A, B, D and E" };
for (const k of ["a", "b", "c", "d", "e", "f"].filter((k) => existsSync(join(here, k + ".js")))) writeFileSync(join(here, "..", `design-${k}.html`), `<!doctype html><html lang="en"><meta charset="utf-8"><title>dawai, drawing ${k.toUpperCase()}</title>
<!-- A drawing, not dawai: nothing here makes a sound. Lettering: Archivo, SIL Open Font License. -->
<style>@font-face { font-family: Archivo; src: url(data:font/woff2;base64,${font}) format("woff2"); font-weight: 100 900; font-stretch: 62% 125%; }
${read("base.css")}${k === "f" ? read("a.css") : ""}${read(k + ".css")}</style>
<div id="strip"><b>Drawing ${NAMES[k]}</b><span>Song <button data-kind="busy">Busy</button><button data-kind="empty">Nearly empty</button></span><span>Window <button data-size="large">1440 × 900</button><button data-size="small">1080 × 600</button></span><span>Also <button data-state="">Ordinary</button><button data-state="live">Looping, solo</button><button data-state="unsaved">Not saved</button><button data-state="stopped">dawai stopped</button></span><span>No sound: it’s a drawing. Drag from the browser to a track, between two effects, or to Master. Right-click anything.</span></div>
<div id="win"><div id="body"></div><svg id="wires" aria-hidden="true"></svg><div id="note" hidden></div><div id="pop" role="dialog" hidden></div><div id="tip" role="tooltip" hidden></div><i id="line" hidden></i><div id="ghost" hidden></div></div>
<script>${read("song.js")}${read("parts.js")}${read("graph.js")}${read(k + ".js")}start();</script></html>`);
