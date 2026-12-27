
// ——— the bar along the bottom ———
S.many = []; let hand = null, starts = {};
const targetsNow = () => { if (!S.map) return []; const [k, id] = S.map; if (k === "mod") return $$('.graph .dv [data-set^="knob:"]').filter((e) => e.dataset.set.split(":")[1] !== id); if (k === "rk") return $$('.graph .dv [data-set^="knob:"]').filter((e) => boxOf(id).b.boxes.some((x) => x.id === e.dataset.set.split(":")[1])); if (k === "side") return $$(":is(.rail2, .cols, .song) .tn").filter((e) => { const t = track(e.closest("[data-track]")?.dataset.track); return t && !t.letter && t.id !== "main" && t !== rootOf(id); }); const { t, i } = boxOf(id), after = t.boxes.slice(i + 1).map((b) => b.id); return [...$$(".graph .gn[data-box]").filter((e) => after.includes(e.dataset.box)), ...(t.rack ? [] : $$(".graph .gn.end"))]; };
const nameTo = (e) => { if (!e) return ""; if (e.matches(".tn")) return track(e.closest("[data-track]").dataset.track).name; if (e.matches(".end")) return "Level"; if (e.dataset.box) return boxOf(e.dataset.box).b.name; const [, id, i] = e.dataset.set.split(":"), b = boxOf(id)?.b ?? modOf(id); return `${b.knobs[i].n} on ${b.name}`; };
const mapped = (e) => { const [k, id, i] = S.map; if (!e?.dataset.set) return false; const [, a, b] = e.dataset.set.split(":"); return ((k === "mod" ? modOf(id) : boxOf(id).b.knobs[i]).to ?? []).some(([x, y]) => x === a && y === +b); };
const begins = () => ({ mod: "Map ", rk: "Map ", out: "Output of ", send: "Send from ", side: "Sidechain of " })[S.map[0]];
const fromName = () => (["out", "send", "side"].includes(S.map[0]) ? boxOf(S.map[1]).b.name : mapName());
const asks = () => ({ mod: "click a knob", rk: "click a knob", out: "click a device or Level", send: "click a device or Level", side: "click a track" })[S.map[0]];
const kinds = () => { const k = sort(S.many[0]); return `${S.many.length} ${S.many.every((x) => x.startsWith("macro:")) ? "macros" : k + "s"}`; };
/** What the bar says. Picking comes first, then what's pointed at, then what's chosen. */
function foot(el) {
  const f = $(".foot"); if (!f) return; let say = "", more = "";
  const to = S.map && el?.closest(".to");
  f.classList.toggle("ask", !!S.map);
  if (S.map) { say = to ? mapped(to) ? `<b>Disconnect ${esc(fromName())} from ${esc(nameTo(to))}</b>` : `<b>${S.map[0] === "side" ? `${esc(fromName())} sidechain: ${esc(nameTo(to))}` : `${S.map[0] === "send" ? "Send: " : ""}${esc(fromName())} → ${esc(nameTo(to))}`}</b>` : `<b>${begins()}${esc(fromName())}</b>: ${asks()}. ⇧-click for several.`; more = btn(S.done1 ? "Done" : "Cancel", "mapdone", "s", "") + ""; if (["out", "side"].includes(S.map[0]) && !to) say = say.replace(" ⇧-click for several.", ""); }
  else if (S.many.length > 1 && (!el || S.many.includes(el.dataset?.set) || el.closest(".foot"))) { const all1 = S.many.every((x) => x.startsWith("macro:")); say = `<b>${kinds()} selected</b>`; more = (all1 ? btn("Remove", "manygone", "s") : "") + btn("Deselect", "manyoff", "s"); }
  else if (el) { const [h, p = ""] = (el.dataset.tip ?? "").split("|"), v = el.dataset.set ? setting(el.dataset.set).say() : "", m = el.closest("[data-macro]"), x = m && song.macros[m.dataset.macro]; const head = h || el.getAttribute("aria-label") || ""; say = head ? `<b>${esc(head)}</b>${v ? `<span>${v}</span>` : ""}${x ? `<i>Mapped: ${esc(x.moves)}${x.off ? ". Automation off" : ""}</i>` : p ? `<i>${esc(p)}</i>` : ""}` : ""; }
  const html = more + `<p role="status">${say}</p>`; if (f.said !== html) { f.said = html; f.innerHTML = html; }
}
tipFor = (el) => foot(el);
addEventListener("pointerover", (e) => { if (!press) foot(e.target.closest?.(S.map ? ".to" : "[data-tip], [data-set]") ?? (e.target.closest?.(".foot") ? $(".foot") : null)); });
addEventListener("focusin", (e) => { if (e.target.matches?.(":focus-visible")) foot(e.target.closest(S.map ? ".to" : "[data-tip], [data-set]")); });

