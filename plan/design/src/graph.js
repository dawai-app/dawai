// The Sound view: a track's sound as a graph, and the whole song's. A rack is a group of devices with a name and knobs of
// its own: it can stand anywhere, folds up to those knobs, and holds devices as a track does.
S.z = 1; S.pos = {}; S.pick = []; S.map = null;
let GAP = 22, HEAD = 28, PIC = 42, ROW = 72, COL = 63, low = false;
/** A low graph: knobs in one row and no pictures, for where there's little height. */
const measure = () => { low = !!LAYOUT.low?.() && S.z >= 1; GAP = low ? 14 : 22; PIC = low ? 0 : 42; COL = low ? 56 : 63; };

// ——— the small picture on each device, drawn from its knobs ———
const PW = 100, PH = 36;
const line = (f, n = 50) => Array.from({ length: n + 1 }, (_, i) => `${i ? "L" : "M"}${((i / n) * PW).toFixed(1)} ${(PH / 2 - f(i / n) * (PH / 2 - 3)).toFixed(1)}`).join("");
const noise = (n) => { const x = Math.sin(n * 127.1) * 43758.5; return x - Math.floor(x); };
const PICTURE = {
  Saw: (k) => line((x) => 1 - 2 * ((x * 4) % 1) * (0.6 + k[1] * 0.4), 200), "Two oscillators": (k) => line((x) => (Math.sin(x * 18) + Math.sin(x * (18 + k[1] * 9))) / 2, 120), "FM pair": (k) => line((x) => Math.sin(x * 14 + 4 * k[1] * Math.sin(x * 28)), 160),
  Sampler: (k) => line((x) => (noise(Math.round(x * 100)) * 2 - 1) * Math.exp(-x * (4 - 3 * k[2])), 100), Grains: (k) => line((x) => Math.sin(x * 90) * Math.max(0, Math.sin(x * (8 + 10 * k[0]))) ** 2, 200), "Kick drum": (k) => line((x) => Math.sin(40 * (1 - Math.exp(-x * 3))) * Math.exp(-x * (5 - 4 * k[2])), 160), "Metal noise": (k) => line((x) => (noise(Math.round(x * 140)) * 2 - 1) * Math.exp(-x * (12 - 9 * k[1])), 140),
  Filter: (k) => line((x) => { const c = 0.15 + k[0] * 0.75; return x < c ? 0.2 + k[1] * 1.0 * Math.exp(-((x - c) ** 2) * 160) : 0.2 + k[1] * Math.exp(-((x - c) ** 2) * 160) - (x - c) * 5; }).replace(/(\d+\.\d) (\d+\.\d)/g, (_, a, b) => `${a} ${Math.min(PH - 1, +b)}`),
  EQ: (k) => line((x) => (k[0] - 0.5) * 2 * Math.exp(-x * 6) + (k[1] - 0.5) * 2 * Math.exp(-((x - 0.5) ** 2) * 40) + (k[2] - 0.5) * 2 * Math.exp(-(1 - x) * 6)),
  Drive: (k) => line((x) => Math.tanh((x * 2 - 1) * (1 + k[0] * 9))), Clipper: (k) => line((x) => Math.max(-0.8, Math.min(0.8, (x * 2 - 1) * (1 + k[0] * 4)))), Crusher: (k) => line((x) => Math.round(Math.sin(x * 12.5) * (2 + k[0] * 6)) / (2 + k[0] * 6), 100), Tape: (k) => line((x) => Math.tanh(Math.sin(x * 12.5) * (1 + k[0] * 3)) * (0.8 + 0.2 * Math.sin(x * 40 * k[1]))),
  Compressor: (k) => line((x) => { const t = 0.2 + k[0] * 0.7; return (x < t ? x : t + (x - t) * (1 - k[1])) * 1.8 - 0.9; }), Limiter: (k) => line((x) => Math.min(x * 2.4, k[0] * 1.9) - 0.95), Gate: (k) => line((x) => (x < k[0] ? -0.9 : x * 1.6 - 0.8), 100),
  Echo: (k) => Array.from({ length: 8 }, (_, i) => { const x = 4 + i * (7 + k[0] * 11), h = 30 * Math.max(0.04, (0.35 + k[1] * 0.6) ** i); return x < PW ? `M${x} ${PH - 3}V${(PH - 3 - h).toFixed(1)}` : ""; }).join(""), Reverb: (k) => Array.from({ length: 50 }, (_, i) => `M${i * 2 + 1} ${PH - 3}V${(PH - 3 - 30 * noise(i + 3) * Math.exp(-i / (5 + k[1] * 40))).toFixed(1)}`).join(""),
  Chorus: (k) => line((x) => Math.sin(x * 12.5) * 0.7) + line((x) => Math.sin(x * 12.5 + 0.3 + k[1]) * 0.7), Phaser: (k) => line((x) => 0.6 - 1.4 * k[1] * (Math.exp(-((x - 0.3) ** 2) * 200) + Math.exp(-((x - 0.65) ** 2) * 200)), 100), Width: (k) => `M50 ${PH - 3}L${50 - k[0] * 46} 6M50 ${PH - 3}L${50 + k[0] * 46} 6M50 ${PH - 3}V6`,
  LFO: () => line((x) => Math.sin(x * 12.56) * 0.8), Envelope: (k) => `M2 ${PH - 3}L${4 + k[0] * 40} 4L${20 + k[0] * 40 + k[1] * 30} ${PH - 12}H80L98 ${PH - 3}`,
};
const picture = (b) => `<svg class="pic" viewBox="0 0 ${PW} ${PH}" preserveAspectRatio="none" aria-hidden="true"><path d="${(PICTURE[b.name] ?? PICTURE.Drive)(b.knobs.map((k) => k.v).concat(0.5, 0.5, 0.5))}"/></svg>`;

