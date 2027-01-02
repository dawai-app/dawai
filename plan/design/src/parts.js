// What all the drawings share: state, controls, dragging, the keyboard, tooltips and panels.
const S = { kind: "busy", size: "large", view: "clips", sel: "", tab: "Sound", browser: true, agents: true, half: "Devices", shut: {}, find: "", pre: null, play: true, open: null, unfold: {}, folders: { "Drum hits": true }, macro: -1, volume: 0.5, bank: 0, side: "browser", low: "mixer", drawer: true };
let song = busy(), past = [];
const $ = (q, at = document) => at.querySelector(q), $$ = (q, at = document) => [...at.querySelectorAll(q)];
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const all = () => [...song.tracks, song.master];
/** A track, or a rack, which holds devices the same way. */
const track = (id) => all().find((t) => t.id === id) ?? all().flatMap((t) => t.boxes).find((b) => b.rack && b.id === id);
const flat = (t) => t.boxes.flatMap((b) => (b.rack ? [b, ...b.boxes] : [b]));
const selected = () => track(S.sel) ?? song.tracks[0];
const db = (v) => (!v ? "Off" : `${Math.round((v - 0.85) * 60)} dB`.replace("-", "−"));
const small = () => S.size === "small";

// ——— icons, all drawn here, in thin lines ———
const SHAPE = { you: '<circle cx="6" cy="6" r="4.5"/>', moss: '<path d="M6 1.5L11 10.5H1z"/>', pico: '<path d="M1.8 1.8h8.4v8.4H1.8z"/>' };
const mark = (who, here = 1) => `<svg class="mark${here ? "" : " here"}" viewBox="0 0 12 12" aria-hidden="true">${SHAPE[who]}</svg>`;
const WHO = { you: "You", moss: "Moss", pico: "Pico" };
const ICONS = {
  connect: '<path d="M7 3.5L11.5 8 7 12.5 2.5 8z"/><path d="M14.5 5v6M11.5 8h6" transform="translate(-.5)"/>',
  auto: '<path d="M2 12.5C5 12.5 5 5 8 5s3 4 6 4"/><circle cx="8" cy="5" r="1.6"/>',
  autooff: '<path d="M2 12.5C5 12.5 5 5 8 5s3 4 6 4"/><path d="M3 2.5l11 12"/>',
  stop: '<path d="M8 2.5l5.5 10h-11z"/><path d="M2 2.5l12 11.5"/>',
  catch: '<path d="M3 9.5V13h10V9.5M8 2v7M5 6.5L8 9.5l3-3"/>',
  browser: '<path d="M2.5 3h11M2.5 8h5M2.5 13h5"/><circle cx="11" cy="10" r="2.6"/><path d="M13 12l2 2"/>',
  agents: '<path d="M2.5 3h11v8h-6l-3 2.5V11h-2z"/>',
  about: '<path d="M4 2h8v12H4zM6 5.5h4M6 8h4M6 10.5h2"/>',
  mixer: '<path d="M4 2v12M8 2v12M12 2v12"/><path d="M2.5 9.5h3M6.5 5h3M10.5 11h3" stroke-width="2.6"/>',
  macros: '<circle cx="8" cy="8" r="5.5"/><path d="M8 8l3-3.2"/>',
  loud: '<path d="M2.5 13V9M6 13V4M9.5 13V7M13 13V2.5"/>',
  volume: '<path d="M2.5 6.2v3.6H5L8.5 13V3L5 6.2zM11 5.8c1.3 1.3 1.3 3.1 0 4.4"/>',
  play: '<path d="M4.5 3l8 5-8 5z"/>', halt: '<path d="M4 4h8v8H4z"/>',
  folder: '<path d="M2 4h4.5L8 5.8h6V13H2z"/>', wave: '<path d="M2 8h1.5M5 5v6M7.5 3v10M10 6v4M12.5 7v2"/>',
  chain: '<path d="M1.5 5.5h4v5h-4zM10.5 5.5h4v5h-4zM5.5 8h5"/>', fx: '<path d="M2.5 5h11v6h-11z"/>', keys: '<path d="M2.5 3h11v10h-11zM6.2 3v6M9.8 3v6"/>',
  close: '<path d="M4 4l8 8M12 4l-8 8"/>', down: '<path d="M4 6l4 4 4-4"/>', right: '<path d="M6 4l4 4-4 4"/>', start: '<path d="M4 3v10M12 3L7 8l5 5"/>', before: '<path d="M10 3L5 8l5 5"/>', next: '<path d="M6 3l5 5-5 5"/>',
};
const icon = (n) => `<svg class="icon" viewBox="0 0 16 16" aria-hidden="true">${ICONS[n]}</svg>`;
/** `tip`: "What it is|what it does or how it stands". */
const btn = (say, does, more = "", tip = "") => `<button type="button" class="b ${more}" data-do="${does}" data-f="${does}"${tip && ` data-tip="${esc(tip)}"`}>${say}</button>`;
const ibtn = (i, name, does, tip = "", more = "", count = "") => `<button type="button" class="ib ${more}" data-do="${does}" data-f="${does}" aria-label="${esc(name)}" data-tip="${esc(name + (tip ? "|" + tip : ""))}">${icon(i)}${count ? `<span class="n">${count}</span>` : ""}</button>`;
const choices = (names, on, does, label) => `<span class="ch" role="group" aria-label="${label}">${names.map((n) => `<button type="button" data-do="${does}:${n}" data-f="${does}:${n}" aria-pressed="${n === on}">${n}</button>`).join("")}</span>`;
const OFFMARK = `<i class="offmark" aria-label="automation off">${icon("autooff")}</i>`;

// ——— controls ———
/** `at`: what it sets, such as "send:t3:hall". */
const fader = (at, v, name, { way = "v", colour = "", meter = false, cannot = "", cls = "", off = false, hint = "" } = {}) => cannot
  ? `<span class="fd ${way} no ${cls}" role="img" aria-label="${esc(name)}: ${esc(cannot)}" data-tip="${esc(name)}|${esc(cannot)}"><i class="well"></i></span>`
  : `<span class="fd ${way} ${v ? "" : "zero"} ${cls}" role="slider" tabindex="0" aria-label="${esc(name)}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.round(v * 100)}" aria-valuetext="${db(v)}" data-set="${at}" data-f="${at}" data-tip="${esc(name)}|${off ? "Automation off" : hint}" style="--v:${v}${colour && `;--c:${colour}`}"><i class="well">${meter ? `<i class="m" data-meter="${v}"></i>` : `<i class="s"></i>`}</i><i class="h"></i></span>`;
const pan = (t) => `<span class="pan" role="slider" tabindex="0" aria-label="Pan of ${esc(t.name)}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.round(t.pan * 100)}" data-set="pan:${t.id}" data-f="pan:${t.id}" data-tip="Pan of ${esc(t.name)}|" style="--v:${t.pan}"><i class="h"></i></span>`;
const arc = (a, b) => { const p = (v) => { const r = ((v * 270 - 135 - 90) * Math.PI) / 180; return `${(32 + 28 * Math.cos(r)).toFixed(1)} ${(32 + 28 * Math.sin(r)).toFixed(1)}`; }; return `M${p(a)}A28 28 0 ${(b - a) * 270 > 180 ? 1 : 0} 1 ${p(b)}`; };
const face = (v) => `<svg viewBox="0 0 64 64" aria-hidden="true"><path class="tr" d="${arc(0, 1)}"/><path class="va" d="${arc(0, Math.max(v, 0.002))}"/><circle class="cap" cx="32" cy="32" r="21"/><path class="ha" d="M32 32V14" transform="rotate(${v * 270 - 135} 32 32)"/></svg>`;
const knob = (at, name, v, text, more = "", mk = "") => `<span class="kn ${more}" role="slider" tabindex="0" aria-label="${esc(name)}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.round(v * 100)}" aria-valuetext="${text}" data-set="${at}" data-f="${at}"><span class="fc">${face(v)}${mk}</span><span class="wd"><span class="nm">${esc(name)}</span><span class="rd">${text}</span></span></span>`;
const tint = (t) => (t.id === "main" ? "--c:#a9bbb1" : `--c:${t.colour}`);
const letter = (id) => { const r = track(id); return r ? `<b class="lt" style="${tint(r)}">${r.letter ?? ""}</b>` : ""; };
/** A small round knob for each track something is sent to, in that track's colour. One that would lead round in a circle
 *  can't be used, and says so. */
const sendKnob = (t, id) => {
  const r = track(id), v = t.sends?.[id], no = t.id === id ? "Can’t send to itself." : v === null ? "Feedback loop" : "";
  if (!r) return "";
  const name = `${t.name} to ${r.name}`;
  return no ? `<span class="kn mini no" role="img" aria-label="${esc(name)}: ${no}" data-tip="${esc(name)}|${no}"><span class="fc"><svg viewBox="0 0 64 64"><circle class="cap" cx="32" cy="32" r="8"/></svg></span></span>`
    : `<span class="kn mini${v ? "" : " zero"}${S.sel === id ? " lookhere" : ""}" style="--k:${r.colour}" role="slider" tabindex="0" aria-label="${esc(name)}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.round((v || 0) * 100)}" aria-valuetext="${db(v)}" data-set="send:${t.id}:${id}" data-f="send:${t.id}:${id}" data-tip="${esc(name)}|"><span class="fc">${face(v || 0)}</span></span>`;
};
const sendsOf = (t, letters = true) => song.sends.map(([id]) => `<span class="sd">${sendKnob(t, id)}${letters ? letter(id) : ""}</span>`).join("");
const muteSolo = (t) => ["Mute", "Solo"].map((n) => `<button type="button" class="ms" data-do="${n.toLowerCase()}:${t.id}" data-f="${n.toLowerCase()}:${t.id}" aria-pressed="${!!t[n.toLowerCase()]}" aria-label="${n} ${esc(t.name)}">${n}</button>`).join("");
const levelOf = (t, way = "v") => `<span class="lv ${way}">${fader("level:" + t.id, t.level, `Level of ${t.name}`, { way, colour: t.colour ?? "#a9bbb1", meter: true, off: t.levelOff })}${t.levelOff ? OFFMARK : ""}</span>`;
const whoMark = (t) => (t.by ? `<span class="by" data-tip="Moss: made the filter darker|bar 21">${mark(t.by)}</span>` : "");
const nameOf = (t, more = "") => `<button type="button" class="tn ${more}" data-do="sel:${t.id}" data-f="sel:${t.id}${more}" aria-pressed="${S.sel === t.id}" title="${esc(t.name)}">${t.letter ? `<b class="lt">${t.letter}</b> ` : ""}<span>${esc(t.name)}</span>${whoMark(t)}</button>`;

