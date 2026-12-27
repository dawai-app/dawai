// A: arranged most like Ableton. Browser at the left, macros in one row, the chosen track's boxes along the bottom, and
// Master always at the right of the mixer with its effects in sight.
const rowsShown = () => 6;
const strip = (t) => `<section class="col${S.sel === t.id ? " sel" : ""}${t.letter || t.id === "drums" ? " ret" : ""}" data-track="${t.id}" style="${tint(t)}" aria-label="${esc(t.name)}">
<div class="ct">${nameOf(t)}${t.clips.length ? Array.from({ length: rowsShown() }, (_, r) => clip(t, r)).join("") : `<div class="rx">${t.id === "main" ? "" : `<span class="dim">From ${sendersTo(t.id).length} tracks</span>`}${chips(t, "y")}</div>`}</div>
<div class="cb">${t.clips.length ? btn("Stop", `launch:${t.id}:${t.playing}`, "s stopb") : `<span class="stopb"></span>`}${outOf(t)}${t.id === "main" ? `<span class="mread"><b>${S.kind === "busy" ? "−9.4" : "−21"}</b> <span class="dim">LUFS</span></span>` : song.sends.length ? `<div class="sds">${sendsOf(t)}</div>` : ""}
<div class="lvb">${levelOf(t)}<div class="side">${t.id === "main" ? btn("Loudness", "sel:main", "s") + btn("Export…", "pop:export", "s") : pan(t) + muteSolo(t)}<span class="dim rd">${db(t.level)}</span></div></div></div></section>`;
const LAYOUT = {
  name: "A",
  onSize() { S.drawer = !small(); },
  onSel(id, open) { if (open) S.drawer = true; },
  window() {
    const t = selected(), many = song.macros.length;
    return topbar({ end: `<span class="ics pan2">${ibtn("browser", "Browser", "browser", "Sounds, effects, chains and your folders", "", "").replace("<button", `<button aria-pressed="${S.browser}"`)}${ibtn("agents", "Agents", "agents", "What’s about to land, and what’s happened").replace("<button", `<button aria-pressed="${S.agents}"`)}</span>` }) + `
<div class="mrowtop" role="group" aria-label="Macros">${song.macros.map((m, i) => macroKnob(m, i)).join("") || `<span class="dim">No macros yet. One macro can move many knobs at once.</span>`}<span class="mend">${many ? btn(`All ${many}`, "pop:macros", "s", "All macros|Shows every macro at once.") : ""}${btn("+ Macro", "none", "s")}</span></div>
<div class="mid">${S.browser ? browser() : ""}<main>
<div class="centre"><div class="work">${next8()}${S.view === "song" ? songView() : S.view === "sound" ? soundView() : `<div class="mix"><div class="cols" data-scroll="cols"><section class="col rowsc"><div class="ct"><span class="tn"></span>${song.rows.map((r, i) => `<button type="button" class="clip row" data-do="none" data-f="row:${i}" aria-label="Launch row ${i + 1}">${r || i + 1}</button>`).join("")}</div><div class="cb">${btn("Stop all", "none", "s stopb")}<span class="dim lab">Goes to</span>${song.sends.length ? `<span class="dim lab sl">Sends</span>` : ""}</div></section>${song.tracks.map(strip).join("")}<section class="col addc" data-newtrack>${btn("+ Track", "newtrack", "s")}<span class="dim">or drop a sound here</span></section></div>${strip(song.master)}</div>`}</div>${S.agents ? agentsPanel() : ""}</div>
<section class="panel" aria-label="${esc(t.name)}"><div class="ph2">${editorHead(t)}<span class="sp"></span>${S.drawer ? "" : chips(t, "x", "inhead")}<span class="sp"></span>${btn(S.drawer ? "Fold" : "Open", "drawer", "s q")}</div>${S.drawer ? editor(t) : ""}</section></main></div>`;
  },
};
