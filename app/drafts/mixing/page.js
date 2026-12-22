// The window around the pieces, and what the mouse and keys do.
const clipsView = () => `<div class="grid"><div class="c fix"><span></span>${T.length ? '<button>Row 1</button><button>Row 2</button><button>Row 3</button><button>Stop all</button>' : '<i></i><i></i><i></i><i></i>'}
  <div class="strip">${level(M, 'v', 'M')}<div class="small" style="margin-left:-3px">${M.clip ? '<button class="red" data-clip style="padding:0 1px;font-size:12px" aria-label="Master went over 0 dB. Clear">Clipped</button>' : ''}Master</div></div></div>
  ${T.map((t, i) => `<div class="c ${i === sel ? 'sel' : ''} ${quiet(t) ? 'quiet' : ''}" style="--c:${t.c}" data-sel="${i}"><h2>${t.n}</h2><div class="t p"></div><div class="t"></div><div class="t"></div><button>Stop</button>${strip(t, i)}</div>`).join('') || '<p class="dim" style="padding:60px 20px">No tracks yet. Add a sound, and its level appears here.</p>'}</div><div class="editor">Editor</div>`;
const songView = () => T.map((t, i) => `<div class="hdr ${quiet(t) ? 'quiet' : ''}" style="--c:${t.c}"><div class="hd"><div><b class="sp" style="font-size:14px">${t.n}</b><span class="sw">1</span><span class="sw">2</span><span class="sw">3</span></div><div>${level(t, 'h', i)}${muteSolo(t, i)}</div></div><div class="t p" style="margin-left:${i * 50}px"></div></div>`).join('');
const soundView = () => T.map((t, i) => `<div class="rw" style="--c:${t.c}"><div class="src">${t.n}</div><div class="wire"></div><div class="slot">${t.mute ? `<div class="muted">Muted <button data-m="${i}" aria-label="Unmute ${t.n}">Unmute</button></div>` : level(t, 'h', i)}${goes(t, i)}</div></div>`).join('');

function draw() {
  const at = Object.entries(document.activeElement?.dataset || {})[0], S = soloed(), x = document.querySelector('.grid')?.scrollLeft;
  const who = S.length > 2 ? S.length + ' tracks are' : S.map(t => t.n).join(' and ') + (S.length > 1 ? ' are' : ' is');
  document.body.innerHTML = `<div class="top"><button class="bright">Pause</button><b style="font-size:18px">21.4</b>
    <div class="tabs">${['Song', 'Clips', 'Sound'].map((v, i) => `<button data-v="${v}" class="${v === view ? 'cur' : ''}">${v} <span class="dim">${i + 1}</span></button>`).join('')}</div>
    ${S.length ? `<div class="solo" role="status">Only ${who} heard <b>${S[0].solo === 'Moss' ? '▲ Moss' : '● You'}</b><button data-cs>Clear solo</button></div>` : ''}<span class="sp"></span>
    <label class="dim">Draft state <select id="st">${Object.entries(STATES).map(([k, v]) => `<option value="${k}" ${k === st ? 'selected' : ''}>${v}`).join('')}</select></label></div>
    <div class="macs">Macros</div><div class="main">${{ Clips: clipsView, Song: songView, Sound: soundView }[view]()}</div>
    <div class="rail"><div class="tabs" style="align-self:start"><button>Agents</button><button>Sounds</button><button class="cur">Master</button></div>${masterTab()}</div>${feedsPanel()}`;
  if (x) document.querySelector('.grid').scrollLeft = x;
  if (at) document.querySelector(`[data-${at[0]}="${at[1]}"]`)?.focus();
}
const find = k => k === 'M' ? M : k[0] === 'f' ? T[pop].to[+k.slice(1)] : T[+k];
const slider = e => e.target.closest?.('[data-lv],[data-pan]'), isPan = e => e.dataset.pan != null;
const read = e => isPan(e) ? T[e.dataset.pan].pan : find(e.dataset.lv).db;
function bubble(e) { document.querySelector('.bub')?.remove(); if (!e) return; const r = e.getBoundingClientRect(), b = document.createElement('div'); b.className = 'bub'; b.textContent = (isPan(e) ? pn : dB)(read(e)); b.style.left = r.left + 'px'; b.style.top = r.top - 24 + 'px'; document.body.append(b); }
function put(e, v) {
  const s = isPan(e) ? `[data-pan="${e.dataset.pan}"]` : `[data-lv="${e.dataset.lv}"]`;
  if (isPan(e)) T[e.dataset.pan].pan = Math.max(-100, Math.min(100, Math.round(v))); else find(e.dataset.lv).db = Math.max(-60, Math.min(6, v));
  draw(); const n = document.querySelector(s); n.focus(); bubble(n); return n;
}
const close = () => { const p = pop; pop = null; adding = err = 0; draw(); document.querySelector(`[data-to="${p}"]`)?.focus(); };