// ——— where everything stands ———
const colsOf = (b) => Math.min(low ? 4 : 2, Math.max(1, b.knobs.length));
const far = (b) => S.z < 1 && !(LAYOUT.peek && S.pick.includes(b.id));
const sizeOf = (b) => { if (far(b)) return { w: 118, h: 78 }; const c = colsOf(b), rows = Math.ceil(b.knobs.length / c); return { w: b.rack ? 176 : Math.max(134, c * COL + 12), h: HEAD + (b.rack ? 22 : PIC) + rows * ROW + 8 }; };
/** Lays out a row of devices with what moves them below. Gives back the things to draw and how much room they take. */
function lay(holder, x, y, out, mods = holder.mods ?? []) {
  let right = x, bottom = y; const ends = [];
  const one = (b, bx, by) => {
    const p = S.pos[b.id] ?? [0, 0], X = bx + p[0], Y = by + p[1];
    if (b.rack && b.open) {
      const kn = S.z < 1 ? 0 : b.knobs.length ? ROW + 8 : 34, at = { x: X, y: Y, frame: true, b, kn }; out.frames.push(at);
      const inner = lay(b, X + 10, Y + HEAD + kn + (b.note ? 50 : 22), out); at.w = Math.max(inner.right - X + 10, S.z < 1 ? 150 : b.knobs.length * COL + 96); at.h = inner.bottom - Y + (b.boxes.length ? 14 : 34);
      if (inner.first && !b.note) out.cables.push({ from: [X, Y + 14], to: [inner.first.x, inner.first.y + 14], inside: true }); if (inner.first) out.cables.push( { from: [inner.last.x + inner.last.w, inner.last.y + 14], to: [X + at.w, Y + 14], inside: true });
      return at;
    }
    const at = { ...sizeOf(b), x: X, y: Y, b }; out.nodes.push(at); return at;
  };
  const row = [], n = holder.note ?? 0;
  if (n) { // what runs once for each note stands in a frame of its own
    const l = lay({ boxes: holder.boxes.slice(0, n), mods }, x + 10, y, out), at = { x, y: y - 30, w: l.right - x + 10, h: l.bottom - y + 42 }; mods = [];
    out.notes.push(at); row.push({ ...at, y }); if (l.last) out.cables.push({ from: [l.last.x + l.last.w, l.last.y + 14], to: [x + at.w, y + 14], inside: true }); right = x + at.w + GAP; bottom = l.bottom + 12;
  }
  for (const b of holder.boxes.slice(n)) { const at = one(b, right, y); row.push(at); right = Math.max(right, at.x - (S.pos[b.id]?.[0] ?? 0) + at.w) + GAP; bottom = Math.max(bottom, at.y + at.h); }
  row.forEach((a, i) => { if (i) out.cables.push({ from: [row[i - 1].x + row[i - 1].w, row[i - 1].y + 14], to: [a.x, a.y + 14] }); });
  const under = new Map(), all1 = mods.map((m) => [m, row.find((a) => m.to.some(([id]) => id === a.b?.id)) ?? row[0]]); all1.forEach(([m, t]) => under.set(t, (under.get(t) ?? -12) + sizeOf(m).w + 12));
  for (const m of mods) {
    const t = row.find((a) => m.to.some(([id]) => id === a.b?.id)) ?? row[0]; if (!t) continue;
    const taken = out.nodes.filter((n) => n.mod && n.under === t).reduce((w, n) => w + n.w + 12, 0), left = Math.max(x, Math.min(t.x, right - GAP - under.get(t))), p = S.pos[m.id] ?? [0, 0];
    if (!t.b) continue; const at = { ...sizeOf(m), x: left + taken + p[0], y: t.y + t.h + 30 + p[1], b: m, mod: true, under: t }; out.nodes.push(at); bottom = Math.max(bottom, at.y + at.h); right = Math.max(right, at.x + at.w + GAP);
  }
  return { right: right - GAP, bottom, first: row[0], last: row.at(-1), row };
}
/** Where a knob is, for a thin cable: the foot or the top of its device, in line with the knob. */
const spot = (at, i, top) => !at.b.knobs.length || at.h < 100 ? [at.x + at.w / 2, top ? at.y : at.y + at.h] : [at.x + 6 + ((i % colsOf(at.b)) + 0.5) * ((at.w - 12) / colsOf(at.b)), top ? at.y : at.y + at.h];
const bend = ([a, b], [c, d]) => { const m = Math.max(14, Math.abs(c - a) / 2); return `M${a} ${b}C${a + m} ${b} ${c - m} ${d} ${c} ${d}`; };
const drop = ([a, b], [c, d]) => { const m = Math.max(12, Math.abs(d - b) / 2) * (d > b ? 1 : -1); return `M${a} ${b}C${a} ${b + m} ${c} ${d - m} ${c} ${d}`; };

