// D: one list of tracks, always in the same place at the left with levels and sends. What stands beside it changes: the song,
// or the clips, side by side in rows. The chosen track's graph is always open below, and has all the room in Sound.
const head = (t) => `<div class="hd">${nameOf(t)}${levelOf(t, "h")}${t.id === "main" ? reading() : `<span class="mss">${muteSolo(t)}</span><span class="sds">${sendsOf(t, false)}</span>`}</div>`;
const cells = (t) => t.clips.length ? `<div class="cells">${t.clips.map((_, r) => clip(t, r)).join("")}${btn("Stop", `launch:${t.id}:${t.playing}`, "s")}</div>` : `<div class="cells2"><span class="dim">${sendersTo(t.id).length} inputs</span>${chips(t)}</div>`;
const lanes = (t, i) => `<div class="slane">${t.clips.length ? lane(t, i) : `<div class="cells2"><span class="dim">${sendersTo(t.id).length} inputs</span>${chips(t)}</div>`}${t.waits ? `<i class="soon" style="left:${(t.name === "Chords" ? 27 : 24) / BARS * 100}%">${mark(t.name === "Chords" ? "moss" : "pico")}</i>` : ""}</div>`;
const ruler = () => S.view === "song" ? `<div class="slane rul">${song.sections.map(([n, a, b]) => `<span class="sec" style="left:${((a - 1) / BARS) * 100}%;width:calc(${((b - a) / BARS) * 100}% - 2px)">${n}</span>`).join("")}${Array.from({ length: 9 }, (_, i) => `<span class="num" style="left:${(i * 8 / BARS) * 100}%">${i * 8 + 1}</span>`).join("")}</div>` : `<div class="cells rh">${song.rows.map((r, i) => `<button type="button" class="clip row" data-do="none" data-f="row:${i}" aria-label="Launch scene ${i + 1}">${r || i + 1}</button>`).join("")}${btn("Stop all", "none", "s")}</div>`;
const tracksOf = (snd) => `<div class="list" data-scroll="list"><div class="drow top1"><div class="hd"><span class="dim">Tracks</span><span class="sp"></span>${snd ? "" : `${S.view === "song" ? btn("Grid: 1 bar", "none", "s") : btn("+ Scene", "none", "s")}${song.sends.length ? `<span class="sds">${song.sends.map(([id]) => `<button type="button" class="sd" data-do="go:${id}" data-f="go:${id}" aria-label="${esc(track(id).name)}" data-tip="${esc(track(id).name)}|${sendersTo(id).length} inputs">${letter(id)}</button>`).join("")}</span>` : ""}`}</div>${snd ? "" : ruler()}</div>
${song.tracks.map((t, i) => `<div class="drow${S.sel === t.id ? " sel" : ""}" data-track="${t.id}" style="${tint(t)}">${head(t)}${snd ? "" : S.view === "song" ? lanes(t, i) : cells(t)}</div>`).join("")}<div class="drow" data-newtrack><div class="hd">${btn("+ Track", "newtrack", "s")}<span class="dim">or drop a sound</span></div></div>${S.view === "song" ? `<i class="ph" data-ph></i>` : ""}</div>
<div class="drow dmas${S.sel === "main" ? " sel" : ""}" data-track="main" style="${tint(song.master)}">${head(song.master)}${snd ? "" : `<div class="cells2">${chips(song.master)}${addTo(song.master)}</div>`}</div>`;
const LAYOUT = {
  name: "D", graph: true,
  first() { S.side = "browser"; S.z = 1; S.low = "sound"; }, low: () => S.view !== "sound",
  /** The chosen track's row is always in sight. */
  after() { const row = $(`.list [data-track="${S.sel}"]`); if (row && S.seen !== S.sel + S.view + S.size) { S.seen = S.sel + S.view + S.size; row.scrollIntoView({ block: "nearest" }); } },
  onSel() { S.whole = false; S.pick = []; S.low = "sound"; S.shutD = false; }, onAdd() { S.side = "browser"; },
  room: () => (small() ? 1080 - 206 : 1440 - 256) - 14,
  window() {
    const t = selected(), snd = S.view === "sound", tabs = snd ? "" : editorHead(t), other = !snd && S.tab !== "Sound" && !(t.id === "main" && S.tab !== "Automation") && (t.clips.length || S.tab === "Automation");
    const bar = `<div class="gtools dtab">${tabs}<span class="sp"></span>${btn(S.shutD ? "Show" : "Hide", "shutd", "s q")}</div>`;
    const below = snd ? gmain() : `<section class="dlow${S.shutD ? " shut" : ""}" aria-label="${esc(t.name)}">${S.shutD ? bar : other ? bar + editor(t) : gmain({ both: false, extra: `${tabs.replace(/^<span class="who-is".*?<\/span>/, "")}${btn("Hide", "shutd", "s q")}` })}</section>`;
    return topbar({ end: `<span class="ics pan2">${[["browser", "Browser", "Sounds, effects and folders"], ["agents", "Agents", "Upcoming changes and history"]].map(([k, n, p]) => ibtn(k, n, "side:" + k, p).replace("<button", `<button aria-pressed="${S.side === k}"`)).join("")}</span>` }) + `<div class="mid"><main>${snd && S.whole ? "" : `<div class="tracks">${tracksOf(snd)}</div>`}${below}</main>${S.side === "browser" ? browser() : S.side === "agents" ? agentsPanel() : ""}</div>${pinned("foot")}`;
  },
};
DO.shutd = () => (S.shutD = !S.shutD);