/** A track's boxes, small. Things are dropped between them. `axis`: which way they run. */
const chips = (t, axis = "x", more = "") => `<span class="chips ${axis} ${more}" data-chain="${t.id}" data-axis="${axis}" style="${tint(t)}">${t.boxes.map((b) => `<button type="button" class="chip${b.waits ? " waits" : ""}${someMoves(b.id) ? " has" : ""}" data-box="${b.id}" data-drag="box:${b.id}:${esc(b.name)}" data-do="${more === "whole" || more === "hub" ? "into" : "openbox"}:${t.id}:${b.id}" data-f="chip:${axis}${more}:${b.id}" data-tip="${esc(b.name)}|${b.rack ? `Rack: ${esc(b.boxes.map((x) => x.name).join(", "))}` : "⌥ and arrows move, ⌫ removes"}">${b.rack ? icon("rack") : ""}${esc(b.name)}</button>`).join("")}</span>`;
/** The same with their knobs, for the box row below. */
const devHead = (t, b) => `<header data-drag="box:${b.id}:${esc(b.name)}"><button type="button" class="grip" data-do="openbox:${t.id}:${b.id}" data-f="dev:${b.id}" data-box-key="${b.id}" data-tip="${esc(b.name)}|⌥ and arrows move, ⌫ removes">${b.rack ? icon("rack") : ""}${esc(b.name)}</button>${b.rack ? ibtn(b.open ? "down" : "right", `${b.open ? "Fold" : "Open"} ${b.name}`, "rack:" + b.id, "", "tiny") : ""}<button type="button" class="sw" data-do="boxoff:${b.id}" data-f="boxoff:${b.id}" aria-pressed="${!b.off}" aria-label="${esc(b.name)} on">${b.off ? "Off" : "On"}</button></header>`;
const device = (t, b) => `<section class="dev${b.rack ? " rackd" : ""}${S.box === b.id ? " on" : ""}" data-box="${b.id}" aria-label="${esc(b.name)}">${devHead(t, b)}<div class="kns${b.off ? " dead" : ""}">${b.knobs.map((k, i) => knob(`knob:${b.id}:${i}`, k.n, k.v, k.t)).join("") || `<span class="dim">No knobs yet</span>`}</div></section>${b.rack && b.open ? `<div class="inside" data-chain="${b.id}" data-axis="${"x"}">${b.boxes.map((x) => device(t, x)).join("")}</div>` : ""}`;
const devices = (t, axis = "x") => `<div class="devs ${axis}" data-chain="${t.id}" data-axis="${axis}" data-scroll="devs${t.id}" style="${tint(t)}">${t.boxes.map((b) => device(t, b)).join("")}${btn("+ Add", `add:${t.id}`, "add")}</div>`;
const sendersTo = (id) => (id === "main" ? song.tracks.filter((t) => t.out === "main") : song.tracks.filter((t) => t.out === id || t.sends?.[id] > 0));
const comesFrom = (t) => { const from = sendersTo(t.id); return from.length && (t.letter || t.id === "drums") ? `<section class="from" aria-label="What comes in"><h3>Inputs ${from.length}</h3><ul data-scroll="from">${from.map((f) => `<li style="${tint(f)}"><button type="button" class="tn" data-do="sel:${f.id}" data-f="from:${f.id}"><span>${esc(f.name)}</span></button>${t.letter ? `<span class="dim">${db(f.sends[t.id])}</span>${sendKnob(f, t.id).replace('data-f="', 'data-f="in:')}` : `<span class="dim">full</span>`}</li>`).join("")}</ul></section>` : ""; };
/** How loud it all is: a reading on Master. The rest is behind it. */
const reading = () => btn(`<b>${S.kind === "busy" ? "−9.4" : "−21"}</b> <span class="dim">LUFS</span>`, "pop:loud", "s lufs", "Loudness|Target, export and measurements.");
const addTo = (t) => btn("+ Add", `add:${t.id}`, "s addto", `Add an effect to ${t.name}|Or drag one here.`);
/** Which letter is which track, always in sight. Pressed, it goes there. */
const sendKey = () => song.sends.length ? `<div class="key" role="group" aria-label="Sends"><span class="dim">Sends</span>${song.sends.map(([id]) => { const t = track(id); return `<button type="button" class="b s q" data-do="go:${id}" data-f="go:${id}" aria-pressed="${S.sel === id}" style="${tint(t)}" data-tip="${esc(t.name)}|${sendersTo(id).length} inputs">${letter(id)} ${esc(t.name)}</button>`; }).join("")}</div>` : "";

// ——— the track's editors ———
const roll = (t) => { let s = t.name.length * 7 + 3, r = () => (s = (s * 16807) % 2147483647) / 2147483647, o = ""; for (let i = 0; i < 26; i++) o += `<rect x="${(i * 3.8 + r() * 1.4).toFixed(1)}%" y="${Math.floor(r() * 9) * 11 + 1}%" width="${(1.2 + r() * 3).toFixed(1)}%" height="8%" rx="1"/>`; return `<svg class="roll" style="${tint(t)}" role="img" aria-label="Notes of ${esc(t.name)}">${Array.from({ length: 16 }, (_, i) => `<line x1="${i * 6.25}%" x2="${i * 6.25}%" y1="0" y2="100%" class="${i % 4 ? "" : "bar"}"/>`).join("")}${o}</svg>`; };
const curve = (t, n = 1) => `<svg class="roll" preserveAspectRatio="none" viewBox="0 0 100 40" style="${tint(t)}" role="img" aria-label="Automation of ${esc(t.name)}"><path class="cv" vector-effect="non-scaling-stroke" d="M0 ${30 - n}C18 30 20 ${8 + n * 2} 36 ${10 + n}S52 34 64 28 84 6 100 12"/></svg>`;
const editor = (t) => S.tab === "Sound" || (!t.clips.length && S.tab !== "Automation") ? `<div class="edit">${comesFrom(t)}${devices(t)}</div>` : S.tab === "Notes" ? `<div class="edit well">${roll(t)}</div>` : S.tab === "Automation" ? `<div class="edit well">${curve(t)}</div>` : `<div class="edit well">${fills()}</div>`;
const fills = () => `<svg class="roll" role="img" aria-label="Stutter">${[[22, 5, "1/16"], [47, 3, "1/8"], [72, 6, "1/32"]].map(([x, w, n]) => `<rect class="fill" x="${x}%" y="14" width="${w * 2}%" height="26"/><text x="${x + 0.6}%" y="32">${n}</text>`).join("")}</svg>`;
const editorHead = (t) => { const only = t.id === "main" || t.letter || t.id === "drums"; return `<span class="who-is" style="${tint(t)}">${esc(t.name)}</span>${only ? choices(["Sound", "Automation"], S.tab === "Automation" ? S.tab : "Sound", "tab", "What to edit") : choices(["Notes", "Sound", "Automation", "Stutter"], S.tab, "tab", "What to edit")}`; };

