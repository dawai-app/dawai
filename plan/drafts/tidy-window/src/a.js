// A: arranged most like Ableton. Browser at the left, macros in one row, the chosen track's boxes along the bottom, and
// Master always at the right of the mixer with its effects in sight.
const rowsShown = () => 6;
const masterStrip = () => { const t = song.master; return `<section class="col${S.sel === "main" ? " sel" : ""}" data-track="main" style="${tint(t)}" aria-label="Master"><div class="ct mct">${nameOf(t)}<div class="mbody">${levelOf(t)}<div class="rx" data-more>${chips(t, "y")}${addTo(t)}</div></div><span class="mread">${reading()}</span></div></section>`; };
const strip = (t) => `<section class="col${S.sel === t.id ? " sel" : ""}${t.letter || t.id === "drums" ? " ret" : ""}" data-track="${t.id}" style="${tint(t)}" aria-label="${esc(t.name)}">
<div class="ct">${nameOf(t)}${t.clips.length ? Array.from({ length: rowsShown() }, (_, r) => clip(t, r)).join("") : `<div class="rx">${t.id === "main" ? "" : `<span class="dim">${sendersTo(t.id).length} inputs</span>`}${chips(t, "y")}${addTo(t)}</div>`}</div>
<div class="cb">${t.clips.length ? btn("Stop", `launch:${t.id}:${t.playing}`, "s stopb") : t.id === "main" ? "" : `<span class="stopb"></span>`}${outOf(t)}${t.id === "main" ? `<span class="mread">${reading()}</span>` : song.sends.length ? `<div class="sds">${sendsOf(t)}</div>` : ""}
<div class="lvb">${levelOf(t)}<div class="side">${t.id === "main" ? "" : pan(t) + muteSolo(t)}<span class="dim rd">${db(t.level)}</span></div></div></div></section>`;
const LAYOUT = {
  name: "A", graph: true,
  onSize() { S.drawer = !small(); },
  onSel() { S.drawer = true; },
  window() {
    const t = selected(), graphs = S.view === "sound", ag = graphs ? S.agents2 : S.agents;
    return topbar({ end: `<span class="ics pan2">${ibtn("browser", "Browser", "browser", "Sounds, effects and folders", "", "").replace("<button", `<button aria-pressed="${S.browser}"`)}${ibtn("agents", "Agents", "agents", "Upcoming changes and history").replace("<button", `<button aria-pressed="${!!ag}"`)}</span>` }) + `
${song.macros.length ? `<div class="mrowtop" role="group" aria-label="Pinned knobs"><span class="dim">Pinned</span>${song.macros.map((m, i) => macroKnob(m, i)).join("")}<span class="mend">${btn("+ Macro", "none", "s", "Add a macro|One knob for several tracks.")}</span></div>` : ""}
<div class="mid">${S.browser ? browser() : ""}<main>
<div class="centre"><div class="work">${graphs ? "" : next8()}${S.view === "song" ? songView() : graphs ? graphView() : `<div class="mix"><div class="cols" data-scroll="cols"><section class="col rowsc"><div class="ct"><span class="tn"></span>${song.rows.map((r, i) => `<button type="button" class="clip row" data-do="none" data-f="row:${i}" aria-label="Launch scene ${i + 1}">${r || i + 1}</button>`).join("")}${btn("+ Scene", "none", "s")}</div><div class="cb">${btn("Stop all", "none", "s stopb")}<span class="dim lab">Output</span>${song.sends.length ? `<span class="dim lab sl">Sends</span>` : ""}</div></section>${song.tracks.map(strip).join("")}<section class="col addc" data-newtrack>${btn("+ Track", "newtrack", "s")}<span class="dim">or drop a sound</span></section></div>${masterStrip()}</div>`}${graphs ? "" : sendKey()}</div>${ag ? agentsPanel() : ""}</div>
${graphs ? "" : `<section class="panel" aria-label="${esc(t.name)}"><div class="ph2">${editorHead(t)}<span class="sp"></span>${S.drawer ? "" : chips(t, "x", "inhead")}<span class="sp"></span>${btn(S.drawer ? "Hide" : "Show", "drawer", "s q")}</div>${S.drawer ? editor(t) : ""}</section>`}</main></div>`;
  },
};
