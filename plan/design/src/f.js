// F: the one we recommend. A's arrangement (browser, clips over the mixer, Master at the right), with one way to draw devices:
// the graph, low, in the panel below. The mixer comes up in that same panel under Song and Sound. Quiet as in E: a send that
// isn't used, and what's only sometimes needed, waits until you point at its track or reach it with the keyboard.
const quiet = (t) => "s stopb" + (t.playing < 0 ? " calm" : "");
const strip = (t) => `<section class="col${S.sel === t.id ? " sel" : ""}${t.letter || t.id === "drums" ? " ret" : ""}" data-track="${t.id}" style="${tint(t)}" aria-label="${esc(t.name)}">
<div class="ct">${nameOf(t)}${t.clips.length ? t.clips.map((_, r) => clip(t, r)).join("") : `<div class="rx"><span class="dim">${sendersTo(t.id).length} inputs</span>${chips(t, "y")}<span class="calm">${addTo(t)}</span></div>`}</div>
<div class="cb">${t.clips.length ? btn("Stop", `launch:${t.id}:${t.playing}`, quiet(t)) : `<span class="stopb"></span>`}${outOf(t)}${song.sends.length ? `<div class="sds">${sendsOf(t)}</div>` : ""}
<div class="lvb">${levelOf(t)}<div class="side">${pan(t)}${muteSolo(t)}</div></div></div></section>`;
const masterStrip = () => { const t = song.master; return `<section class="col${S.sel === "main" ? " sel" : ""}" data-track="main" style="${tint(t)}" aria-label="Master"><div class="ct mct">${nameOf(t)}<div class="mbody">${levelOf(t)}<div class="rx" data-more>${chips(t, "y")}<span class="calm">${addTo(t)}</span></div></div><span class="mread">${reading()}</span></div></section>`; };
const clipsView = () => `<div class="mix"><div class="cols" data-scroll="cols"><section class="col rowsc"><div class="ct"><span class="tn"></span>${song.rows.map((r, i) => `<button type="button" class="clip row" data-do="none" data-f="row:${i}" aria-label="Launch scene ${i + 1}">${r || i + 1}</button>`).join("")}${btn("+ Scene", "none", "s q")}</div><div class="cb">${btn("Stop all", "none", "s q stopb")}<span class="dim lab">Output</span>${song.sends.length ? `<span class="dim lab sl">Sends</span>` : ""}</div></section>${song.tracks.map(strip).join("")}<section class="col addc" data-newtrack>${btn("+ Track", "newtrack", "s q")}<span class="dim">or drop a sound</span></section></div>${masterStrip()}</div>`;
/** The mixer below: a row for each send, with its name and amounts. */
const mst = (t) => `<section class="st${S.sel === t.id ? " sel" : ""}" data-track="${t.id}" style="${tint(t)}" aria-label="${esc(t.name)}">${nameOf(t)}${outOf(t)}${song.sends.map(([id]) => `<span class="snd">${sendKnob(t, id)}<span class="dim">${t.sends[id] ? db(t.sends[id]).replace(" dB", "") : ""}</span></span>`).join("")}${pan(t)}<div class="lvb">${levelOf(t)}<div class="side">${muteSolo(t)}</div></div></section>`;
const mixer = () => `<div class="bm"><div class="names"><span></span><span class="dim">Output</span>${song.sends.map(([id]) => { const t = track(id); return `<button type="button" class="tn" style="${tint(t)}" data-do="go:${id}" data-f="go:${id}" data-tip="${esc(t.name)}|${sendersTo(id).length} inputs"><b class="lt">${t.letter}</b> <span>${esc(t.name)}</span></button>`; }).join("")}<span class="dim">Pan</span><span class="dim">Level</span></div><div class="mcols" data-scroll="mcols">${song.tracks.map(mst).join("")}</div>
<section class="st master${S.sel === "main" ? " sel" : ""}" data-track="main" style="${tint(song.master)}" aria-label="Master">${nameOf(song.master)}<div class="mbody">${levelOf(song.master)}<div class="rx" data-more>${chips(song.master, "y")}<span class="calm">${addTo(song.master)}</span></div></div><span class="mread">${reading()}</span></section></div>`;
const isLow = () => !!S.lo[S.view], what = () => S.view === "sound" ? "mixer" : S.view === "clips" ? "track" : S.what;
/** The panel below: the chosen track, or the mixer. Pressing the one that's open shuts it. */
const below = (t) => {
  const open = isLow(), w = what(), tog = (k, n, st = "") => `<button type="button" data-do="fopen:${k}" data-f="fopen:${k}" style="${st}" aria-pressed="${open && w === k}" aria-label="${esc(n)}, ${open && w === k ? "hide" : "show"}">${esc(n)}</button>`;
  const togs = `<span class="ch ftog" role="group" aria-label="Below">${S.view === "sound" ? "" : tog("track", t.name, tint(t))}${S.view !== "clips" ? tog("mixer", "Mixer") : small() ? `<button type="button" data-do="fclips" data-f="fclips" aria-pressed="${!open}">Mixer</button>` : ""}</span>`, end = btn(open ? "Hide" : "Show", "fopen:" + w, "s q");
  const tabs = open && w === "track" ? editorHead(t).replace(/^<span class="who-is".*?<\/span>/, "") : "", bar = `<div class="gtools">${togs}${tabs}<span class="sp"></span>${end}</div>`;
  const graphed = S.tab === "Sound" || (!t.clips.length && S.tab !== "Automation");
  return `<section class="low${open ? "" : " shut"} is-${w}" aria-label="${w === "mixer" ? "Mixer" : esc(t.name)}">${!open ? bar : w === "mixer" ? bar + mixer() : graphed ? gmain({ t, both: false, extra: "" }).replace(/<b class="who-is".*?<\/b>/, () => togs + tabs).replace(/<\/div><div class="canvas"/, () => `${end}</div><div class="canvas"`) : bar + editor(t)}</section>`;
};
const LAYOUT = {
  name: "F", graph: true,
  first() { S.lo = { clips: !small(), song: false, sound: false }; S.what = "track"; S.browser = !small(); S.agents = S.agents2 = S.pins = false; S.z = 1; Object.defineProperty(S, "drawer", { configurable: true, get: isLow, set() {} }); },
  onSize() { const agents = S.agents; LAYOUT.first(); S.agents = small() && agents; },
  low: () => S.view !== "sound",
  /** A name opens its track below. The same name again, or Escape, shuts it. */
  onSel(id, open) { if (S.view === "sound") { S.whole = false; S.pick = []; return; } const same = S.was === id && isLow() && what() === "track"; S.was = id; S.what = "track"; S.pick = []; S.lo[S.view] = !!open || !same; },
  onAdd() { if (small()) S.agents = S.agents2 = false; },
  esc() { const key = S.view === "sound" ? "agents2" : "agents"; if (S[key]) { S[key] = false; return true; } if (isLow()) { S.lo[S.view] = false; S.focus = what() === "track" ? "sel:" + S.sel : "fopen:mixer"; return true; } if (S.pins) { S.pins = false; return true; } },
  room: () => (small() ? 1080 : 1440) - (S.browser ? (small() ? 206 : 256) : 0) - ((S.view === "sound" ? S.agents2 : S.agents) ? 236 : 0) - 14,
  /** What's chosen stays in sight, in the song, the clips and the mixer. */
  after() { const key = [S.sel, S.view, S.size, isLow(), S.what].join(); if (S.seen === key) return; S.seen = key; if (!isLow()) return; for (const q of [".cols", ".song", ".mcols"]) $(`${q} [data-track="${S.sel}"]`)?.scrollIntoView({ block: "nearest", inline: "nearest" }); for (const [q, step] of [[".cols", 86], [".mcols", 76]]) { const l = $(q); if (l) l.scrollLeft = Math.ceil(l.scrollLeft / step) * step; } const l = $(".song"); if (l) l.scrollTop = Math.ceil(l.scrollTop / 49) * 49; },
  window() {
    const t = selected(), snd = S.view === "sound", ag = snd ? S.agents2 : S.agents, off = song.macros.filter((m) => m.off).length; if (S.kindWas !== S.kind + S.size) { S.kindWas = S.kind + S.size; if (small()) S.browser = S.kind === "empty"; } if (S.was === undefined) S.was = S.sel;
    const press = (h, on) => h.replace("<button", `<button aria-pressed="${!!on}"`);
    return topbar({ end: `<span class="ics pan2">${press(ibtn("macros", "Pinned knobs", "pins", off ? `Automation off: ${off}` : "", "", song.macros.length || ""), S.pins).replace("</button>", `<span class="pw">Pinned</span></button>`)}${press(ibtn("browser", "Browser", "browser", "Sounds, effects and folders"), S.browser).replace("</button>", `<span class="bw">Browser</span></button>`)}${press(ibtn("agents", "Agents", "agents", "Upcoming changes and history", "", song.waiting.length || ""), ag)}</span>` }) + `
${S.pins ? pinned("mrowtop") || `<div class="mrowtop"><span class="dim">Nothing pinned. Right-click a rack’s knob to pin it.</span><span class="mend">${btn("+ Macro", "none", "s")}</span></div>` : ""}
<div class="mid">${S.browser ? browser() : ""}<main><div class="centre"><div class="work">${snd || !song.waiting.length || (small() && isLow()) ? "" : next8()}${S.view === "song" ? songView({ master: !(isLow() && what() === "mixer") }) : snd ? graphView() : clipsView()}</div>${ag ? agentsPanel() : ""}</div>${below(t)}</main></div>`;
  },
};
/** In Clips at the small size the mixer half of the strips and the panel share one place. */
DO.fclips = () => (S.lo.clips = false);
DO.pins = () => (S.pins = !S.pins);
DO.fopen = (k) => { const on = isLow() && what() === k; if (S.view === "song") S.what = k; S.lo[S.view] = !on; if (k === "track") S.was = S.sel; };