// ——— picking where something goes: one way for an LFO, an envelope, a macro, an output and a send ———
Object.assign(DO, {
  pickout(k, id) { const t = rootOf(id); S.open = null; S.pick = []; S.map = [k, id]; S.done1 = false; if (S.sel !== t.id) S.sel = t.id; },
  mapdone() { S.map = null; S.done1 = false; hand = null; $("#wires").innerHTML = ""; },
  manyoff() { S.many = []; }, manygone() { const n = S.many.length, ix = S.many.map((x) => +x.split(":")[1]); keepPast(); song.macros = song.macros.filter((_, i) => !ix.includes(i)); S.many = []; S.macro = -1; S.open = null; notice(`${n} macros removed`); },
});
function pickNow(e, keep) {
  const [k, id] = S.map;
  if (k === "mod" || k === "rk") DO.mapto(e.dataset.set); else if (k === "side") { const b = boxOf(id).b; keepPast(); b.side = e.closest("[data-track]").dataset.track; notice(`${b.name} sidechain: ${nameTo(e)}`); } else { const b = boxOf(id).b, to = e.matches(".end") ? "level" : e.dataset.box; keepPast(); if (k === "out") b.goes = to; else b.also = [...new Set([...(b.also ?? []), to])]; notice(`${b.name} → ${nameTo(e)}`); }
  if (keep && k !== "out" && k !== "side") S.done1 = true; else DO.mapdone(); render();
}
const inBar = (e) => e.target.closest?.(S.map[0] === "side" ? ".foot, .zm, #strip" : ".foot, .rail2, .zm, #strip");
addEventListener("pointerdown", (e) => { if (!S.map || e.button || inBar(e)) return; e.preventDefault(); e.stopImmediatePropagation(); }, true);
addEventListener("click", (e) => { if (!S.map || inBar(e)) return; e.preventDefault(); e.stopImmediatePropagation(); const to = e.target.closest?.(".to"); if (to) pickNow(to, e.shiftKey); }, true);
addEventListener("pointermove", (e) => { hand = [e.clientX, e.clientY]; cable(); });
function cable(at) {
  if (!S.map) return; const w = $("#win").getBoundingClientRect(), src = $(".from"); if (!src) return; const r = src.getBoundingClientRect(), k = S.map[0], t = at?.getBoundingClientRect(), p = t ? [t.left + (k === "mod" || k === "rk" ? t.width / 2 : 0), t.top + 14] : hand; if (!p) return;
  const a = k === "mod" ? [r.left + r.width / 2, r.top] : k === "rk" ? [r.left + r.width / 2, r.bottom] : k === "side" ? [r.left, r.top + 30] : [r.right, r.top + 14], q = (x) => [x[0] - w.left, x[1] - w.top]; $("#wires").innerHTML = `<path class="hand" d="${(k === "mod" || k === "rk" ? drop : bend)(q(a), q(p))}"/>`;
}
addEventListener("focusin", (e) => { const t = S.map && e.target.closest?.(".to"); if (t && e.target.matches(":focus-visible")) cable(t); });
/** Marks what can be picked, and what's chosen, each time the window is drawn. */
const wasAfter = LAYOUT.after, wasWindow = LAYOUT.window;
LAYOUT.window = () => wasWindow() + `<footer class="foot" aria-label="About what you point at"></footer>`;
LAYOUT.after = () => {
  wasAfter(); const win = $("#win"); win.classList.toggle("picking", !!S.map); win.classList.toggle("kn1", ["mod", "rk"].includes(S.map?.[0]));
  if (S.map) { const [k, id, i] = S.map; (k === "rk" ? $(`.rkf [data-set="knob:${id}:${i}"]`) : $(`.graph [data-${k === "mod" ? "modbox" : "box"}="${id}"]`))?.classList.add("from"); for (const e of targetsNow()) { e.classList.add("to"); if (!e.dataset.set && !e.matches(".tn")) { e.tabIndex = 0; e.setAttribute("role", "button"); e.setAttribute("aria-label", nameTo(e)); } } cable(); }
  S.many = S.many.filter((x) => $(`[data-set="${x}"]`)); for (const x of S.many) $$(`:is(.kn, .fd, .pan)[data-set="${x}"]`).forEach((e) => { e.classList.add("many"); e.setAttribute("aria-selected", "true"); }); foot();
};
addEventListener("keydown", (e) => {
  if (S.map) { const l = targetsNow(), n = l.indexOf(document.activeElement); if (e.key === "Escape") { DO.mapdone(); render(); } else if (e.key === "Tab" || e.key.startsWith("Arrow")) { const back = e.shiftKey || e.key === "ArrowLeft" || e.key === "ArrowUp"; l[(n + (back ? -1 : 1) + l.length) % l.length]?.focus(); l.forEach((x) => x.classList.toggle("at", x === document.activeElement)); foot(document.activeElement); cable(document.activeElement); } else if (e.key === "Enter" && n >= 0) pickNow(l[n], e.shiftKey); else return; e.preventDefault(); e.stopImmediatePropagation(); return; }
  if (!S.many.length || S.open) return;
  if (e.key === "Escape") { S.many = []; render(); e.preventDefault(); e.stopImmediatePropagation(); }
}, true);

