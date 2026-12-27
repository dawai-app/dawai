// C: nothing opens at the bottom. Every track shows its whole sound where it stands, and the chosen one opens there. Master
// stands at the right in all three views. Macros are a row at the foot, eight at a time, as on a controller.
const col = (t) => { const on = S.sel === t.id; return `<section class="col${on ? " sel" : ""}" data-track="${t.id}" style="${tint(t)}" aria-label="${esc(t.name)}">${nameOf(t)}${t.clips.length ? `<div class="cl">${t.clips.map((_, r) => clip(t, r)).join("")}${btn("Stop", `launch:${t.id}:${t.playing}`, "s")}</div>` : `<div class="cl gets"><span class="dim">From ${sendersTo(t.id).length} tracks</span>${sendersTo(t.id).slice(0, 5).map((f) => `<span class="tn" style="${tint(f)}"><span>${esc(f.name)}</span></span>`).join("")}</div>`}
<div class="fx" data-scroll="fx${t.id}">${on ? devices(t, "y") : chips(t, "y") + addTo(t)}</div>${song.sends.length ? `<div class="sds">${sendsOf(t)}</div>` : ""}<div class="ft">${pan(t)}${levelOf(t, "h")}<span class="bts">${muteSolo(t)}${outOf(t)}</span></div></section>`; };
const masterCol = () => { const t = song.master, on = S.sel === "main"; return `<section class="col mast${on ? " sel" : ""}" data-track="main" style="${tint(t)}" aria-label="Master">${nameOf(t)}<div class="fx" data-scroll="fxmain">${on ? devices(t, "y") : chips(t, "y") + addTo(t)}</div><div class="lvb">${levelOf(t)}<div class="side">${reading()}<span class="dim rd">${db(t.level)}</span></div></div></section>`; };
const LAYOUT = {
  name: "C",
  onSize() { S.agents = false; },
  /** A name opens its track where it is, and closes it again. Master opens in its own place at the right. */
  onSel(id, open) { const was = S.unfold[id]; S.unfold = id === "main" || (was && !open) ? {} : { [id]: true }; },
  /** In Song: its notes and its boxes, under the track. */
  inPlace: (t) => `${t.clips.length ? `<div class="srow sub tallr" style="${tint(t)}"><div class="shead"><span>Notes</span></div><div class="slane">${roll(t)}</div></div>` : ""}<div class="srow sub devr" data-track="${t.id}" style="${tint(t)}"><div class="shead"><span>Sound</span></div><div class="slane">${devices(t)}</div></div>`,
  opens: (t) => `<div class="opened">${comesFrom(t)}${devices(t)}</div>`,
  pops: { log: () => agentsPanel() },
  window() {
    const bank = S.bank * 8, n = song.macros.length;
    return topbar({ end: `<span class="ics pan2">${ibtn("browser", "Browser", "browser", "Sounds, effects, chains and your folders").replace("<button", `<button aria-pressed="${S.browser}"`)}${ibtn("agents", "Agents", "pop:log", "What’s about to land, and what’s happened", "", song.waiting.length || "")}</span>` }) + `<div class="mid">${S.browser ? browser() : ""}<main>${next8()}
${S.view === "song" ? songView({ master: false, inPlace: LAYOUT.inPlace }) : S.view === "sound" ? soundView(false) : `<div class="cols" data-scroll="cols"><section class="col rowsc"><span class="tn"></span><div class="cl">${song.rows.map((r, i) => `<button type="button" class="clip row" data-do="none" data-f="row:${i}" aria-label="Launch row ${i + 1}">${r || i + 1}</button>`).join("")}${btn("Stop all", "none", "s")}</div>${btn("+ Row", "none", "s q")}</section>${song.tracks.map(col).join("")}<section class="col addc" data-newtrack>${btn("+ Track", "newtrack", "s")}<span class="dim">or drop a sound here</span></section></div>`}${sendKey()}</main>${masterCol()}</div>
<footer class="bank" role="group" aria-label="Macros"><span class="bk"><b class="dim">Macros</b>${n > 8 ? `<span class="ch">${[0, 1].map((k) => `<button type="button" data-do="bank:${k}" data-f="bank:${k}" aria-pressed="${S.bank === k}">${k * 8 + 1}–${Math.min(n, k * 8 + 8)}${song.macros.slice(k * 8, k * 8 + 8).some((m) => m.off) && S.bank !== k ? OFFMARK : ""}</button>`).join("")}</span>` : ""}</span><span class="eight">${song.macros.slice(bank, bank + 8).map((m, i) => macroKnob(m, i + bank)).join("") || `<span class="dim">No macros yet. One macro can move many knobs at once.</span>`}</span>${btn("+ Macro", "none", "s")}</footer>`;
  },
};