function graph(t) {
  measure();
  const out = { frames: [], nodes: [], cables: [], notes: [] }, thin = [];
  let x = 14; const y = t.note ? 48 : 18, from = sendersTo(t.id), inputs = from.length && (!t.clips.length);
  let ins = "";
  if (inputs) { const h = Math.min(16, from.length) * 26 + 40; ins = `<section class="gn inp" style="left:${x}px;top:${y}px;width:${t.letter ? 184 : 150}px;height:${h}px"><header><b>Inputs ${from.length}</b></header><ul data-scroll="inp">${from.map((f) => `<li style="${tint(f)}"><button type="button" class="tn" data-do="sel:${f.id}" data-f="in:${f.id}"><span>${esc(f.name)}</span></button>${t.letter ? sendKnob(f, t.id).replace('data-f="', 'data-f="gin:') : ""}</li>`).join("")}</ul></section>`; x += (t.letter ? 184 : 150) + GAP; }
  let last = inputs ? [x - GAP, y + 14] : null; const l = lay(t, x, y, out); if (l.first && last) out.cables.push({ from: last, to: [l.first.x, l.first.y + 14] }); if (l.last) { last = [l.last.x + l.last.w, l.last.y + 14]; x = l.right + GAP; }
  const frame = out.notes.map((f) => `<div class="fr1" style="left:${f.x}px;top:${f.y}px;width:${f.w}px;height:${f.h}px"><b>Notes</b></div>`).join("");
  const end = { x, y, w: 160, h: S.z < 1 ? 68 : t.id === "main" ? 96 : song.sends.length ? 196 : 146 }; if (last) out.cables.push({ from: last, to: [x, y + 14] });
  // Thin cables: from an LFO, an envelope or a rack's knob to each knob it moves.
  const where = (id) => out.nodes.find((a) => a.b.id === id) ?? out.frames.find((a) => a.b.id === id);
  for (const m of out.nodes.filter((a) => a.mod)) m.b.to.forEach(([id, k], i) => { const a = where(id); if (a) thin.push([drop([m.x + m.w / 2, m.y], spot(a, k)), `cut:${m.b.id}:${i}`, spot(a, k)]); });
  for (const f of out.frames) f.b.knobs.forEach((k, j) => (k.to ?? []).forEach(([id, n], i) => { const a = where(id); if (a && S.z >= 1) { const s = [f.x + 10 + (j + 0.5) * COL, f.y + HEAD + ROW + 8]; thin.push([drop(s, spot(a, n, true)), `cutk:${f.b.id}:${j}:${i}`, spot(a, n, true)]); } }));
  let side = ""; for (const a of out.nodes) if (a.b.side) { const s = track(a.b.side), Y = a.y + a.h + 30; side += `<button type="button" class="gn sidec" style="left:${a.x}px;top:${Y}px;${tint(s)}" data-do="pop:side-${a.b.id}" data-f="pop:side-${a.b.id}" data-tip="Sidechain: ${esc(s.name)}|This device follows ${esc(s.name)}.">Sidechain: <b>${esc(s.name)}</b></button>`; a.sidey = Y; }
  const W = end.x + end.w + 24, H = Math.max(...out.nodes.map((a) => a.y + a.h), ...out.nodes.map((a) => (a.sidey ?? 0) + 28), ...out.frames.map((a) => a.y + a.h), ...out.notes.map((a) => a.y + a.h), end.y + end.h, 200) + 24, live = t.playing >= 0 && !t.mute;
  return `<div class="graph${S.z < 1 ? " far" : ""}${low ? " low1" : ""}${live ? " live" : ""}" style="${tint(t)};width:${W}px;height:${H}px" data-graph="${t.id}">${out.frames.map(rackFrame).join("")}${frame}
<svg class="cab" width="${W}" height="${H}" aria-hidden="true">${out.cables.map((c) => `<path class="${c.inside ? "in" : ""}" d="${bend(c.from, c.to)}"/>`).join("")}${out.nodes.filter((a) => a.sidey).map((a) => `<path class="sc1" style="stroke:${track(a.b.side).colour}" d="M${a.x + 40} ${a.sidey}V${a.y + a.h}"/>`).join("")}${thin.map(([d, cut, [cx, cy]]) => `<path class="thin" d="${d}"/><circle cx="${cx}" cy="${cy}" r="3.5"/><path class="near" data-do="pop:cut-${cut.replace(/:/g, "~")}" data-f="pop:cut-${cut.replace(/:/g, "~")}" d="${d}"/>`).join("")}</svg>${ins}${out.nodes.map((a) => node(a, t)).join("")}${side}
<section class="gn end" style="left:${end.x}px;top:${end.y}px;width:${end.w}px;height:${end.h}px" aria-label="Level and sends"><header><b>${t.id === "main" ? "Output" : "Level"}</b><span class="dim">${db(t.level)}</span></header>${levelOf(t, "h")}${S.z < 1 ? "" : t.id === "main" ? reading() : `${pan(t)}<span class="bts">${muteSolo(t)}</span>${song.sends.length ? `<span class="sds">${sendsOf(t)}</span>` : ""}${outOf(t)}`}</section></div>`;
}
const kn3 = (b) => `<div class="kns g" style="grid-template-columns:repeat(${colsOf(b)},1fr)">${b.knobs.map((k, i) => gknob(b, k, i)).join("")}</div>`;
const gknob = (b, k, i) => `<span class="gk${k.moved ? " mv" : ""}"${k.moved ? ` data-mod="${k.moved}"` : ""}>${knob(`knob:${b.id}:${i}`, k.n, k.v, k.t, "", k.off ? OFFMARK : k.moved ? `<i class="wavem">${icon("wavy")}</i>` : "")}${b.rack ? `<button type="button" class="port dn" data-port="rk:${b.id}:${i}" data-tip="Drag to a knob to map it|" tabindex="-1" aria-hidden="true"></button>` : ""}</span>`;
const node = (a, t) => { const b = a.b, wait = b.waits ? " waits" : ""; return `<section class="gn dv${b.off ? " dead" : ""}${a.mod ? " mod" : ""}${b.rack ? " rk" : ""}${S.pick.includes(b.id) ? " pick" : ""}${wait}" style="left:${a.x}px;top:${a.y}px;width:${a.w}px;height:${a.h}px" ${a.mod ? `data-modbox="${b.id}"` : `data-box="${b.id}"`} aria-label="${esc(b.name)}"><header data-drag="${a.mod ? "mod" : "box"}:${b.id}:${esc(b.name)}"><button type="button" class="grip" data-do="pick:${b.id}" data-f="g:${b.id}" data-box-key="${a.mod ? "" : b.id}">${b.rack ? icon("rack") : ""}${esc(b.name)}</button>${b.rack ? ibtn("right", `Open ${b.name}`, `rack:${b.id}`, "", "tiny") : ""}${S.z < 1 ? "" : `<button type="button" class="sw" data-do="boxoff:${b.id}" data-f="boxoff:${b.id}" aria-pressed="${!b.off}" aria-label="${esc(b.name)} on">${b.off ? "Off" : "On"}</button>`}</header>${b.rack ? `<p class="inrk">${esc(b.boxes.map((x) => x.name).join(", ") || "Empty")}</p>` : low && !far(b) ? "" : picture(b)}${far(b) ? "" : kn3(b)}${a.mod ? `<button type="button" class="port up" data-port="mod:${b.id}" data-tip="Drag to a knob to map it|" tabindex="-1" aria-hidden="true"></button>` : ""}</section>`; };
const rackFrame = (a) => { const b = a.b; return `<section class="gn rkf${S.pick.includes(b.id) ? " pick" : ""}" style="left:${a.x}px;top:${a.y}px;width:${a.w}px;height:${a.h}px" data-box="${b.id}" aria-label="Rack ${esc(b.name)}"><header data-drag="box:${b.id}:${esc(b.name)}"><button type="button" class="grip" data-do="pick:${b.id}" data-f="g:${b.id}" data-box-key="${b.id}">${icon("rack")}${esc(b.name)}</button><span class="sp"></span>${ibtn("down", `Fold ${b.name}`, `rack:${b.id}`, "", "tiny")}${S.z < 1 ? "" : `<button type="button" class="sw" data-do="boxoff:${b.id}" data-f="boxoff:${b.id}" aria-pressed="${!b.off}" aria-label="${esc(b.name)} on">${b.off ? "Off" : "On"}</button>`}</header>${S.z < 1 ? "" : `<div class="rkk">${b.knobs.map((k, i) => gknob(b, k, i)).join("")}${btn("+ Knob", `rackknob:${b.id}`, "s", "Add a knob to this rack|Then click what it should move.")}</div>`}${b.boxes.length ? "" : `<p class="inrk">Empty. Drop a device here.</p>`}</section>`; };

