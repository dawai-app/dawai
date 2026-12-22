// The made-up song, and the mixer's pieces: level, mute and solo, pan, "To:", and the panel it opens.
const COL = ['#ff7f45', '#ffae42', '#f3da52', '#a9dc52', '#5bcf80', '#50d3b2', '#52c3dc', '#62a8f0', '#8f96f5', '#b98af0', '#df82d6', '#f4849f'];
const STATES = { mixer: 'Mixer', feeds: 'Where a track goes', add: 'Adding a destination', loop: 'A loop refused', deleted: 'Destination deleted', nowhere: 'Goes nowhere', solo: 'Something is soloed', clip: 'Too loud', many: '30 tracks', empty: 'No tracks', master: 'Never measured', measuring: 'Measuring', measured: 'Measured', stale: 'Song changed since', pushing: 'Finding Push', reached: 'Aim not reached', mfail: 'Measuring failed', export: 'Export WAV', stems: 'Export stems', exporting: 'Exporting', done: 'Exported', failed: 'Export failed', song: 'Slot in Song', sound: 'Slot in Sound', songsolo: 'Song, soloed', soundsolo: 'Sound, soloed' };
const st = new URLSearchParams(location.search).get('state') || 'mixer', is = (...a) => a.includes(st);

let names = 'Kick Hats Perc Bass Chords Lead Dust Room'.split(' ');
if (is('many')) names = names.concat('Voice,Echo,Sub,Rim,Clap,Tom low,Tom high,Shaker,Ride,Pad low,Pad high,Arp,Choir,Strings,Organ,Bells,Noise,Riser,Hits,Vox low,Vox high,Drum group'.split(','));
if (is('empty')) names = [];
const T = names.map((n, i) => ({ n, c: COL[i % 12], db: [-1, -6, -5, -3, -6, -9, -10, -6][i % 8], m: [.5, .35, .3, .42, .3, .2, .25, .1][i % 8], pan: [0, -20, 25, 0, 0, 15, -40, 0][i % 8], to: [{ t: 'Master', db: 0 }], trig: n === 'Bass' || n === 'Chords' ? 'Kick' : 0 }));
const by = n => T.find(t => t.n === n), M = { n: 'Master', c: '#a3b0aa', db: 0, m: is('clip') ? 1 : .6, clip: is('clip') };
if (T.length) {
  for (const [n, db] of [['Perc', -12], ['Chords', -12], ['Lead', -9], ['Bass', -18]]) by(n).to.push({ t: 'Room', db });
  if (is('stems')) by('Perc').to.shift();
  if (is('nowhere')) by('Dust').to = [];
  if (is('mixer', 'song', 'sound', 'stems')) by('Hats').mute = 1;
  if (is('solo', 'songsolo', 'soundsolo')) by('Bass').solo = 'Moss';
  if (is('clip')) by('Kick').db = 5, by('Kick').peak = '+2.1';
  if (is('add', 'loop')) by('Kick').to.push({ t: 'Bass', db: -12 });
}
let sel = Math.min(3, T.length - 1), view = is('song', 'songsolo') ? 'Song' : is('sound', 'soundsolo') ? 'Sound' : 'Clips';
let pop = is('feeds', 'add', 'loop', 'deleted') ? 3 : is('nowhere') ? 6 : null, adding = is('add'), err = is('loop') ? 'loop' : is('deleted') ? 'del' : 0;
if (is('deleted')) { T.splice(7, 1); T.forEach(t => t.to = t.to.filter(f => f.t !== 'Room')); }

// Level: the top 65% of the travel is −20 to +6 dB, where mixing happens.
const pos = d => d <= -60 ? 0 : d >= -20 ? .35 + (d + 20) / 26 * .65 : .35 * (d + 60) / 40;
const inv = p => p <= 0 ? -60 : p >= .35 ? (p - .35) / .65 * 26 - 20 : p / .35 * 40 - 60;
const dB = d => d <= -60 ? 'Off' : (d >= .05 ? '+' : d <= -.05 ? '−' : '') + Math.abs(d).toFixed(1) + ' dB';
const pn = p => p ? Math.abs(p) + '% ' + (p < 0 ? 'left' : 'right') : 'Centre';

// Can you get from track a to track b by following feeds? Returns the path.
const path = (a, b, seen = []) => { if (a === b) return [a]; if (seen.includes(a)) return null; for (const f of by(a)?.to || []) { const p = path(f.t, b, [...seen, a]); if (p) return [a, ...p]; } return null; };
const soloed = () => T.filter(t => t.solo), heard = t => !soloed().length || soloed().some(s => path(s.n, t.n) || path(t.n, s.n)), quiet = t => t.mute || !heard(t);

