// C: nothing opens at the bottom. Every track opens where it stands: as a wider column in Clips, a taller row in Song, and in
// Sound with its whole graph. Master stands at the right in Clips and Song, and is the last row in Sound.
const col = (t) => { const on = S.sel === t.id; return `<section class="col${on ? " sel" : ""}" data-track="${t.id}" style="${tint(t)}" aria-label="${esc(t.name)}">${nameOf(t)}${t.clips.length ? `<div class="cl">${t.clips.map((_, r) => clip(t, r)).join("")}${btn("Stop", `launch:${t.id}:${t.playing}`, "s")}</div>` : `<div class="cl gets"><span class="dim">${sendersTo(t.id).length} inputs</span>${sendersTo(t.id).slice(0, 5).map((f) => `<span class="tn" style="${tint(f)}"><span>${esc(f.name)}</span></span>`).join("")}</div>`}
<div class="fx" data-scroll="fx${t.id}">${on ? devices(t, "y") : chips(t, "y") + addTo(t)}</div>${song.sends.length ? `<div class="sds">${sendsOf(t)}</div>` : ""}<div class="ft">${pan(t)}${levelOf(t, "h")}<span class="bts">${muteSolo(t)}${outOf(t)}</span></div></section>`; };
const masterCol = () => { const t = song.master, on = S.sel === "main"; return `<section class="col mast${on ? " sel" : ""}" data-track="main" style="${tint(t)}" aria-label="Master">${nameOf(t)}<div class="fx" data-scroll="fxmain">${on ? devices(t, "y") : chips(t, "y") + addTo(t)}</div><div class="lvb">${levelOf(t)}<div class="side">${reading()}<span class="dim rd">${db(t.level)}</span></div></div></section>`; };
/** Sound: every track in a row. The chosen one is open, with its graph. */
const inRows = () => { const row = (t) => { const on = S.sel === t.id && !S.shut; return `<div class="grow1${on ? " open" : ""}">${soundRow(t)}${on ? gmain({ t, both: false }) : ""}</div>`; }; return `<div class="cs"><div class="ctop">${choices(["Track", "Whole song"], S.whole ? "Whole song" : "Track", "show", "Show")}${S.whole ? `<span class="dim">Thick: output. Thin: sends.</span>` : ""}</div>${S.whole ? `<div class="canvas" data-scroll="canvas">${songGraph()}</div>` : `<div class="sound" data-scroll="sound">${song.tracks.map(row).join("")}<div class="urow newt" data-newtrack>${btn("+ Track", "newtrack", "s")}<span class="dim">or drop a sound</span></div></div><div class="umaster${S.sel === "main" && !S.shut ? " open" : ""}">${row(song.master)}</div>`}</div>`; };
const LAYOUT = {
  name: "C", graph: true,
  onSize() { S.agents = false; },
  /** A name opens its track where it is, and closes it again. */
  onSel(id, open) { if (S.view === "sound") { S.shut = S.was === id && !S.shut && !open; S.was = id; S.pick = []; S.goto = id; return; } const was = S.unfold[id]; S.unfold = id === "main" || (was && !open) ? {} : { [id]: true }; },
  onInto(id) { S.shut = false; S.was = id; S.goto = id; },
  room: () => (small() ? 1080 : 1440) - (S.browser ? (small() ? 206 : 256) : 0) - 14,
  /** In Song: its notes and its devices, under the track. */
  inPlace: (t) => `${t.clips.length ? `<div class="srow sub tallr" style="${tint(t)}"><div class="shead"><span>Notes</span></div><div class="slane">${roll(t)}</div></div>` : ""}<div class="srow sub devr" data-track="${t.id}" style="${tint(t)}"><div class="shead"><span>Sound</span></div><div class="slane">${devices(t)}</div></div>`,
  pops: { log: () => agentsPanel() },
  window() {
    const snd = S.view === "sound"; if (snd && S.was === undefined) { S.was = S.sel; S.goto = S.sel; }
    return topbar({ end: `<span class="ics pan2">${ibtn("browser", "Browser", "browser", "Sounds, effects and folders").replace("<button", `<button aria-pressed="${S.browser}"`)}${ibtn("agents", "Agents", "pop:log", "Upcoming changes and history", "", song.waiting.length || "")}</span>` }) + `<div class="mid">${S.browser ? browser() : ""}<main>${snd ? inRows() : `${next8()}
${S.view === "song" ? songView({ master: false, inPlace: LAYOUT.inPlace }) : `<div class="cols" data-scroll="cols"><section class="col rowsc"><span class="tn"></span><div class="cl">${song.rows.map((r, i) => `<button type="button" class="clip row" data-do="none" data-f="row:${i}" aria-label="Launch scene ${i + 1}">${r || i + 1}</button>`).join("")}${btn("Stop all", "none", "s")}</div>${btn("+ Scene", "none", "s q")}</section>${song.tracks.map(col).join("")}<section class="col addc" data-newtrack>${btn("+ Track", "newtrack", "s")}<span class="dim">or drop a sound</span></section></div>`}${sendKey()}`}</main>${snd ? "" : masterCol()}</div>${pinned("foot")}`;
  },
};