// ——— the whole song: every track, where it goes, and what feeds what ———
const canvasW = () => LAYOUT.room ? LAYOUT.room() : (small() ? 1080 : 1440) - (S.browser ? (small() ? 206 : 256) : 0) - (S.agents2 ? 236 : 0) - 14;
function songGraph() {
  const hub = (id) => hubs.findIndex((h) => h.id === id), own = song.tracks.filter((t) => t.clips.length), hubs = song.tracks.filter((t) => !t.clips.length), R = 33, H = Math.max(own.length * R + 20, 730), x1 = 24, W = Math.max(canvasW(), 860), hx = W - 324, mx = W - 122, rowW = hx - 100 - x1;
  const ay = (i) => 12 + i * R, tall = hubs.map((h) => 44 + h.boxes.length * 27), hy = (i) => 12 + tall.slice(0, i).reduce((a, b) => a + b, 0), my = hubs.length ? hy(hubs.length) - 8 : 12, straight = own.filter((t) => hub(t.out) < 0); let p = "";
  const end = x1 + rowW;
  own.forEach((t, i) => { const y = ay(i) + 13, h = hub(t.out), to = [hx, hy(h < 0 ? 0 : h) + 13], q0 = hubs.length ? my + 13 + (straight.indexOf(t) - straight.length / 2) * 4 : y; p += h < 0 ? `<path class="out${t.playing < 0 ? " idle" : ""}" data-a="${t.id}" style="stroke:${t.colour}" d="M${x1 + 20} ${y}H${end}C${end + 60} ${y} ${hx - 70} ${q0} ${hx - 10} ${q0}H${mx - 60}C${mx - 25} ${q0} ${mx - 25} ${my + 13} ${mx} ${my + 13}"/>` : `<path class="out${t.playing < 0 ? " idle" : ""}" data-a="${t.id}" style="stroke:${t.colour}" d="M${x1 + 20} ${y}H${end}C${end + 50} ${y} ${to[0] - 50} ${to[1]} ${to[0]} ${to[1]}"/>`; for (const [id] of song.sends) if (t.sends[id] > 0) { const q = hy(hub(id)) + 20; p += `<path class="send" data-a="${t.id}" data-b="${id}" style="stroke:${t.colour}" d="M${end} ${y}C${end + 55} ${y} ${hx - 55} ${q} ${hx} ${q}"/>`; } });
  hubs.forEach((h, i) => { p += `<path class="out" data-a="${h.id}" style="stroke:${h.colour}" d="${bend([hx + 160, hy(i) + 13], [mx, my + 13])}"/>`; });
  return `<div class="graph whole" style="width:${W}px;height:${H}px"><svg class="cab" width="${W}" height="${H}" aria-hidden="true">${p}<g id="sides"></g></svg>${own.map((t, i) => `<div class="tr1" data-track="${t.id}" data-over="${t.id}" style="top:${ay(i)}px;left:${x1}px;width:${rowW}px;${tint(t)}">${nameOf(t, t.playing >= 0 ? "lit" : "tile").replace('data-do="sel:', 'data-do="into:')}${chips(t, "x", "whole")}</div>`).join("")}${hubs.map((h, i) => `<section class="gn hub" data-track="${h.id}" data-over="${h.id}" style="left:${hx}px;top:${hy(i)}px;width:160px;${tint(h)}">${nameOf(h, "lit").replace('data-do="sel:', 'data-do="into:')}${chips(h, "y", "hub")}</section>`).join("")}<section class="gn hub" data-track="main" style="left:${mx}px;top:${my}px;width:112px;${tint(song.master)}">${nameOf(song.master, "tile").replace('data-do="sel:', 'data-do="into:')}${chips(song.master, "y", "hub")}</section></div>`;
}
/** In the whole song: a thin cable from a track to each device that follows it, down the left edge and between the rows. */
function sides() {
  const g = $("#sides"); if (!g) return; const o = $(".whole").getBoundingClientRect(); let p = "", n = 0;
  for (const t of song.tracks) for (const b of t.boxes) { const s = b.side ?? b.boxes?.find((x) => x.side)?.side, a = s && $(`.whole [data-track="${s}"] .tn`), c = s && $(`.whole [data-box="${b.id}"]`); if (!a || !c) continue; const r = a.getBoundingClientRect(), q = c.getBoundingClientRect(), x = 14 - n++ * 5, y = q.top - o.top - 4, cx = q.left - o.left + 14; p += `<path class="sc1" style="stroke:${track(s).colour}" d="M${r.left - o.left} ${r.top - o.top + 13}H${x}V${y}H${cx}V${q.top - o.top}"/><circle cx="${cx}" cy="${q.top - o.top}" r="3" style="fill:${track(s).colour}"/>`; }
  g.innerHTML = p;
}
const lightSends = () => $$(".whole .send").forEach((e) => { const at = S.over ?? S.sel; e.classList.toggle("on", e.dataset.a === at || e.dataset.b === at); });
const mapName = () => { const [k, id, i] = S.map; return k === "mod" ? modOf(id).name : boxOf(id).b.knobs[i].n; };
/** The list of tracks beside a graph. */
const rail = (t = selected()) => `<nav class="rail2" aria-label="Tracks" data-scroll="rail2">${song.tracks.map((x) => `<button type="button" class="tn" data-track="${x.id}" data-do="into:${x.id}" data-f="rail:${x.id}" style="${tint(x)}" aria-pressed="${t.id === x.id}">${x.letter ? `<b class="lt">${x.letter}</b> ` : ""}<span>${esc(x.name)}</span>${whoMark(x)}</button>`).join("")}<button type="button" class="tn" data-newtrack data-do="newtrack" data-f="newtrack"><span class="dim">+ Track</span></button><button type="button" class="tn mas" data-track="main" data-do="into:main" data-f="rail:main" style="${tint(song.master)}" aria-pressed="${t.id === "main"}"><span>Master</span></button></nav>`;
/** A track's graph with what works on it. `both`: the whole song can be shown here too. */
const gmain = ({ t = selected(), both = true, extra = "" } = {}) => { const whole = both && S.whole; return `<div class="gmain"><div class="gtools">${both ? choices(["Track", "Whole song"], whole ? "Whole song" : "Track", "show", "Show") : ""}${whole ? "" : `<b class="who-is" style="${tint(t)}">${esc(t.name)}</b>`}${S.map ? `<span class="mapping" role="status">Click a knob for <b>${esc(mapName())}</b> to move</span>${btn("Done", "mapdone", "s on")}` : whole ? `<span class="dim">Thick: output. Thin: sends.</span>` : `${addTo(t)}${btn(`Group into rack<kbd>⌘G</kbd>`, "group", "s" + (S.pick.length ? "" : " rest"), "Group into rack|⇧-click devices next to each other first.")}`}<span class="sp"></span>${extra}${Object.keys(S.pos).length && !whole ? btn("Tidy", "tidy", "s", "Tidy|Lines the devices up again.") : ""}${whole ? "" : `<span class="zm" role="group" aria-label="Zoom">${btn("−", "zoom:-1", "s", "Zoom out|")}<span>${S.z < 1 ? "60 %" : "100 %"}</span>${btn("+", "zoom:1", "s", "Zoom in|")}</span>`}</div><div class="canvas"${whole ? "" : ` data-track="${t.id}"`} data-scroll="canvas${whole ? "" : t.id}">${whole ? songGraph() : graph(t)}</div></div>`; };
const graphView = (o) => `<div class="gview">${S.whole ? "" : rail()}${gmain(o)}</div>`;
/** Knobs somebody has pinned, and those for several tracks at once. Nothing in a new song. */
const pinned = (cls) => song.macros.length ? `<div class="${cls}" role="group" aria-label="Pinned knobs"><span class="dim">Pinned</span>${song.macros.map((m, i) => macroKnob(m, i)).join("")}<span class="mend">${btn("+ Macro", "none", "s", "Add a macro|One knob for several tracks.")}</span></div>` : "";