// ——— the three views ———
const clip = (t, r) => { const n = t.clips[r] ?? "-", key = `${t.id}:${r}`; return n === "-" ? `<button type="button" class="clip empty" data-slot="${key}" data-do="newclip:${key}" data-f="clip:${key}" aria-label="Empty slot, ${esc(t.name)}, scene ${r + 1}">+</button>` : `<button type="button" class="clip${t.playing === r ? " on" : ""}${t.queued === r ? " waits" : ""}" data-slot="${key}" data-do="launch:${key}" data-f="clip:${key}" aria-label="${esc(n)}, ${esc(t.name)}">${esc(n)}</button>`; };
const outOf = (t) => t.id === "main" ? "" : btn(`→ ${esc(track(t.out)?.name ?? "Master")}`, `pop:out-${t.id}`, "s out", `Output of ${t.name}|`);
const BARS = 72;
const lane = (t, i) => { const at = [[9, 16, 1], [25, 8, 1], [41, 16, 2]], early = i % 3 === 0 ? [[1, 8, 0]] : i % 4 === 1 ? [[5, 4, 0]] : []; if (!t.clips.length) return ""; const names = t.clips.filter((c) => c !== "-"); if (!names.length) return ""; return (S.kind === "busy" ? [...early, ...at.filter((_, k) => (i + k) % 5 !== 3)] : [[1, 8, 0]]).map(([b, l, k]) => { const n = names[k % names.length], on = b <= 21 && b + l > 21 && t.playing >= 0; return `<button type="button" class="sc${on ? " on" : ""}" data-do="sel:${t.id}" data-f="sc:${t.id}:${b}" style="left:${((b - 1) / BARS) * 100}%;width:calc(${(l / BARS) * 100}% - 2px)"><span>${esc(n)}</span></button>`; }).join(""); };
const nums = (t) => t.clips.map((c, i) => [c, i]).filter(([c]) => c !== "-").slice(0, 3).map(([c, i]) => `<button type="button" class="nu${t.playing === i ? " on" : ""}" data-do="launch:${t.id}:${i}" data-f="nu:${t.id}:${i}" aria-label="Launch ${esc(c)} on ${esc(t.name)}" data-tip="${esc(c)}|Launch clip">${i + 1}</button>`).join("");
const songView = (o = {}) => `<div class="song" data-scroll="song"><div class="srow ruler"><div class="shead">${btn("Grid: 1 bar", "none", "s")}${song.sends.length ? `<span class="sendnames">${song.sends.map(([id]) => `<span class="sd">${letter(id)}</span>`).join("")}</span>` : ""}</div><div class="slane">${song.sections.map(([n, a, b]) => `<span class="sec" style="left:${((a - 1) / BARS) * 100}%;width:calc(${((b - a) / BARS) * 100}% - 2px)">${n}</span>`).join("")}${Array.from({ length: 9 }, (_, i) => `<span class="num" style="left:${(i * 8 / BARS) * 100}%">${i * 8 + 1}</span>`).join("")}</div></div>
${song.tracks.map((t, i) => `<div class="srow${S.sel === t.id ? " sel" : ""}${t.waits ? "" : ""}" data-track="${t.id}" style="${tint(t)}"><div class="shead"><button type="button" class="fold" data-do="unfold:${t.id}" data-f="unfold:${t.id}" aria-expanded="${!!S.unfold[t.id]}" aria-label="${esc(t.name)}: automation and stutter" data-tip="Automation and stutter">${icon(S.unfold[t.id] ? "down" : "right")}</button><div class="nmlv two"><span class="l1">${nameOf(t)}${nums(t)}</span><span class="l2">${levelOf(t, "h")}${muteSolo(t)}</span></div><span class="sds">${sendsOf(t, false)}</span></div><div class="slane">${lane(t, i)}${t.waits ? `<i class="soon" style="left:${(t.name === "Chords" ? 27 : 24) / BARS * 100}%">${mark(t.name === "Chords" ? "moss" : "pico")}</i>` : ""}</div></div>${S.unfold[t.id] ? `${o.inPlace ? o.inPlace(t) : ""}<div class="srow sub" style="${tint(t)}"><div class="shead"><span>Level</span>${t.levelOff ? btn("Re-enable", "autoon:" + t.id, "s") : btn("+ Lane", "none", "s")}</div><div class="slane">${curve(t, 3)}</div></div><div class="srow sub" style="${tint(t)}"><div class="shead"><span>Stutter</span></div><div class="slane">${fills()}</div></div>` : ""}`).join("")}
<div class="srow newt" data-newtrack><div class="shead">${btn("+ Track", "newtrack", "s")}</div><div class="slane"><span class="dim">or drop a sound</span></div></div><i class="ph" data-ph></i></div>
${o.master === false ? "" : `<div class="srow mrow${S.sel === "main" ? " sel" : ""}" data-track="main" style="${tint(song.master)}"><div class="shead"><div class="nmlv">${nameOf(song.master)}${levelOf(song.master, "h")}</div>${reading()}</div><div class="slane">${chips(song.master)}${addTo(song.master)}</div></div>`}`;
const soundRow = (t) => `<div class="urow${S.sel === t.id ? " sel" : ""}" data-track="${t.id}" style="${tint(t)}">${nameOf(t, t.playing >= 0 && t.id !== "main" ? "lit" : "tile")}<span class="cable">${chips(t)}${S.sel === t.id || t.id === "main" ? addTo(t) : ""}</span>${t.id === "main" ? "" : `<span class="sds">${sendsOf(t, false)}</span>`}<span class="ends">${levelOf(t, "h")}${t.id === "main" ? reading() : outOf(t)}</span></div>${S.unfold[t.id] && LAYOUT.opens ? LAYOUT.opens(t) : ""}`;
const soundView = (master = true) => `<div class="sound" data-scroll="sound"><div class="urow uhead"><span class="dim">Track</span><span class="cable dim">Devices</span>${song.sends.length ? `<span class="sds">${song.sends.map(([id]) => `<span class="sd">${letter(id)}</span>`).join("")}</span>` : ""}<span class="ends dim">Level and output</span></div>${song.tracks.map(soundRow).join("")}<div class="urow newt" data-newtrack>${btn("+ Track", "newtrack", "s")}<span class="dim">or drop a sound</span></div></div>${master ? `<div class="mrow umaster">${soundRow(song.master)}</div>` : ""}`;
const next8 = () => `<div class="n8" role="group" aria-label="The next 8 bars">${Array.from({ length: 8 }, (_, i) => `<span style="left:${i * 12.5}%">${(S.kind === "busy" ? 22 : 1) + i}</span>`).join("")}${song.waiting.map((w, i) => `<button type="button" class="wl" data-do="pop:wait-${i}" data-f="wait:${i}" style="--c:${song.tracks.find((t) => t.name === w.track)?.colour};left:${(w.bar - 22) * 12.5}%;width:${Math.min(w.w * 12.5 + 4, 100 - (w.bar - 22) * 12.5)}%">${mark(w.who)}<span>${esc(w.track)}: ${esc(w.text)}</span></button>`).join("") || `<em class="dim">Upcoming changes</em>`}</div>`;

// ——— the browser ———
const KIND = { sound: ["keys", "instrument"], effect: ["fx", "effect"], chain: ["chain", "effect chain"], sample: ["wave", "recording"] };
const item = ([n, about, kind, whose]) => `<li><button type="button" class="it${S.pre === n ? " on" : ""}" data-item data-drag="${kind}:${esc(n)}:${esc(n)}" data-do="pre:${esc(n)}" data-f="it:${esc(n)}" aria-label="${esc(n)}, ${KIND[kind][1]}, ${esc(about)}">${icon(KIND[kind][0])}<span class="nm">${esc(n)}</span><span class="ab">${whose ? "Yours · " : ""}${esc(about === "Yours" ? "saved in June" : about)}</span></button>${S.pre === n ? btn("Add", `put:${esc(n)}`, "s", `Add to ${selected().name}|Or drag it to a track.`) : ""}</li>`;
const HALVES = ["Devices", "Files"];
const browser = () => {
  const q = S.find.trim().toLowerCase(), fits = (i) => !q || i[0].toLowerCase().includes(q) || i[1].toLowerCase().includes(q);
  // A heading that folds, and under it what it holds. A search shows what fits, whatever is folded.
  const fold = (id, n, count, body, says = "") => { const open = q || !S.shut[id]; return `<h3 class="fh"><button type="button" data-item data-do="fold:${id}" data-f="fold:${id}" aria-expanded="${!!open}">${q ? "" : icon(open ? "down" : "right")}<span class="nm">${n}</span><span class="ab">${says || (open ? "" : count)}</span></button></h3>${open ? body : ""}`; };
  const group = (n, items) => { const l = items.filter(fits); return q && !l.length ? "" : fold(n, n, l.length, `<ul>${l.map(item).join("")}</ul>`); };
  const own = () => { const l = (LIBRARY.find(([n]) => n === "This song")[1]).filter(fits), has = S.kind === "busy" ? l : []; if (q) return has.length ? `<h3>${esc(song.name)}</h3><ul>${has.map(item).join("")}</ul>` : ""; return fold("song", esc(song.name), "", fold("sounds", "Sounds", has.length, `<ul>${has.map(item).join("") || `<li class="dim">No samples in this song yet.</li>`}</ul>`, S.shut.sounds ? "" : "Now"), "Open now"); };
  const folders = () => { const rows = FOLDERS.map(([n, l]) => { const f = l.filter(fits), open = q ? f.length > 0 : S.folders[n]; return q && !f.length ? "" : `<li class="fo"><button type="button" class="it" data-item data-do="folder:${n}" data-f="folder:${n}" aria-expanded="${!!open}">${icon(open ? "down" : "right")}<span class="nm">${n}</span><span class="ab">${l.length} sounds</span></button>${open ? `<ul>${f.map(item).join("")}</ul>` : ""}</li>`; }).join(""); return q && !rows ? "" : fold("folders", "Folders", FOLDERS.length, `<ul>${rows}</ul>`); };
  const devices = () => LIBRARY.filter(([n]) => n !== "This song").map(([n, l]) => group(n, l)).join("");
  const shown = q ? devices() + own() + folders() : S.half === "Devices" ? devices() : own() + folders() + `<p class="adds">${btn("+ Folder…", "pop:folder", "s")} ${btn("Import…", "none", "s", "Import a file|Or drop one from Finder.")}</p>`;
  return `<aside class="browser" aria-label="Browser"><div class="bt"><input type="search" class="find" data-f="find" placeholder="Search everything" aria-label="Search everything" value="${esc(S.find)}">${LAYOUT.browserExtra ?? ""}</div>${q ? "" : `<div class="cats" role="group" aria-label="Show">${HALVES.map((c) => `<button type="button" data-do="half:${c}" data-f="half:${c}" aria-pressed="${S.half === c}">${c}</button>`).join("")}</div>`}<div class="its" data-scroll="its">${shown || `<p class="dim">No matches</p>`}</div>${player()}</aside>`;
};
const player = () => { if (!S.pre) return `<div class="pl dim">Click to preview. Drag to a track.</div>`; let s = S.pre.length * 91 + 7; const r = () => (s = (s * 16807) % 2147483647) / 2147483647; return `<div class="pl" role="group" aria-label="Preview"><div class="plt">${ibtn(S.preplay ? "halt" : "play", S.preplay ? "Stop preview" : "Preview", "preplay")}<b>${esc(S.pre)}</b></div><svg class="wv" viewBox="0 0 120 26" preserveAspectRatio="none" aria-hidden="true">${Array.from({ length: 60 }, (_, i) => { const h = 3 + r() * 21 * (1 - i / 80); return `<rect x="${i * 2}" y="${13 - h / 2}" width="1.2" height="${h}" data-w="${i / 60}"/>`; }).join("")}</svg></div>`; };

