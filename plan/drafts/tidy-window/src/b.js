// B: the mixer is a drawer under every view, narrow strips with the sends as rows, each row with its name. Over it stands the
// song, the clips or the chosen track's graph. One panel at the right at a time, chosen from the icons at its edge.
const strip = (t) => `<section class="st${S.sel === t.id ? " sel" : ""}" data-track="${t.id}" style="${tint(t)}" aria-label="${esc(t.name)}">${nameOf(t)}${outOf(t)}
${song.sends.map(([id]) => `<span class="snd">${sendKnob(t, id)}<span class="dim">${t.sends[id] ? db(t.sends[id]).replace(" dB", "") : ""}</span></span>`).join("")}
${pan(t)}<div class="lvb">${levelOf(t)}<div class="side">${muteSolo(t)}</div></div></section>`;
const mixer = () => `<div class="mixer"><div class="names"><span class="dim">Track</span><span class="dim">Output</span>${song.sends.map(([id]) => { const t = track(id); return `<button type="button" class="tn" style="${tint(t)}" data-do="go:${id}" data-f="go:${id}" data-tip="${esc(t.name)}|${sendersTo(id).length} inputs"><b class="lt">${t.letter}</b> <span>${esc(t.name)}</span></button>`; }).join("")}<span class="dim">Pan</span><span class="dim">Level</span></div>
<div class="cols" data-scroll="cols" data-sync="t">${song.tracks.map(strip).join("")}</div>
</div>`;
const masterStrip = (names = true) => `<section class="st master${S.sel === "main" ? " sel" : ""}" data-track="main" style="${tint(song.master)}" aria-label="Master">${nameOf(song.master)}<div class="mtwo">${names ? `<div class="mfx">${chips(song.master, "y")}${addTo(song.master)}</div>` : ""}<div class="mlv">${levelOf(song.master)}</div></div>${reading()}</section>`;
const grid = () => `<div class="grid"><div class="names">${`<span class="tn"></span>`}${song.rows.map((r, i) => `<button type="button" class="clip row" data-do="none" data-f="row:${i}" aria-label="Launch scene ${i + 1}">${r || i + 1}</button>`).join("")}${btn("Stop all", "none", "s")}${btn("+ Scene", "none", "s q")}</div><div class="cols" data-scroll="grid" data-sync="t">${song.tracks.map((t) => `<section class="st${S.sel === t.id ? " sel" : ""}" data-track="${t.id}" style="${tint(t)}">${nameOf(t)}${t.clips.length ? t.clips.map((_, r) => clip(t, r)).join("") + btn("Stop", `launch:${t.id}:${t.playing}`, "s") : `<span class="dim gets">${sendersTo(t.id).length} inputs</span>`}</section>`).join("")}<section class="st addc" data-newtrack>${btn("+ Track", "newtrack", "s")}<span class="dim">or drop a sound</span></section></div></div>`;
const LAYOUT = {
  name: "B", graph: true,
  /** In Sound the drawer is only ever the mixer: the graph above it is the track. At 1080 it starts shut there. */
  first() { S.mixS = S.drawer = !small(); S.low = "mixer"; if (S.kind !== "empty") S.goto2 = true; },
  onSize() { S.side = "browser"; S.mixS = S.drawer = !small(); },
  /** A name opens its track in the drawer; the same name again, or Escape, goes back to the mixer. */
  onSel(id, open) { S.goto = id; if (S.view === "sound") { S.whole = false; S.pick = []; return; } S.low = S.low === "track" && S.was === id && S.drawer && !open ? "mixer" : "track"; S.was = id; S.drawer = true; },
  esc() { if (S.low === "track" && S.view !== "sound") { S.low = "mixer"; return true; } if (S.side && S.side !== "browser") { S.side = ""; return true; } },
  onAdd() { S.side = "browser"; },
  room: () => (small() ? 1080 - 204 : 1440 - 256) - 48 - (song.macros.length ? 88 : 0) - 14,
  window() {
    const t = selected(); if (S.goto2 && S.view === "sound") { S.goto = S.sel; S.goto2 = false; } const snd = S.view === "sound", mix = snd || S.low === "mixer", open = snd ? S.mixS : S.drawer, side = { browser, agents: agentsPanel, about: () => `<aside class="agentsp"><h3>About</h3><p>Slow start, then everything at once. The rain should never quite go away.</p></aside>` }[S.side];
    return topbar() + `<div class="mid">
${song.macros.length ? `<aside class="macs" aria-label="Pinned knobs"><h3>Pinned</h3><div class="mg" data-scroll="mg">${song.macros.map((m, i) => macroKnob(m, i)).join("")}</div>${btn("+ Macro", "none", "s", "Add a macro|One knob for several tracks.")}</aside>` : ""}
<main>${snd ? `<div class="gview">${S.whole || open ? "" : rail()}${gmain({ extra: open && !S.whole ? `<span class="ntr" data-newtrack>${btn("+ Track", "newtrack", "s", "Add a track|Or drop a sound here.")}</span>` : "" })}</div>` : next8() + (S.view === "song" ? songView({ master: !open }) : grid())}
<section class="low${open ? "" : " shut"}" aria-label="${mix ? "Mixer" : esc(t.name)}"><div class="ph2">${snd ? `<b>Mixer</b>` : `<span class="ch"><button type="button" data-do="low:mixer" data-f="low:mixer" aria-pressed="${mix}">Mixer</button><button type="button" data-do="low:track" data-f="low:track" aria-pressed="${!mix}">${esc(t.name)}</button></span>${mix ? "" : editorHead(t).replace(/^<span class="who-is".*?<\/span>/, "")}`}${!open && S.view === "clips" ? `<span class="mshut" data-track="main" style="${tint(song.master)}">${nameOf(song.master)}${chips(song.master)}</span>` : ""}<span class="sp"></span>${btn(open ? "Hide" : "Show", snd ? "mixs" : "drawer", "s q")}</div>${open ? `<div class="lowin">${mix ? mixer() : editor(t)}${masterStrip()}</div>` : ""}</section></main>
${side ? side() : ""}<nav class="rail" aria-label="Panels">${[["browser", "browser", "Browser", "Sounds, effects and folders"], ["agents", "agents", "Agents", `${song.waiting.length} upcoming changes`], ["about", "about", "About this song", "Notes for you and your agents"]].map(([i, k, n, p]) => ibtn(i, n, "side:" + k, p, "", k === "agents" && song.waiting.length ? song.waiting.length : "").replace("<button", `<button aria-pressed="${S.side === k}"`)).join("")}</nav></div>`;
  },
};
DO.mixs = () => (S.mixS = !S.mixS);