addEventListener('pointerdown', e => {
  let s = slider(e); if (!s) return; e.preventDefault();
  const move = z => { const r = s.getBoundingClientRect(), x = (z.clientX - r.left) / r.width; s = put(s, isPan(s) ? x * 200 - 100 : inv(s.classList.contains('v') ? 1 - (z.clientY - r.top) / r.height : x)); };
  const up = () => { removeEventListener('pointermove', move); removeEventListener('pointerup', up); };
  move(e); addEventListener('pointermove', move); addEventListener('pointerup', up);
});
addEventListener('dblclick', e => { const s = slider(e); if (s) put(s, 0); });
addEventListener('focusin', e => bubble(slider(e)));
addEventListener('pointerover', e => bubble(slider(e)));
addEventListener('keydown', e => {
  const s = slider(e);
  if (s) {
    const c = read(s), d = isPan(s) ? (e.shiftKey ? 1 : 5) : (e.shiftKey ? .1 : 1);
    const v = { ArrowUp: c + d, ArrowRight: c + d, ArrowDown: c - d, ArrowLeft: c - d, PageUp: c + d * 6, PageDown: c - d * 6, Home: -100, End: 100, Delete: 0 }[e.key];
    if (v != null) { e.preventDefault(); return put(s, v); }
  }
  if (e.key === 'Escape' && pop != null) return close();
  if (/INPUT|SELECT/.test(e.target.tagName) || !T[sel] || e.metaKey || e.ctrlKey) return;
  if (e.key === 'm') { T[sel].mute = !T[sel].mute; draw(); }
  if (e.key === 's') { T[sel].solo = T[sel].solo ? 0 : 'You'; draw(); }
});
addEventListener('change', e => { if (e.target.id === 'st') location.search = '?state=' + e.target.value; });
addEventListener('click', e => {
  const col = e.target.closest('[data-sel]'), d = e.target.closest('button')?.dataset || {};
  if (col) sel = +col.dataset.sel;
  if (d.m) T[d.m].mute = !T[d.m].mute;
  else if (d.s) T[d.s].solo = T[d.s].solo ? 0 : 'You';
  else if ('cs' in d) T.forEach(t => t.solo = 0);
  else if ('clip' in d) M.clip = false;
  else if (d.v) { view = d.v; pop = null; }
  else if (d.to) { pop = +d.to; adding = err = 0; draw(); return document.querySelector('.pop .lv, .pop [data-add]')?.focus(); }
  else if ('x' in d) return close();
  else if (d.rm) T[pop].to.splice(+d.rm, 1);
  else if ('add' in d) adding = true;
  else if ('ok' in d) err = 0;
  else if (d.ad) {
    let n = d.ad;
    if (n === '+') { n = 'Track ' + (T.length + 1); T.push({ n, c: COL[T.length % 12], db: 0, m: 0, pan: 0, to: [{ t: 'Master', db: 0 }] }); }
    T[pop].to.push({ t: n, db: n === 'Master' ? 0 : -12 }); adding = false;
  } else if (!col) return;
  draw();
});
draw();
