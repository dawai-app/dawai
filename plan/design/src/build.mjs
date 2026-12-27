// Puts the design in one file that opens by itself: node plan/design/src/build.mjs
// The lettering comes from the app's own copy, so run `npm install` in app/ first.
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
const here = dirname(fileURLToPath(import.meta.url)), read = (f) => readFileSync(join(here, f), "utf8");
const font = readFileSync(join(here, "../../../app/node_modules/@fontsource-variable/archivo/files/archivo-latin-wdth-normal.woff2")).toString("base64");
writeFileSync(join(here, "../index.html"), `<!doctype html><html lang="en"><meta charset="utf-8"><title>dawai, drawing F</title>
<!-- A drawing, not dawai: nothing here makes a sound. Lettering: Archivo, SIL Open Font License. -->
<style>@font-face { font-family: Archivo; src: url(data:font/woff2;base64,${font}) format("woff2"); font-weight: 100 900; font-stretch: 62% 125%; }
${read("base.css")}${read("f.css")}${read("bar.css")}</style>
<div id="strip"><b>Drawing F: the one we recommend, the best of A, B, D and E</b><span>Song <button data-kind="busy">Busy</button><button data-kind="empty">Nearly empty</button></span><span>Window <button data-size="large">1440 × 900</button><button data-size="small">1080 × 600</button></span><span>Also <button data-state="">Ordinary</button><button data-state="live">Looping, solo</button><button data-state="unsaved">Not saved</button><button data-state="stopped">dawai stopped</button></span><span>No sound: it’s a drawing. Drag from the browser to a track, between two effects, or to Master. Right-click anything. ⇧-click knobs and levels to select several.</span></div>
<div id="win"><div id="body"></div><svg id="wires" aria-hidden="true"></svg><div id="note" hidden></div><div id="pop" role="dialog" hidden></div><div id="tip" role="tooltip" hidden></div><i id="line" hidden></i><div id="ghost" hidden></div></div>
<script>${read("song.js")}${read("parts.js")}${read("graph.js")}${read("f.js")}${read("bar.js")}start();</script></html>`);