function level(t, o, key) {
  const track = T.includes(t), p = pos(t.db) * 100, m = (track && quiet(t) ? 0 : t.m || 0) * 100, v = o === 'v', name = t.n ? t.n + ' level' : 'Amount to ' + t.t;
  return `<div class="lv ${o}" style="--c:${t.c || '#a3b0aa'}" role="slider" tabindex="0" data-lv="${key}" aria-label="${name}" ${v ? 'aria-orientation="vertical"' : ''} aria-valuemin="-60" aria-valuemax="6" aria-valuenow="${t.db}" aria-valuetext="${dB(t.db)}${track && t.mute ? ', muted' : ''}"><i><b style="${v ? 'height' : 'width'}:${m}%"></b></i><u style="${v ? 'bottom' : 'left'}:calc(${p}% - 2px)"></u></div>`;
}
const muteSolo = (t, i) => `<div class="ms"><button data-m="${i}" class="${t.mute ? 'hollow' : ''}" aria-pressed="${!!t.mute}" aria-label="Mute ${t.n}">${t.mute ? 'Muted' : 'Mute'}</button><button data-s="${i}" class="${t.solo ? 'bright' : ''}" aria-pressed="${!!t.solo}" aria-label="Solo ${t.n}">Solo</button></div>`;
const goes = (t, i) => `<button class="line ${t.to.length ? '' : 'bad'}" data-to="${i}" aria-haspopup="dialog" aria-label="${t.n} goes to ${t.to.map(f => f.t).join(' and ') || 'nowhere'}. Change">To: ${t.to.length ? t.to[0].t + (t.to.length > 1 ? ' +' + (t.to.length - 1) : '') : 'nowhere'}</button>`;
const pan = (t, i) => `<div class="pan" role="slider" tabindex="0" data-pan="${i}" aria-label="${t.n} pan" aria-valuemin="-100" aria-valuemax="100" aria-valuenow="${t.pan}" aria-valuetext="${pn(t.pan)}"><i></i><i class="m"></i><u style="left:calc(${(t.pan + 100) / 2}% - 1px)"></u></div>`;
const strip = (t, i) => `<div class="strip">${level(t, 'v', i)}<div class="side">${muteSolo(t, i)}${pan(t, i)}${goes(t, i)}${t.trig ? `<button class="line" aria-label="${t.n}’s compressor is triggered by ${t.trig}. Show it in Sound">Trigger: ${t.trig}</button>` : t.peak ? `<span class="line" style="line-height:24px">Peak ${t.peak} dB</span>` : ''}</div></div>`;

function feedsPanel() {
  if (pop == null) return '';
  const t = T[pop], from = T.filter(q => q.to.some(f => f.t === t.n)), left = T.filter(q => q !== t && !t.to.some(f => f.t === q.n));
  const row = (f, j) => `<div class="fd"><b>${f.t}</b><span>${dB(f.db)}</span><button data-rm="${j}" aria-label="Stop sending ${t.n} to ${f.t}">Remove</button>${level(f, 'h', 'f' + j)}
    ${f.t !== 'Master' ? `<label class="ck small dim"><input type="checkbox"> Ignore ${t.n}’s own level</label>` : ''}</div>`;
  const option = q => { const p = path(q.n, t.n); return `<button role="option" ${p ? 'aria-disabled="true"' : `data-ad="${q.n}"`}>${q.n}${p ? ` <span class="small">makes a loop: ${[t.n, ...p].join(' → ')}</span>` : ''}</button>`; };
  return `<div class="pop" role="dialog" aria-label="Where ${t.n} goes" style="right:${Math.max(290, 760 - pop * 60)}px;bottom:${view === 'Clips' ? 292 : 60}px">
    <div class="row"><b>Where ${t.n} goes</b><span class="sp"></span><button data-x>Close</button></div>
    ${err === 'del' ? '<div class="msg" role="status">Pico deleted Room, so Bass no longer goes there. Undo brings both back.<button>Undo</button></div>' : ''}
    ${t.to.map(row).join('') || `<p>${t.n} goes nowhere, so nobody hears it.</p>`}
    ${err === 'loop' ? '<div class="msg" role="alert"><b>That would make a loop</b><span>Bass → Kick → Bass. Pico sent Kick to Bass just now. Remove that first.</span><button data-ok>OK</button></div>' : ''}
    ${adding ? `<div class="opts" role="listbox" aria-label="Send ${t.n} to">${t.to.some(f => f.t === 'Master') ? '' : '<button role="option" data-ad="Master">Master</button>'}${left.map(option).join('')}<button role="option" data-ad="+">New track</button></div>` : '<button data-add class="left">Send it somewhere else</button>'}
    ${from.length ? `<p class="dim">Coming in: ${from.map(q => q.n).join(', ')}</p>` : ''}</div>`;
}