// ——— several at once: ⇧-click adds or takes away. Only of one kind: levels, pans, sends, or knobs ———
let down = null; const MANY = ".kn[data-set], .fd[data-set], .pan[data-set]", sort = (x) => (/^(macro|knob):/.test(x) ? "knob" : x.split(":")[0]);
addEventListener("pointerdown", (e) => { const s = e.target.closest?.(MANY); if (e.button || S.map || s?.dataset.set === "volume") return (down = null); down = s && e.shiftKey ? { s: s.dataset.set, x: e.clientX, y: e.clientY } : null; if (s && !e.shiftKey && !S.many.includes(s.dataset.set) && S.many.length) { S.many = []; $$(".many").forEach((x) => x.classList.remove("many")); } else if (!s && S.many.length && !e.target.closest(".foot, #pop")) { S.many = []; $$(".many").forEach((x) => x.classList.remove("many")); foot(); } starts = Object.fromEntries(S.many.map((x) => [x, setting(x).get()])); }, true);
addEventListener("pointerup", (e) => { if (!down || Math.hypot(e.clientX - down.x, e.clientY - down.y) > 4) return (down = null); S.many = S.many.includes(down.s) ? S.many.filter((x) => x !== down.s) : [...S.many.filter((x) => sort(x) === sort(down.s)), down.s]; down = null; press = null; render(); });
const turn1 = turn;
turn = (el, v) => { const at = el.dataset.set; if (S.many.includes(at)) { const by = v - (press ? starts[at] ?? v : setting(at).get()); const off = (x) => /^(level|send):/.test(x) && !(press ? starts[x] : setting(x).get()); if (!off(at)) for (const o of S.many) if (o !== at && !off(o)) { const e = $(`:is(.kn, .fd, .pan)[data-set="${o}"]`); if (e) turn1(e, (press ? starts[o] : setting(o).get()) + by); } } turn1(el, v); };