// ——— doing things with it ———
ICONS.rack = '<path d="M2 3h12v10H2zM2 6.5h12"/><circle cx="5" cy="10" r="1"/><circle cx="8" cy="10" r="1"/><circle cx="11" cy="10" r="1"/>'; ICONS.wavy = '<path d="M1.5 8c2-6 4-6 6.500 0s4.500 6 6.500 0"/>';
KIND.chain = ["rack", "rack"]; KIND.irack = ["rack", "instrument rack"];
const aRack = (name, boxes, knobs = [], open = false) => ({ id: "x" + ++made, name, rack: true, boxes, knobs, open });
const modOf = (id) => { for (const t of all()) for (const h of [t, ...t.boxes.filter((b) => b.rack)]) { const m = (h.mods ?? []).find((m) => m.id === id); if (m) return m; } };
/** Which knobs something else moves, worked out again after each change. A pinned knob is the one on its rack. */
function marks() {
  // What a rack's knobs move outside it stays behind.
  for (const t of all()) for (const h of t.boxes) if (h.rack) for (const k of h.knobs) if (k.to) k.to = k.to.filter(([id]) => h.boxes.some((b) => b.id === id));
  for (const t of all()) { const every = flat(t); every.forEach((b) => b.knobs.forEach((k) => delete k.moved)); for (const h of [t, ...t.boxes.filter((b) => b.rack)]) { const say = (to, name) => to.forEach(([id, i]) => { const k = every.find((b) => b.id === id)?.knobs[i]; if (k) k.moved = k.moved ? `${k.moved}, ${name}` : name; }); for (const m of h.mods ?? []) say(m.to, m.name); if (h.rack) for (const q of h.knobs) say(q.to ?? [], q.n); } }
  song.macros = song.macros.filter((m) => !m.pin || boxOf(m.pin.split(":")[0])); for (const m of song.macros) if (m.pin) { const [id, i] = m.pin.split(":"), k = boxOf(id).b.knobs[i]; m.n = k.n; m.v = k.v; m.t = k.t; }
  S.pick = S.pick.filter((id) => boxOf(id)); if (S.map && !(S.map[0] === "mod" ? modOf(S.map[1]) : boxOf(S.map[1])?.b.knobs[S.map[2]])) S.map = null;
}
Object.assign(DO, {
  into(id, b) { S.whole = false; S.sel = id; S.pick = b ? [b] : []; S.map = null; LAYOUT.onInto?.(id); }, show(v) { S.whole = v !== "Track"; S.map = null; S.pick = []; }, tidy() { S.pos = {}; },
  zoom(d) { S.z = +d < 0 ? 0.6 : 1; },
  rack(id) { const { b } = boxOf(id); b.open = !b.open; S.pick = []; S.open = null; }, pick(id) { S.pick = S.shift ? (S.pick.includes(id) ? S.pick.filter((x) => x !== id) : [...S.pick, id]) : S.pick.length === 1 && S.pick[0] === id ? [] : [id]; },
  group(one) {
    if (one) S.pick = [one]; S.open = null; const got = S.pick.map(boxOf).filter(Boolean); if (!got.length) return notice("⇧-click the devices to group first", false);
    const h = got[0].t; if (got.some((g) => g.b.rack || g.t.rack)) return notice("A rack can’t go inside a rack", false);
    let at = got.map((g) => g.i).sort((a, b) => a - b), n = h.note ?? 0; if (at[0] < n) at = [...new Set([...Array(n).keys(), ...at])]; // the Notes frame goes in whole
    if (at.at(-1) - at[0] !== at.length - 1) return notice("Only devices next to each other", false);
    keepPast(); const mine = h.boxes.splice(at[0], at.length), r = aRack("New rack", mine, [], true), ids = mine.map((b) => b.id);
    if (at[0] < n) { r.note = n; h.note = 0; } r.mods = (h.mods ?? []).filter((m) => m.to.every(([id]) => ids.includes(id))); h.mods = (h.mods ?? []).filter((m) => !r.mods.includes(m));
    h.boxes.splice(at[0], 0, r); S.pick = [r.id]; S.sel = h.id; notice(`${mine.length} ${mine.length > 1 ? "devices" : "device"} grouped into a rack`);
  },
  ungroup(id) { const { t, i, b } = boxOf(id); keepPast(); t.boxes.splice(i, 1, ...b.boxes); if (b.note) t.note = b.note; if (b.mods) t.mods = [...(t.mods ?? []), ...b.mods]; S.open = null; S.pick = []; notice(`${b.name} ungrouped`); },
  rackknob(id) { const { b } = boxOf(id); keepPast(); b.knobs.push({ n: `Knob ${b.knobs.length + 1}`, v: 0.5, t: "50 %", to: [] }); b.open = true; S.whole = false; S.z = 1; S.open = null; S.map = ["rk", id, b.knobs.length - 1]; },
  mapfrom(k, id, i) { if (k === "rk") boxOf(id).b.open = true; S.sel = rootOf(id)?.id ?? S.sel; S.view = "sound"; S.whole = false; S.z = 1; S.open = null; S.map = [k, id, i]; }, mapdone() { S.map = null; },
  mapto(at, pulled) {
    const [, id, i] = at.split(":"), [k, from, n] = S.map, q = k === "mod" ? modOf(from) : boxOf(from).b.knobs[n], to = q.to ??= [];
    if (id === from || (k === "rk" && !boxOf(from).b.boxes.some((x) => x.id === id))) return notice("Choose a knob inside this rack", false);
    const old = to.findIndex(([x, y]) => x === id && y === +i); if (old >= 0 && pulled) return notice("Already connected", false); keepPast(); if (old >= 0) { to.splice(old, 1); notice("Disconnected"); } else { to.push([id, +i]); if (/^Knob \d+$/.test(q.n ?? "")) q.n = boxOf(id).b.knobs[i].n; }
  },
  cut(what, id, a, b) { keepPast(); if (what === "cut") modOf(id).to.splice(+a, 1); else boxOf(id).b.knobs[a].to.splice(+b, 1); S.open = null; notice("Disconnected"); },
  uncable(id, i) { keepPast(); const drop1 = (l) => { const j = l.findIndex(([a, b]) => a === id && b === +i); if (j >= 0) l.splice(j, 1); }; for (const t of all()) for (const h of [t, ...t.boxes.filter((b) => b.rack)]) { (h.mods ?? []).forEach((m) => drop1(m.to)); if (h.rack) h.knobs.forEach((k) => k.to && drop1(k.to)); } S.open = null; notice("Disconnected"); },
  saverack(id) { const { b } = boxOf(id), l = LIBRARY.find(([n]) => n === "Racks")[1], src = b.boxes.some((x) => SOURCES.includes(x.name)); if (!l.some((x) => x[0] === b.name)) l.unshift([b.name, b.boxes.map((x) => x.name).join(", "), src ? "irack" : "chain", "yours"]); SAVED[b.name] = JSON.stringify(b); S.cat = "Racks"; S.browser = true; S.open = null; notice(`${b.name} saved to Racks`, false); },
  pin(id, i) { const pin = id + ":" + i; keepPast(); S.open = null; if (song.macros.some((m) => m.pin === pin)) { song.macros = song.macros.filter((m) => m.pin !== pin); return notice("Unpinned"); } song.macros.push({ n: "", v: 0, t: "", moves: `${boxOf(id).b.name} on ${rootOf(id).name}`, pin }); notice("Pinned"); },
  sidec(id, to) { keepPast(); const { b } = boxOf(id); if (to) b.side = to; else delete b.side; S.open = null; },
});
const SAVED = {};
/** Drops in a graph: the frame of an open rack it's over, or the track itself. Nothing goes into a rack that is one. */
function graphZone(x, y, kind, name, el) {
  const g = el.closest("[data-graph]") ?? $("[data-graph]", el.closest(".canvas")); if (!g) return; let t = track(g.dataset.graph);
  const rk = kind === "chain" || (kind === "box" && boxOf(name)?.b.rack); if (!rk) for (const f of $$(".rkf", g)) { const r = f.getBoundingClientRect(); if (x > r.left && x < r.right && y > r.top && y < r.bottom) t = boxOf(f.dataset.box).b; }
  const kids = t.boxes.map((b) => $(`[data-box="${b.id}"]`, g)); let i = kids.findIndex((k) => { const r = k.getBoundingClientRect(); return x < r.left + r.width / 2; }); if (i < 0) i = kids.length; i = placeIn(t, i);
  return { t, i, el: g, kids, say: `${t.name}: ${between(t, i)}` };
}
const rootOf = (id) => all().find((t) => t.boxes.some((b) => b.id === id || b.boxes?.some((c) => c.id === id)));
const cutPop = (a) => { const [what, id, x, y] = a.split("~"), src = what === "cut" ? modOf(id) : boxOf(id).b, to = what === "cut" ? src.to[x] : src.knobs[x].to[y], dst = to && boxOf(to[0])?.b; return dst ? heading(`${what === "cut" ? src.name : src.knobs[x].n} → ${dst.knobs[to[1]].n}`) + btn("Disconnect", `cut:${what}:${id}:${x}:${y ?? ""}`, "main") : ""; };