// ——— agents, macros and the top bar ———
const flags = () => S.state === "live" ? `<span class="flags">${btn("Loop 17–20", "none", "s on", "Loop|Bars 17–20.")}${btn("Back to Song", "none", "s", "Back to Song|Launched clips are playing instead of Song.")}${btn("Clear solo", "none", "s", "Clear solo|")}</span>` : S.state === "unsaved" ? `<span class="flags"><button type="button" class="b s bad" data-do="pop:unsaved" data-f="pop:unsaved">Not saved</button></span>` : "";
const stopped = () => S.state === "stopped" ? `<div class="gone" role="alert"><h2>dawai has stopped</h2><p>Your song is saved up to bar 21. Quit dawai with ⌘Q, then open it again.</p></div>` : "";
const agentsPanel = () => `<aside class="agentsp" aria-label="Agents" data-scroll="agents"><h3>Upcoming changes <span>${song.waiting.length || ""}</span></h3>${song.waiting.length ? `<ul>${song.waiting.map((w, i) => `<li>${mark(w.who)}<b>${WHO[w.who]}</b> <span class="dim">bar ${w.bar}</span>${btn("Cancel", "cancel:" + i, "s q")}<p>${esc(w.track)}: ${esc(w.text)}</p></li>`).join("")}</ul>` : `<p class="dim">None</p>`}${song.players.length ? `<h3 class="hp">Players ${btn("+", "none", "s", "Add player|")}</h3><ul>${song.players.map(([w, n, t]) => `<li>${mark(w)}<b>${WHO[w]}</b> <span class="dim">${n}</span>${btn("Stop", "none", "s q")}<p>${esc(t)}, every loop</p></li>`).join("")}</ul>` : ""}<h3>History</h3><ul>${song.log.map(([w, t, x, when]) => `<li>${mark(w)}<b>${WHO[w]}</b> <span class="dim">${when}</span>${btn("Undo", "none", "s q")}<p>${esc(t)}: ${esc(x)}</p></li>`).join("")}</ul></aside>`;
const offs = () => song.macros.filter((m) => m.off).length + all().filter((t) => t.levelOff).length;
const macroKnob = (m, i, more = "") => `<span class="mk ${more}${S.macro === i ? " on" : ""}" data-macro="${i}">${knob("macro:" + i, m.n, m.v, m.t, "", m.off ? OFFMARK : m.by ? `<i class="bym">${mark("pico")}</i>` : "")}</span>`;
const theIcons = () => `<span class="ics" role="group" aria-label="Agents and automation">${ibtn("connect", "Connect an agent", "pop:connect", song.agents.length ? "Moss, Pico connected" : "No agents")}${ibtn(offs() ? "autooff" : "auto", "Re-enable automation", "autoall", offs() ? `Off for ${offs()} settings.` : "Automation on", offs() ? "lit" : "rest", offs() || "")}${ibtn("stop", "Stop agents", "stopagents", song.waiting.length + song.players.length ? `Cancels ${song.waiting.length} changes and stops ${song.players.length} players. ⌘.` : "Nothing running. ⌘.", song.waiting.length + song.players.length ? "" : "rest")}</span>`;
/** Bars and beats as minutes and seconds, at one tempo in four. */
const timeAt = (at) => { const [b, q] = at.split(".").map(Number), s = Math.floor((((b - 1) * 4 + q - 1) * 60) / parseFloat(song.bpm)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`; };
const topbar = (o = {}) => `<header class="top"><button type="button" class="playb" data-do="play" data-f="play">${S.play ? "Pause" : "Play"}</button>${ibtn("start", "Song start", "none", ",", "nav a")}${ibtn("before", "Previous section", "none", "⇧,", "nav")}${ibtn("next", "Next section", "none", ".", "nav")}<span class="pos2" data-tip="Position|Bars and beats, and time."><b class="pos">${song.at}</b><span class="tm">${timeAt(song.at)}</span></span><span class="writes" role="group" aria-label="Record"><button type="button" class="ib rec" data-do="rec" data-f="rec" aria-pressed="${!!S.rec}" aria-label="Record automation" data-tip="Record automation|${S.rec ? "Recording. Press to stop." : "Records the knobs you turn."}"><i></i><span class="wo">${S.rec ? "Recording" : "Record automation"}</span></button>${ibtn("catch", "Capture", "pop:catch", "Puts the last bars you heard into Song.").replace("</button>", `<span class="wo">Capture</span></button>`)}</span>${btn(esc(song.name), "pop:songs", "q sname", "Songs|")}${btn(`${song.bpm}<span class="sk">  ${song.sig}  ${song.key}</span>`, "pop:tempo", "q tempo", "Tempo, signature and key|")}${flags()}<span class="ch views" role="tablist" aria-label="View">${["Song", "Clips", "Sound"].map((v, i) => `<button type="button" role="tab" data-do="view:${v.toLowerCase()}" data-f="view:${v}" aria-selected="${S.view === v.toLowerCase()}">${v}<kbd>${i + 1}</kbd></button>`).join("")}</span><span class="sp"></span>${o.volume === false ? "" : volume()}<span class="ppl">${btn(mark("you") + "<span>You</span>", "pop:who-you", "q", "You|").replace("<button", `<button aria-label="You"`)}${song.agents.map(([k, n, w]) => btn(mark(k, w) + `<span>${n}</span>`, "pop:who-" + k, "q", `${n}|${w ? "Working" : "Idle"}`).replace("<button", `<button aria-label="${n}"`)).join("")}</span>${theIcons()}${o.end ?? ""}</header>`;
const volume = () => `<span class="vol">${icon("volume")}${fader("volume", S.volume, "Volume", { way: "h", hint: "Your listening volume. Not exported." })}</span>`;

// ——— panels that open ———
const heading = (h, p = "") => `<h2>${h}</h2>${p && `<p>${p}</p>`}`;
function popover(id) {
  const [k, ...rest] = id.split("-"), a = rest.join("-");
  if (k === "catch") return heading("Capture", "Puts the last bars you heard into Song.") + `<p>${choices(["4 bars", "8 bars", "16 bars"], S.bars ?? "8 bars", "bars", "How many")}</p><p class="dim">Replaces bars ${22 - parseInt(S.bars ?? "8")}–21 in Song.</p>${btn("Capture", "catchnow", "main")}`;
  if (k === "connect") return heading("Connect an agent", "Run this in Terminal. It contains your private key: don’t share it.") + `<code>dawai connect …</code>${btn("Copy", "none", "main")}`;
  if (k === "songs") return heading("Songs", "Opening another song stops playback. Launched clips aren’t in Song: capture them first.") + `<div class="mn">${[song.name, "Low tide", "Song 3"].map((n) => btn(n, "none", "q")).join("")}${btn("New song", "none", "q")}${btn("Export…", "pop:export", "q")}${btn("About this song…", "none", "q")}</div>`;
  if (k === "export") return heading("Export") + `<p>${choices(["Mix", "Stems"], "Mix", "none", "What")}</p>${btn("Export WAV…", "none", "main")}`;
  if (k === "measure") return heading("Measure") + `<p>${choices(["Whole song", "Drop", "Break"], "Whole song", "none", "Which bars")}</p>${btn("Measure", "none", "main")}`;
  if (k === "tempo") return heading("Tempo, signature and key") + `<p>${song.bpm} · ${song.sig} · ${song.key}</p>`;
  if (k === "loud") { const l = song.master.boxes.some((b) => b.name === "Limiter"); return heading("Loudness") + `<p>Whole song: <b>${S.kind === "busy" ? "−9.4" : "−21"} LUFS</b></p><p><span class="dim">Target</span> ${choices(["Not set", "−14", "−9"], S.kind === "busy" ? "−14" : "Not set", "none", "Aim for")}</p>${l ? btn("Match −14 LUFS", "none", "", "Match −14 LUFS|Turns Push on the Limiter.") : ""}<h2>Export</h2><p class="bts">${btn("Export WAV…", "none")}${btn("Export stems…", "none")}</p><h2>Measurements</h2><p class="bts">${choices(["Whole song", "Drop", "Break"], "Whole song", "none", "Which bars")}${btn("Measure", "none")}</p>`; }
  if (k === "folder") return heading("Add a folder", "dawai reads only the folders you add, and never changes them.") + btn("Choose a folder…", "none", "main");
  if (k === "wait") { const w = song.waiting[a]; return w ? heading(`${WHO[w.who]}: ${esc(w.track)}`, `${esc(w.text)}, at bar ${w.bar}`) + btn("Cancel it", "cancel:" + a, "main") : ""; }
  if (k === "who") return heading(WHO[a], a === "you" ? "" : "Connected this morning") + `<div class="mn">${btn(a === "you" ? "Change your name" : `Stop ${WHO[a]}`, "none", "q")}${btn(`Undo ${WHO[a]}’s last change`, "none", "q")}</div>`;
  if (k === "out") { const t = track(a); return heading(`Output of ${esc(t.name)}`) + `<div class="mn">${[["main", "Master"], ...song.tracks.filter((x) => x.id === "drums").map((x) => [x.id, x.name])].map(([i, n]) => btn((t.out === i ? "✓ " : "") + n, `out:${a}:${i}`, "q")).join("")}</div>` + `<p class="dim">Sidechain: ${t.name === "Bass" || t.name === "Chords" ? "Kick" : "none"}</p>` + (song.sends.length ? "" : `<p class="dim">No sends</p>`); }
  if (k === "puton") return heading(`Add ${esc(S.pre)} to…`) + `<div class="mn tall" data-scroll="mn">${all().map((t) => btn(`<span style="${tint(t)}" class="tc">${esc(t.name)}</span>`, `puton:${t.id}`, "q")).join("")}</div>`;
  if (k === "cut") return cutPop(a);
  if (k === "side") { const { b } = boxOf(a); return heading(`Sidechain: ${esc(track(b.side)?.name ?? "None")}`) + `<div class="mn">${btn("Change…", `pickout:side:${a}`, "q")}${btn("Remove", `sidec:${a}:`, "q")}</div>`; }
  if (k === "unsaved") return heading("Not saved", "The disk is full. Your last changes are only in memory: free some space before you quit.") + btn("Try again", "none", "main");
  if (k === "menu") { const [what, id, r, r2] = a.split("~"), t = what === "box" ? boxOf(id)?.t : track(id), moved = what === "set" && id === "knob" && (boxOf(r)?.b ?? modOf(r))?.knobs[r2]?.moved, items = { track: ["Rename", "Duplicate", "Add track below", "Automation…", "Add player…", "Freeze to audio", "Remove"], clip: ["Open", "Rename", "Duplicate", "Split", "Copy to Clips", "Bounce to sample", "Add player…", "Remove"], box: ["Change output…", "Add send…", "Rename", "Replace…", "Duplicate", "Group into rack", "Save to browser", "Sidechain…", "Bounce to sample", "Remove"], rack: [boxOf(id)?.b.open ? "Fold" : "Open", "Add a knob", "Rename", "Duplicate", "Save to browser", "Ungroup", "Remove"], rknob: [song.macros.some((m) => m.pin === id + ":" + r) ? "Unpin" : "Pin", "Map to…", "Rename", "Fade to…", "Type a value…", "Automation…", "Remove"], mod: ["Map to…", "Rename", "Duplicate", "Remove"], set: ["Fade to…", "Type a value…", "Map to…", "Automation…", "Reset", ...(moved ? ["Disconnect"] : [])], main: ["Automation…", "Loudness…", "Export…"] }[id === "main" && what === "track" ? "main" : what], go = { Fold: "rack:" + id, Open: what === "rack" ? "rack:" + id : "none", "Add a knob": "rackknob:" + id, "Save to browser": what === "rack" ? "saverack:" + id : "none", Ungroup: "ungroup:" + id, "Group into rack": "group:" + id, "Pin": `pin:${id}:${r}`, Unpin: `pin:${id}:${r}`, "Map to…": what === "mod" ? "mapfrom:mod:" + id : `mapfrom:rk:${id}:${r}`, "Sidechain…": "pickout:side:" + id, "Change output…": "pickout:out:" + id, "Add send…": "pickout:send:" + id, Disconnect: `uncable:${r}:${r2}` }; return heading(esc(what === "box" || what === "rack" ? boxOf(id)?.b.name : what === "mod" ? modOf(id)?.name : what === "rknob" ? boxOf(id)?.b.knobs[r].n : what === "set" ? (id === "knob" ? (boxOf(r)?.b ?? modOf(r)).knobs[r2].n : ({ level: "Level of ", pan: "Pan of ", send: "Send of " }[id] ?? "") + (track(r)?.name ?? "")) : t?.name ?? "")) + `<div class="mn">${items.filter((i) => i !== "Freeze to audio").map((i) => btn(i, i === "Remove" && (what === "box" || what === "rack") ? "boxgone:" + id : go[i] && go[i] !== "none" ? go[i] : i === "Loudness…" ? "pop:loud" : i === "Export…" ? "pop:export" : "none", "q")).join("")}</div>`; }
  if (k === "ramp") { const m = song.macros[a]; return heading(`Fade ${m.n}`) + `<p class="fr"><label>To <input value="90 %" size="5"></label><label>Over <input value="4" size="3"> bars</label></p>${btn("Start on next bar", "rampgo:" + a, "main")}`; }
  if (k === "knob") { const m = song.macros[a]; return heading(m.n, `Mapped: ${esc(m.moves)}`) + `<div class="mn">${m.off ? btn("Re-enable automation", "macroon:" + a, "q") : ""}${btn("Fade to…", "pop:ramp-" + a, "q")}${btn("Type a value…", "none", "q")}${m.pin ? btn("Show its rack", `mapshow:${m.pin}`, "q") + btn("Unpin", `pin:${m.pin}`, "q") : btn("Map to…", "none", "q") + btn("Rename", "none", "q") + btn("Remove", "none", "q")}</div>`; }
  if (k === "macros") return `${heading(`All ${song.macros.length} macros`, song.macros.some((m) => m.off) ? `Automation off: ${song.macros.filter((m) => m.off).length}` : "")}<div class="mgrid">${song.macros.map((m, i) => macroKnob(m, i, "tall")).join("")}</div>`;
  if (LAYOUT.pops?.[k]) return LAYOUT.pops[k](a);
  return "";
}

// ——— doing things ———
const keepPast = () => { past.push(JSON.stringify(song)); if (past.length > 40) past.shift(); };
let noticeAt;
const notice = (text, undo = true) => { S.notice = { text: text.replace(/\.$/, ""), undo }; clearTimeout(noticeAt); noticeAt = setTimeout(() => { S.notice = null; render(); }, 9000); };
const boxOf = (id) => { for (const t of all().flatMap((t) => [t, ...t.boxes.filter((b) => b.rack)])) { const i = t.boxes.findIndex((b) => b.id === id); if (i >= 0) return { t, i, b: t.boxes[i] }; } };
/** Where Add puts it: at the end, but before a limiter that's last. A drop goes exactly where it's let go. */
const atEnd = (t) => t.boxes.length - (t.boxes.at(-1)?.name === "Limiter" ? 1 : 0);
const SOURCES = ["Sampler", "Kick drum", "Metal noise", "Saw", "Two oscillators", "FM pair", "Grains"];
const makes = (b) => b && (SOURCES.includes(b.name) || b.boxes?.some((x) => SOURCES.includes(x.name)));
const sourceless = (t, i) => (makes(t.boxes[0]) ? Math.max(i, 1) : i);
/** Into a place and out of it, with the Notes frame round the same devices as before. */
const put = (t, i, ...b) => { t.boxes.splice(i, 0, ...b); if (i < (t.note ?? 0)) t.note += b.length; };
const take = (t, i) => { if (i < (t.note ?? 0)) t.note--; return t.boxes.splice(i, 1)[0]; };
const placeIn = (t, i) => sourceless(t, Math.min(i, t.boxes.length));
const between = (t, i) => { const a = t.boxes[i - 1]?.name, b = t.boxes[i]?.name; return a && b ? `between ${a} and ${b}` : a ? `after ${a}` : b ? `before ${b}` : "first effect"; };
function putOn(kind, name, id, i) {
  const t = track(id);
  keepPast();
  if (kind === "effect" || kind === "chain") {
    const at = placeIn(t, i ?? atEnd(t)), where = between(t, at), add = kind === "chain" ? rackFrom(name) : box(name);
    put(t, at, add); S.box = add.id; S.sel = t.rack ? rootOf(t.id).id : id;
    notice(`${name} added to ${t.name}, ${where}.`);
  } else if (kind === "irack") { t.boxes.splice(0, makes(t.boxes[0]) ? Math.max(1, t.note ?? 1) : 0, rackFrom(name)); t.note = 0; t.mods = []; S.sel = id; notice(`${t.name} now plays ${name}. Effects kept`); } else if (kind === "sound") { t.boxes.splice(0, 1, box(name === "Saw bass" ? "Saw" : K[name] ? name : "Two oscillators")); S.sel = id; notice(`${t.name} now plays ${name}. Effects kept`); }
  else { t.boxes.splice(0, 1, box("Sampler")); S.sel = id; notice(`${t.name} now plays “${name.replace(/\.wav$/, "")}”.`); }
}
function newTrack(kind, name) {
  keepPast();
  const n = (name ?? "Track " + (song.tracks.length + 1)).replace(/\.wav$/, ""), t = { id: "t" + ++made, name: n, boxes: kind === "chain" || kind === "irack" ? [rackFrom(name)] : chain(kind === "effect" ? [name] : name ? [kind === "sample" ? "Sampler" : K[name] ? name : "Saw"] : []), clips: ["-", "-", "-", "-", "-", "-"], level: 0.6, pan: 0.5, sends: {}, out: "main", playing: -1, colour: COLOURS[song.tracks.length % 12] };
  if (kind === "sample") t.clips[0] = n;
  const at = song.tracks.findIndex((x) => x.id === "drums"); // before those the others go to
  song.tracks.splice(at < 0 ? song.tracks.length : at, 0, t); S.sel = t.id; notice(`New track: ${n}.`);
}
function moveBox(id, to, i) {
  const from = boxOf(id), t = track(to); if (from.t === t && (i === from.i || i === from.i + 1)) return; keepPast();
  take(from.t, from.i); if (from.t === t && i > from.i) i--;
  i = placeIn(t, i); const where = between(t, i); put(t, i, from.b); S.sel = t.rack ? rootOf(t.id).id : to; S.box = id; notice(`${from.b.name} moved to ${t.name}, ${where}.`);
}
const kindOf = (n) => { for (const [, l] of [...LIBRARY, ...FOLDERS]) for (const i of l) if (i[0] === n) return i[2]; };
const DO = {
  boxgone(id) { const { t, i, b } = boxOf(id); keepPast(); take(t, i); S.open = null; notice(`${b.name} removed from ${t.name}`); },
  none() { S.open = null; notice("Not part of this drawing. ", false); },
  play() { S.play = !S.play; }, rec() { S.rec = !S.rec; S.notice = null; }, view(v) { S.view = v; }, sel(id) { S.sel = id; S.box = null; if (LAYOUT.onSel) LAYOUT.onSel(id); }, tab(t) { S.tab = t; }, half(c) { S.half = c; }, fold(g) { S.shut[g] = !S.shut[g]; },
  openbox(t, b) { S.sel = t; S.box = b; S.tab = "Sound"; if (LAYOUT.onSel) LAYOUT.onSel(t, true); }, folder(n) { S.folders[n] = !S.folders[n]; }, unfold(id) { S.unfold[id] = !S.unfold[id]; },
  pre(n) { S.pre = n; S.preplay = kindOf(n) !== "effect" && kindOf(n) !== "chain"; S.preat = performance.now(); }, preplay() { S.preplay = !S.preplay; S.preat = performance.now(); },
  put(n) { const k = kindOf(n); if (k === "effect" || k === "chain") putOn(k, n, selected().id); else newTrack(k, n); }, puton(id) { S.open = null; const k = kindOf(S.pre); if (id === "main" && k !== "effect" && k !== "chain") notice("Only effects can go on Master.", false); else putOn(k, S.pre, id); },
  go(id) { DO.sel(id); S.goto = id; }, low(n) { S.low = n; S.drawer = true; },
  mapshow(id) { S.open = null; S.sel = rootOf(id).id; S.view = "sound"; S.whole = false; boxOf(id).b.open = true; S.pick = [id]; },
  add(id) { if (LAYOUT.onAdd) LAYOUT.onAdd(); S.sel = id; S.half = "Devices"; S.browser = true; S.side = "browser"; S.focus = "find"; }, newtrack() { newTrack(); },
  mute(id) { const t = track(id); t.mute = !t.mute; }, solo(id) { const t = track(id); t.solo = !t.solo; }, launch(id, r) { const t = track(id); t.playing = t.playing === +r ? -1 : +r; }, newclip(id, r) { keepPast(); track(id).clips[r] = "New clip"; },
  boxoff(id) { const { b } = boxOf(id); b.off = !b.off; }, pop(id) { S.open = S.open === id ? null : id; }, bars(b) { S.bars = b; }, out(t, to) { track(t).out = to; S.open = null; },
  cancel(i) { const [w] = song.waiting.splice(i, 1); const t = song.tracks.find((t) => t.name === w.track); if (t) t.waits = false; S.open = null; notice(`Cancelled: ${w.track}, ${w.text}.`, false); },
  autoall() { if (!offs()) return notice("Automation on", false); keepPast(); song.macros.forEach((m) => delete m.off); all().forEach((t) => delete t.levelOff); notice("Automation re-enabled.", false); },
  autoon(id) { delete track(id).levelOff; }, macroon(i) { delete song.macros[i].off; S.open = null; },
  stopagents() { const n = song.waiting.length, p = song.players.length; if (!n && !p) return notice("Nothing running", false); keepPast(); song.waiting = []; song.players = []; song.tracks.forEach((t) => (t.waits = false)); notice(`Stopped ${p} players and cancelled ${n} changes.`); },
  catchnow() { S.open = null; notice(`Captured ${S.bars ?? "8 bars"} to bars ${22 - parseInt(S.bars ?? "8")}–21`); }, rampgo(i) { S.open = null; notice(`${song.macros[i].n} fades to 90 % over 4 bars.`, false); },
  undo() { if (past.length) song = JSON.parse(past.pop()); S.notice = null; }, closenotice() { S.notice = null; }, browser() { S.browser = !S.browser; if (small() && S.browser) S.agents = S.agents2 = false; }, agents() { if (LAYOUT.graph && S.view === "sound") { S.agents2 = !S.agents2; if (small() && S.agents2) S.browser = false; return; } S.agents = !S.agents; if (small() && S.agents) S.browser = false; }, drawer() { S.drawer = !S.drawer; }, side(n) { S.side = S.side === n ? "" : n; S.browser = S.side === "browser"; }, bank(n) { S.bank = +n; },
};
const setting = (at) => { const [k, a, b] = at.split(":"); if (k === "volume") return { get: () => S.volume, set: (v) => (S.volume = v), say: () => Math.round(S.volume * 100) + " %" }; if (k === "send") return { get: () => track(a).sends[b] || 0, set: (v) => (track(a).sends[b] = v), say: () => db(track(a).sends[b]) }; if (k === "macro" && song.macros[a].pin) return setting("knob:" + song.macros[a].pin); if (k === "macro") { const m = song.macros[a]; return { get: () => m.v, set: (v) => { m.v = v; m.t = Math.round(v * 100) + " %"; delete m.by; }, say: () => m.t }; } if (k === "knob") { const q = (boxOf(a)?.b ?? modOf(a)).knobs[b], put1 = (q, v) => { q.v = v; q.t = Math.round(v * 100) + " %"; }; return { get: () => q.v, set: (v) => { const by = (v - q.v) * 0.6; for (const [id, i] of q.to ?? []) { const k = boxOf(id)?.b.knobs[i]; if (k) put1(k, Math.max(0, Math.min(1, k.v + by))); } put1(q, v); }, say: () => q.t, also: (q.to ?? []).map(([id, i]) => `knob:${id}:${i}`) }; } const t = track(a); return { get: () => t[k], set: (v) => (t[k] = v), say: () => (k === "pan" ? (t.pan === 0.5 ? "Centre" : `${Math.round(Math.abs(t.pan - 0.5) * 200)} % ${t.pan < 0.5 ? "left" : "right"}`) : db(t.level)) }; };
function turn(el, v) { const s = setting(el.dataset.set); s.set(Math.max(0, Math.min(1, v))); for (const at of s.also ?? []) for (const o of $$(`.gk [data-set="${at}"], .dev [data-set="${at}"]`)) { $(".fc svg", o).outerHTML = face(setting(at).get()); $(".rd", o).textContent = setting(at).say(); } { const n = el.closest(".dv:not(.rk)"); if (n && $(".pic", n)) $(".pic", n).outerHTML = picture(boxOf(n.dataset.box)?.b ?? modOf(n.dataset.modbox)); } el.style.setProperty("--v", s.get()); el.setAttribute("aria-valuetext", s.say()); el.classList.toggle("zero", !s.get()); if (el.matches(".kn")) { $(".fc svg", el).outerHTML = face(s.get()); if ($(".rd", el)) $(".rd", el).textContent = s.say(); } tipFor(el); }

// ——— tooltips ———
let tipAt;
function tipFor(el) { const tip = $("#tip"); if (!el) { clearTimeout(tipAt); tip.hidden = true; return; } const [h, p = ""] = (el.dataset.tip ?? "").split("|"), say = el.dataset.set ? setting(el.dataset.set).say() : ""; const m = el.closest("[data-macro]"); const head = h || el.getAttribute("aria-label"); tip.innerHTML = `<b>${esc(head)}</b>${say ? ` <span>${say}</span>` : ""}${m ? `<p>Mapped: ${esc(song.macros[m.dataset.macro].moves)}${song.macros[m.dataset.macro].off ? ". Automation off" : ""}. Right-click for more.</p>` : p ? `<p>${esc(p)}</p>` : ""}`; tip.hidden = false; const w = $("#win").getBoundingClientRect(), r = el.getBoundingClientRect(), q = tip.getBoundingClientRect(); let y = r.bottom - w.top + 7; if (y + q.height > w.height - 4) y = r.top - w.top - q.height - 7; tip.style.left = Math.max(6, Math.min(w.width - q.width - 6, r.left - w.left + r.width / 2 - q.width / 2)) + "px"; tip.style.top = Math.max(4, y) + "px"; }

// ——— drawing it ———
function render(focus) {
  const win = $("#win"), had = S.focus ?? focus ?? document.activeElement?.dataset?.f, caret = document.activeElement?.selectionStart, scrolls = Object.fromEntries($$("[data-scroll]", win).map((e) => [e.dataset.scroll, [e.scrollLeft, e.scrollTop]]));
  // A menu gives back the place it was opened from.
  const inPop = document.activeElement?.closest?.("#pop"), back = S.wasOpen && !S.open && (inPop || document.activeElement === document.body) ? S.back : null; if (S.open && !S.wasOpen) S.back = document.activeElement?.closest?.("#body") ? document.activeElement.dataset.f ?? focus : focus; S.wasOpen = !!S.open;
  S.focus = null;
  if (!track(S.sel)) S.sel = (song.tracks.find((t) => t.name === "Bass") ?? song.tracks[0]).id;
  marks(); win.className = `${LAYOUT.name} ${S.size} ${S.browser ? "hasb" : ""} ${S.agents ? "hasa" : ""} ${S.drawer ? "hasd" : ""} v-${S.view} ${S.play && S.state !== "stopped" ? "" : "paused"} ${S.state ? "st-" + S.state : ""}`;
  $("#body").innerHTML = LAYOUT.window() + stopped();
  for (const e of $$("[data-scroll]", win)) { const s = scrolls[e.dataset.scroll]; if (s) [e.scrollLeft, e.scrollTop] = s; }
  $("#note").innerHTML = S.notice ? `<p role="status">${esc(S.notice.text)}</p>${S.notice.undo ? btn("Undo", "undo", "s") : ""}${ibtn("close", "Close", "closenotice")}` : ""; $("#note").hidden = !S.notice;
  const pop = $("#pop"), html = S.open && popover(S.open); pop.hidden = !html;
  if (html) { pop.innerHTML = html; const from = $(`[data-f="pop:${S.open}"]`, $("#body")) ?? $(S.at ?? "#nothing") ?? null, w = win.getBoundingClientRect(), r = (from ?? win).getBoundingClientRect(), q = pop.getBoundingClientRect(); let y = r.bottom - w.top + 6; if (y + q.height > w.height - 6) y = Math.max(6, r.top - w.top - q.height - 6); pop.style.left = Math.max(6, Math.min(w.width - q.width - 6, r.left - w.left)) + "px"; pop.style.top = Math.min(y, Math.max(6, w.height - q.height - 6)) + "px"; }
  const seek = back ?? had, f = seek && ($$("[data-f]").find((e) => e.dataset.f === seek) ?? (S.open ? null : $(".addto, .add, .playb", $("#body")))); if (f) { f.focus({ preventScroll: true }); if (f.matches("input") && caret != null) f.setSelectionRange(caret, caret); }
  $$("#strip [data-kind]").forEach((b) => b.setAttribute("aria-pressed", b.dataset.kind === S.kind)); $$("#strip [data-state]").forEach((b) => b.setAttribute("aria-pressed", b.dataset.state === (S.state ?? ""))); $$("#strip [data-size]").forEach((b) => b.setAttribute("aria-pressed", b.dataset.size === S.size));
  if (S.goto) { $$(`.cols [data-track="${S.goto}"], .song [data-track="${S.goto}"], .sound [data-track="${S.goto}"]`)[0]?.scrollIntoView({ block: "nearest", inline: "nearest" }); $(".sound .grow1.open")?.scrollIntoView({ block: "start" }); S.goto = null; }
  $$("[data-item]").forEach((e, i) => (e.tabIndex = i ? -1 : 0)); tipFor(); wires(); sides(); lightSends(); edges(); LAYOUT.after?.(); more();
}
/** What a macro moves, brought out while it's pointed at. */
const MOVES = [["Bass", "Filter"], ["Chords", "Filter"], ["Closed hats", "Filter"], ["Percussion loop, dusty", "Filter"], ["Big hall", "Reverb"], ["Lead", "Echo"], ["Sub", "Filter"], ["Bass", "Saw"]];
const idsOf = ([n, d]) => { const t = song.tracks.find((t) => t.name === n); return t ? t.boxes.filter((b) => b.name === d || b.boxes?.some((x) => x.name === d)).flatMap((b) => [b.id, ...(b.boxes ?? []).filter((x) => x.name === d).map((x) => x.id)]) : []; };
const movedBy = (i) => song.macros[i].pin ? [song.macros[i].pin.split(":")[0]] : MOVES.slice(i * 2, i * 2 + 3).flatMap(idsOf);
const someMoves = (id) => S.kind === "busy" && MOVES.some((m) => idsOf(m).includes(id));
function wires() { const on = song.macros[S.macro] ? movedBy(S.macro) : []; $("#body").classList.toggle("pointing", on.length > 0); $$("#body .chip, #body .dev, #body .gn[data-box]").forEach((e) => e.classList.toggle("moved", on.includes(e.dataset.box))); }

// ——— the mouse ———
let press, ghost;
const zoneAt = (x, y, kind) => {
  const el = document.elementsFromPoint(x, y).find((e) => e.closest("#body")); if (!el) return;
  const fx = kind === "effect" || kind === "chain" || kind === "box"; if (fx && el.closest(".canvas:not(:has(.whole))")) return graphZone(x, y, kind, kind === "box" ? press.id : "", el); let c = el.closest("[data-chain]"), row = el.closest("[data-track]"); if (c && track(c.dataset.chain)?.rack && (kind === "chain" || (kind === "box" && boxOf(press.id)?.b.rack))) c = c.parentElement.closest("[data-chain]");
  if (fx && c) { const t = track(c.dataset.chain), v = c.dataset.axis === "y", kids = $$("[data-box]", c).filter((k) => k.closest("[data-chain]") === c || k.parentElement.closest("[data-chain]") === c); let i = kids.findIndex((k) => { const r = k.getBoundingClientRect(); return v ? y < r.top + r.height / 2 : x < r.left + r.width / 2; }); if (i < 0) i = kids.length; i = placeIn(t, i); return { t, i, el: c, kids, v, say: `${t.name}: ${between(t, i)}` }; }
  if (!fx) { const s = el.closest("[data-slot]"); if (s && kind === "sample") { const [id, r] = s.dataset.slot.split(":"); return { t: track(id), slot: +r, el: s, say: `${track(id).name}: clip in scene ${+r + 1}` }; } }
  if (row) { const t = track(row.dataset.track); if (!fx && t.id === "main") return { no: true, el: row, say: "Only effects can go on Master" }; if (!fx && (t.letter || t.id === "drums")) return { no: true, el: row, say: `Only effects can go on ${t.name}` }; const i = placeIn(t, atEnd(t)); return { t, i, el: row, say: fx ? `${t.name}: ${between(t, i)}` : `Use it on ${t.name}` }; }
  if (el.closest("[data-newtrack]") && kind !== "box") return { fresh: true, el: el.closest("[data-newtrack]"), say: "New track" };
};
function dragTo(x, y) {
  const w = $("#win").getBoundingClientRect(), z = zoneAt(x, y, press.kind), line = $("#line");
  $$(".over").forEach((e) => e.classList.remove("over", "cannot")); line.hidden = true;
  ghost.innerHTML = `<b>${esc(press.name)}</b><span>${z ? esc(z.say) : "Drop it on a track"}</span>`; ghost.style.left = Math.min(x - w.left + 12, w.width - ghost.offsetWidth - 4) + "px"; ghost.style.top = Math.min(y - w.top + 10, w.height - ghost.offsetHeight - 4) + "px"; ghost.hidden = false;
  if (z) { (z.el.closest("[data-track]") ?? z.el).classList.add("over", ...(z.no ? ["cannot"] : [])); if (z.kids) { const r = z.el.getBoundingClientRect(), a = z.kids[z.i - 1]?.getBoundingClientRect(), b = z.kids[z.i]?.getBoundingClientRect(), near = a ?? b ?? r; line.hidden = false; const p = z.v ? (a && b ? (a.bottom + b.top) / 2 : a ? a.bottom + 2 : b ? b.top - 2 : r.top + 2) : a && b ? (a.right + b.left) / 2 : a ? a.right + 4 : b ? b.left - 4 : r.left + 4; Object.assign(line.style, z.v ? { left: near.left - w.left + "px", top: p - w.top - 1.5 + "px", width: near.width + "px", height: "3px" } : { left: p - w.left - 1.5 + "px", top: near.top - w.top - 3 + "px", width: "3px", height: near.height + 6 + "px" }); } }
  // Near an edge, what's under it goes on.
  for (const e of $$("#body [data-scroll]")) { const r = e.getBoundingClientRect(); if (x > r.left && x < r.right && y > r.top - 10 && y < r.bottom) { if (e.scrollWidth > e.clientWidth) e.scrollLeft += x > r.right - 36 ? 14 : x < r.left + 36 ? -14 : 0; if (y > r.bottom - 26 && !e.matches(".its")) e.scrollTop += 10; } }
  return z;
}
addEventListener("pointerdown", (e) => {
  const s = e.target.closest?.("[data-set]"), d = e.target.closest?.("[data-drag]");
  if (e.button) return;
  if (s) { e.preventDefault(); s.focus({ preventScroll: true }); const r = s.getBoundingClientRect(), sideways = s.matches(".h, .pan"), len = s.matches(".kn") ? 160 : (sideways ? r.width : r.height); press = { s, x: e.clientX, y: e.clientY, v: setting(s.dataset.set).get(), sideways, len }; if (s.dataset.set.startsWith("macro")) { S.macro = +s.dataset.set.split(":")[1]; wires(); } return; }
  if (d) { const [kind, id, name] = d.dataset.drag.split(":"); press = { d, kind, id, name, x: e.clientX, y: e.clientY }; }
});
addEventListener("pointermove", (e) => {
  if (!press) return;
  if (press.s) { const by = press.sideways ? e.clientX - press.x : press.y - e.clientY; turn(press.s, press.v + (by / press.len) * (e.shiftKey ? 0.2 : 1)); press.moved = true; return; }
  if (!press.on && Math.hypot(e.clientX - press.x, e.clientY - press.y) < 5) return;
  press.on = true; tipFor(); document.body.classList.add("dragging"); press.dx = e.clientX - press.x; press.dy = e.clientY - press.y; press.z = dragTo(e.clientX, e.clientY);
});
const endDrag = () => { document.body.classList.remove("dragging"); $$(".over").forEach((e) => e.classList.remove("over", "cannot")); $("#line").hidden = ghost.hidden = true; };
addEventListener("pointerup", () => {
  const p = press; press = null; if (!p) return;
  if (p.s) { if (p.moved) render(); return; }
  if (!p.on) return;
  endDrag(); addEventListener("click", (e) => { e.stopPropagation(); e.preventDefault(); }, { capture: true, once: true }); setTimeout(() => {}, 0);
  const z = p.z; if (z && !z.no) { if (z.fresh) newTrack(p.kind, p.name); else if (p.kind === "mod" || (p.kind === "box" && z.el.dataset.graph && p.down)) S.pos[p.id] = [(S.pos[p.id]?.[0] ?? 0) + p.dx, (S.pos[p.id]?.[1] ?? 0) + p.dy]; else if (p.kind === "box") moveBox(p.id, z.t.id, z.i); else if (z.slot !== undefined) { keepPast(); z.t.clips[z.slot] = p.name.replace(/\.wav$/, ""); notice(`${p.name.replace(/\.wav$/, "")} added to ${z.t.name}`); } else putOn(p.kind, p.name, z.t.id, z.i); }
  render();
});
addEventListener("click", (e) => {
  const b = e.target.closest?.("[data-do]");
  if (!b) { if (S.open && !e.target.closest("#pop")) { S.open = null; render(); } return; }
  const [k, ...a] = b.dataset.do.split(":"); if (k !== "pop" && S.open && !b.closest("#pop")) S.open = null;
  DO[k]?.(...a); render(b.dataset.f);
  if (S.open && b.closest("#body")) $("#pop button, #pop input")?.focus({ preventScroll: true });
});
/** What a right-click, or ⌘ and Return, opens on this. */
const menuFor = (at) => {
  const b = at.closest("[data-box]"), c = at.closest(".clip:not(.empty, .row)[data-slot], .sc"), set = at.closest("[data-set]"), n = at.closest(".tn[data-do^=sel], .tn[data-do^=into]");
  if (set && !at.closest("[data-macro]") && set.dataset.set !== "volume") { const [k, id, i] = set.dataset.set.split(":"); return [set, k === "knob" && boxOf(id)?.b.rack ? `rknob~${id}~${i}` : "set~" + set.dataset.set.replace(/:/g, "~")]; }
  if (at.closest("[data-modbox]")) return [at.closest("[data-modbox]"), "mod~" + at.closest("[data-modbox]").dataset.modbox];
  if (b && boxOf(b.dataset.box).b.rack) return [b, "rack~" + b.dataset.box];
  if (b) return [b, "box~" + b.dataset.box];
  if (c) return [c, "clip~" + (c.dataset.slot ?? c.dataset.do.slice(4)).split(":")[0]];
  if (n) return [n, "track~" + n.dataset.do.split(":")[1]];
};
addEventListener("contextmenu", (e) => { const m = e.target.closest("[data-macro]"), other = !m && e.target.closest("#body") && menuFor(e.target); if (other) { e.preventDefault(); S.at = `[data-f="${CSS.escape(other[0].dataset.f ?? "")}"]`; if (!other[0].dataset.f) S.at = `[data-box="${other[0].dataset.box}"]`; S.open = "menu-" + other[1]; render(); $("#pop button")?.focus({ preventScroll: true }); return; } if (!m) return; e.preventDefault(); S.at = `[data-macro="${m.dataset.macro}"]`; S.open = "knob-" + m.dataset.macro; render(); });
addEventListener("input", (e) => { if (e.target.matches(".find")) { S.find = e.target.value; render("find"); } });
addEventListener("pointerover", (e) => { const m = e.target.closest?.("[data-macro]"), i = m ? +m.dataset.macro : -1; if (i !== S.macro && !press) { S.macro = i; wires(); } const el = e.target.closest?.("[data-tip], [data-set]"); clearTimeout(tipAt); if (!el) return tipFor(); if (!press) tipAt = setTimeout(() => el.isConnected && tipFor(el), 350); });
addEventListener("focusin", (e) => { if (e.target.matches?.(":focus-visible")) { const el = e.target.closest("[data-tip], [data-set]"); clearTimeout(tipAt); if (el) tipAt = setTimeout(() => el.isConnected && tipFor(el), 350); const m = e.target.closest("[data-macro]"); if (m) { S.macro = +m.dataset.macro; wires(); } } });

// Two lists of the same tracks keep the same place.
addEventListener("scroll", (e) => { const w = e.target.dataset?.sync; if (w) for (const o of $$(`[data-sync="${w}"]`)) if (o !== e.target && Math.abs(o.scrollLeft - e.target.scrollLeft) > 1) o.scrollLeft = e.target.scrollLeft; }, true);

// ——— the keyboard ———
addEventListener("keydown", (e) => {
  const at = document.activeElement, typing = at?.matches("input"), s = at?.dataset?.set, up = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 }[e.key];
  if (S.open && (e.key === "Tab" || (at?.closest("#pop .mn") && (e.key === "ArrowDown" || e.key === "ArrowUp")))) { const l = $$("#pop button, #pop input, #pop [tabindex]"), n = l.indexOf(at) + (e.key === "ArrowUp" || (e.key === "Tab" && e.shiftKey) ? -1 : 1); e.preventDefault(); l.at(n % l.length)?.focus(); return; }
  if (e.key === "Escape") { if (press?.on) { press = null; endDrag(); } else if (S.open) { const id = S.open; S.open = null; render("pop:" + id); } else if (S.map) return; else if (LAYOUT.esc?.()) render(); else if (typing && S.find) { S.find = ""; render("find"); } else tipFor(); return; }
  if (e.metaKey && e.key === ".") { e.preventDefault(); DO.stopagents(); return render(); }
  if ((e.metaKey || e.ctrlKey) && e.key === "z") { e.preventDefault(); DO.undo(); return render(); }
  if (typing) { if (e.key === "ArrowDown") { e.preventDefault(); $("[data-item]")?.focus(); } return; }
  if (s && up) { e.preventDefault(); turn(at, setting(s).get() + up * (e.shiftKey ? 0.01 : 0.05)); return; }
  if (s?.startsWith("macro") && (e.key === "ContextMenu" || (e.metaKey && e.key === "Enter"))) { const i = s.split(":")[1]; S.at = `[data-macro="${i}"]`; S.open = "knob-" + i; render(); $("#pop button")?.focus(); return; }
  if (e.metaKey && e.key === "Enter" && at) { const m = menuFor(at); if (m) { e.preventDefault(); S.at = `[data-f="${CSS.escape(at.dataset.f)}"]`; S.open = "menu-" + m[1]; render(); $("#pop button")?.focus(); return; } }
  const id = at?.dataset?.box ?? at?.dataset?.boxKey;
  if (id && e.altKey && up) { e.preventDefault(); const { t, i } = boxOf(id), to = i + (up > 0 ? 2 : -1); if (to >= 0 && to <= t.boxes.length) moveBox(id, t.id, to); return render(); }
  if (id && (e.key === "Backspace" || e.key === "Delete")) { e.preventDefault(); const { t, i, b } = boxOf(id); keepPast(); take(t, i); const by = t.boxes[Math.min(i, t.boxes.length - 1)]; if (by) S.focus = at.dataset.f.replace(id, by.id); notice(`${b.name} removed from ${t.name}`); return render(); }
  if (at?.matches("[data-item]") && up) { e.preventDefault(); const l = $$("[data-item]"), n = l[l.indexOf(at) + (up > 0 ? 1 : -1)] ?? $(".find"); n.focus(); return; }
  if (at?.matches("[data-item][data-drag]") && e.key === "Enter") { e.preventDefault(); S.pre = at.dataset.drag.split(":")[1]; S.at = `.it.on`; S.open = "puton"; render(); $("#pop button")?.focus(); return; }
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  if (e.key === " " && !at?.matches("button")) { e.preventDefault(); DO.play(); return render(); }
  if ("123".includes(e.key)) { DO.view(["song", "clips", "sound"][e.key - 1]); render(); }
});

// ——— what moves ———
let t0 = performance.now(), beat = 0;
function tick(now) {
  const dt = Math.min(100, now - t0); t0 = now; if (S.play) beat += (dt / 60000) * 122;
  if (now - (tick.at ?? 0) > 60) { tick.at = now; const hit = S.play ? Math.exp(-(beat % 1) * 2.2) : 0; $$("[data-meter]").forEach((m, i) => { const t = track(m.closest("[data-set]").dataset.set.split(":")[1]), on = S.play && t && !t.mute && (t.playing >= 0 || t.id === "main" || !t.clips?.length); m.style.setProperty("--m", on ? (m.dataset.meter * (0.42 + 0.4 * (i % 3 ? hit : 1 - hit * 0.6))).toFixed(2) : 0); }); const ph = $("[data-ph]"); if (ph) ph.style.setProperty("--p", ((20.25 + (beat % 32) / 4 - (S.kind === "busy" ? 0 : 20.25)) / BARS).toFixed(4)); if (S.preplay) { const p = ((now - S.preat) / 4000); if (p > 1) { S.preplay = false; render(); } else $$("[data-w]").forEach((r) => r.classList.toggle("h", r.dataset.w < p)); } }
  requestAnimationFrame(tick);
}
function start() {
  const q = new URLSearchParams(location.hash.slice(1)); S.size = q.get("size") ?? "large"; LAYOUT.first?.(); for (const [k, v] of q) S[k] = v === "0" ? false : v === "1" ? true : v;
  if (S.kind !== "busy") song = nearlyEmpty();
  ghost = $("#ghost");
  if (S.size === "small") { S.agents = q.get("agents") === "1"; LAYOUT.onSize?.(); }
  $("#strip").addEventListener("click", (e) => { const b = e.target.closest("button"); if (!b) return; if (b.dataset.kind) { S.kind = b.dataset.kind; song = S.kind === "busy" ? busy() : nearlyEmpty(); past = []; S.sel = ""; S.unfold = {}; } if (b.dataset.state !== undefined) S.state = b.dataset.state; if (b.dataset.size) { S.size = b.dataset.size; S.agents = !small(); S.browser = true; LAYOUT.onSize?.(); LAYOUT.first?.(); } render(); });
  render(); requestAnimationFrame(tick);
}
