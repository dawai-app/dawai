// B: the mixer is a drawer under every view, narrow strips with the sends as rows, each row with its name. One panel at the
// right at a time, chosen from the icons at its edge. Macros stand two abreast at the left, all in sight.
const strip = (t) => `<section class="st${S.sel === t.id ? " sel" : ""}" data-track="${t.id}" style="${tint(t)}" aria-label="${esc(t.name)}">${nameOf(t)}${outOf(t)}
${song.sends.map(([id]) => `<span class="snd">${sendKnob(t, id)}<span class="dim">${t.sends[id] ? db(t.sends[id]).replace(" dB", "") : ""}</span></span>`).join("")}
${pan(t)}<div class="lvb">${levelOf(t)}<div class="side">${muteSolo(t)}</div></div></section>`;
const mixer = () => `<div class="mixer"><div class="names"><span class="dim">Track</span><span class="dim">Output</span>${song.sends.map(([id]) => { const t = track(id); return `<button type="button" class="tn" style="${tint(t)}" data-do="go:${id}" data-f="go:${id}" data-tip="${esc(t.name)}|${sendersTo(id).length} tracks send here. Press to see which."><b class="lt">${t.letter}</b> <span>${esc(t.name)}</span></button>`; }).join("")}<span class="dim">Pan</span><span class="dim">Level</span></div>
<div class="cols" data-scroll="cols" data-sync="t">${song.tracks.map(strip).join("")}</div>
</div>`;
const masterStrip = () => `<section class="st master${S.sel === "main" ? " sel" : ""}" data-track="main" style="${tint(song.master)}" aria-label="Master">${nameOf(song.master)}<div class="mfx">${chips(song.master, "y")}${addTo(song.master)}</div><div class="lvb">${levelOf(song.master)}<div class="side">${reading()}<span class="dim rd">${db(song.master.level)}</span></div></div></section>`;
const grid = () => `<div class="grid"><div class="names">${`<span class="tn"></span>`}${song.rows.map((r, i) => `<button type="button" class="clip row" data-do="none" data-f="row:${i}" aria-label="Launch scene ${i + 1}">${r || i + 1}</button>`).join("")}${btn("Stop all", "none", "s")}${btn("+ Scene", "none", "s q")}</div><div class="cols" data-scroll="grid" data-sync="t">${song.tracks.map((t) => `<section class="st${S.sel === t.id ? " sel" : ""}" data-track="${t.id}" style="${tint(t)}">${nameOf(t)}${t.clips.length ? t.clips.map((_, r) => clip(t, r)).join("") + btn("Stop", `launch:${t.id}:${t.playing}`, "s") : `<span class="dim gets">${sendersTo(t.id).length} inputs</span>`}</section>`).join("")}<section class="st addc" data-newtrack>${btn("+ Track", "newtrack", "s")}<span class="dim">or drop a sound</span></section></div></div>`;
const LAYOUT = {
  name: "B",
  onSize() { S.side = "browser"; },
  onSel() { S.low = "track"; S.drawer = true; },
  onAdd() { S.side = "browser"; },
  window() {
    const t = selected(), mix = S.low === "mixer", side = { browser, agents: agentsPanel, about: () => `<aside class="agentsp"><h3>About this song</h3><p>Slow start, then everything at once. The rain should never quite go away.</p></aside>` }[S.side];
    return topbar({ volume: false }) + `<div class="mid">
<aside class="macs" aria-label="Macros"><h3>Macros <span>${song.macros.length || ""}</span>${btn("+", "none", "s", "Add a macro|")}</h3><div class="mg" data-scroll="mg">${song.macros.map((m, i) => macroKnob(m, i)).join("") || `<p class="dim">No macros yet. A macro moves several knobs at once.</p>`}</div>${volume()}</aside>
<main>${next8()}${S.view === "song" ? songView({ master: !S.drawer }) : S.view === "sound" ? soundView(!S.drawer) : grid()}
<section class="low" aria-label="${mix ? "Mixer" : esc(t.name)}"><div class="ph2"><span class="ch"><button type="button" data-do="low:mixer" data-f="low:mixer" aria-pressed="${mix}">Mixer</button><button type="button" data-do="low:track" data-f="low:track" aria-pressed="${!mix}">${esc(t.name)}</button></span>${mix ? "" : editorHead(t).replace(/^<span class="who-is".*?<\/span>/, "")}<span class="sp"></span>${btn(S.drawer ? "Fold" : "Open", "drawer", "s q")}</div>${S.drawer ? `<div class="lowin">${mix ? mixer() : editor(t)}${masterStrip()}</div>` : ""}</section></main>
${side ? side() : ""}<nav class="rail" aria-label="Panels">${[["browser", "browser", "Browser", "Sounds, effects and folders"], ["agents", "agents", "Agents", `${song.waiting.length} changes coming up`], ["about", "about", "About this song", "Notes for you and your agents"]].map(([i, k, n, p]) => ibtn(i, n, "side:" + k, p, "", k === "agents" && song.waiting.length ? song.waiting.length : "").replace("<button", `<button aria-pressed="${S.side === k}"`)).join("")}</nav></div>`;
  },
};