// Pulling a cable from an LFO, an envelope or a rack's knob onto a knob.
let pull;
addEventListener("pointerdown", (e) => { S.shift = e.shiftKey; if (S.map && !e.button) { const k = e.target.closest?.('.graph .dv [data-set^="knob:"]'); if (k) { e.preventDefault(); e.stopImmediatePropagation(); DO.mapto(k.dataset.set); render(); } return; } const p = e.target.closest?.("[data-port]"); if (!p) return; e.preventDefault(); e.stopImmediatePropagation(); const r = p.getBoundingClientRect(), w = $("#win").getBoundingClientRect(); pull = { p: p.dataset.port, a: [r.left + r.width / 2 - w.left, r.top + r.height / 2 - w.top] }; }, true);
addEventListener("pointermove", (e) => { const o = e.target.closest?.("[data-over]")?.dataset.over; if (S.whole && !press && o !== S.over) { S.over = o; lightSends(); } if (!pull) return; const w = $("#win").getBoundingClientRect(), k = document.elementsFromPoint(e.clientX, e.clientY).map((x) => x.closest?.('.graph [data-set^="knob:"]')).find(Boolean); $$(".hitk").forEach((x) => x.classList.remove("hitk")); k?.classList.add("hitk"); pull.k = k?.dataset.set; $("#wires").innerHTML = `<path d="${drop(pull.a, [e.clientX - w.left, e.clientY - w.top])}" stroke-dasharray="4 4"/>`; });
addEventListener("pointerup", () => { if (!pull) return; const { p, k } = pull; pull = null; $("#wires").innerHTML = ""; if (k) { S.map = p.split(":"); DO.mapto(k, true); S.map = null; } render(); });
addEventListener("keydown", (e) => { const k = document.activeElement?.closest?.('.graph .dv [data-set^="knob:"]'); S.shift = e.shiftKey; if (S.map && k && e.key === "Enter" && !e.metaKey) { e.preventDefault(); DO.mapto(k.dataset.set); render(); } if ((e.metaKey || e.ctrlKey) && e.key === "g") { e.preventDefault(); DO.group(); render(); } if (e.key === "Escape" && S.map) { S.map = null; render(); } });

/** A shade at an edge of the graph with more behind it. */
function edges() { for (const c of $$(".canvas")) { const m = c.parentElement; m.classList.toggle("more-r", c.scrollLeft + c.clientWidth < c.scrollWidth - 6); m.classList.toggle("more-b", c.scrollTop + c.clientHeight < c.scrollHeight - 6); } }
addEventListener("scroll", (e) => { if (e.target.matches?.(".canvas")) edges(); }, true);

/** A list with more than fits says how many are out of sight. Pressed, it goes on. */
function more() { for (const l of $$("[data-more], .fx, .mfx, .ibody")) { l.querySelector(":scope > .morec")?.remove(); const end = l.getBoundingClientRect().bottom - 24, low = $$(".chip, .dev, .addto", l).filter((e) => { const r = e.getBoundingClientRect(); return r.top > end - 8 || (e.matches(".dev") && r.bottom > end + 32); }), n = low.length, c = low.filter((e) => !e.matches(".addto")).length; if (l.scrollHeight > l.clientHeight + 6 && n && l.clientHeight > 40) l.insertAdjacentHTML("beforeend", `<button type="button" class="morec" data-more-in tabindex="-1">${c ? `+${c} more` : "+ Add"}</button>`); } }
addEventListener("click", (e) => { const m = e.target.closest?.("[data-more-in]"); if (m) { const l = m.parentElement, col = l.closest(".cols .col"); if (l.clientHeight < 80 && col) { DO.sel(col.dataset.track); render("sel:" + col.dataset.track); return; } l.scrollTop += l.clientHeight - 40; more(); } });
addEventListener("scroll", (e) => { if (e.target.matches?.("[data-more], .fx, .mfx, .ibody")) more(); }, true);
