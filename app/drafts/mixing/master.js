// The Master tab: aim, limiter, export and measurements, one picture per state.
const kn = (n, v, a) => `<div class="kn" role="slider" tabindex="0" aria-label="${n}" aria-valuetext="${v}">
  <svg width="44" height="44"><path d="M9.3 34.7A18 18 0 1 1 34.7 34.7" fill="none" stroke="#2a3d39" stroke-width="3.5"/>
  <line x1="22" y1="22" x2="${22 + 15 * Math.sin(a)}" y2="${22 - 15 * Math.cos(a)}" stroke="#f3eee0" stroke-width="2.5"/></svg>
  <br><b>${n}</b><br><span class="dim">${v}</span></div>`;
const select = (label, opts) => `<select aria-label="${label}">${opts.map(o => `<option>${o}`).join('')}</select>`;
const progress = (label, at, words) => `<div class="msg" style="justify-items:stretch"><b>${label}</b>
  <div class="bar" role="progressbar" aria-valuenow="${at}" aria-label="${label}"><b class="go" style="width:${at}%"></b></div>
  <div class="row"><span class="dim">${words}</span><span class="sp"></span><button>Cancel</button></div></div>`;
const fail = (title, words, buttons) => `<div class="msg" role="alert"><b class="red">${title}</b><span>${words}</span><div class="row">${buttons}</div></div>`;

const BANDS = [['Sub', -9, -7, '20–60 Hz'], ['Bass', -4, -5, '60–250 Hz'], ['Low mids', -11, -9, '250–500 Hz'], ['Mids', -10, -10, '500 Hz–2 kHz'], ['High mids', -14, -15, '2–6 kHz'], ['Highs', -19, -18, 'above 6 kHz']];
const minus = n => (n < 0 ? '−' : '') + Math.abs(n);

function exportPart() {
  const stems = is('stems');
  if (is('exporting')) return progress('Exporting Night bus.wav', 62, 'Bar 40 of 64');
  if (is('done')) return `<div class="msg" role="status"><b>Exported Night bus.wav</b><span class="dim">2:06, −9.0 LUFS, highest peak −1.0 dB</span>
    <div class="row"><button>Show in Finder</button><button>Close</button></div></div>`;
  if (is('failed')) return fail('Export failed', 'The disk is full. It needs 38 MB and 12 MB is free. No file was left behind.', '<button class="bright">Try again</button><button>Change folder</button>');
  if (!is('export', 'stems')) return '<div class="row"><button>Export WAV</button><button>Export stems</button></div>';
  const files = T.filter(t => t.to.some(f => f.t === 'Master'));
  return `<div class="stack" role="group" aria-label="${stems ? 'Export stems' : 'Export WAV'}"><b>${stems ? 'Export stems' : 'Export WAV'}</b>
    <div class="f"><span>What</span>${select('What to export', ['Whole song, 64 bars', 'Some bars…'])}
    <span>Quality</span><div class="row" style="gap:4px;flex-wrap:nowrap">${select('Bit depth', ['24-bit', '16-bit', '32-bit float'])}${select('Sample rate', ['48 kHz', '44.1 kHz'])}</div>
    <span>Name</span><input value="Night bus" aria-label="Name"><span>Folder</span><button style="text-align:left">Music/dawai…</button></div>
    ${stems ? `<div><div class="row"><b>${files.length} files</b><span class="sp"></span><button>None</button></div>
      <div style="max-height:150px;overflow:auto">${T.map(t => files.includes(t) ? `<label class="ck"><input type="checkbox" checked> ${t.n}${t.mute ? ' <span class="dim">muted, so silent</span>' : ''}</label>` : `<div class="dim ck" style="padding:3px 0 3px 22px">${t.n}: in ${t.to[0].t}</div>`).join('')}</div></div>
      <p class="dim small">Together the files add up to the mix before the limiter, so not to the finished WAV.</p>` : ''}
    <p class="dim small">Exports the song as written, not launched clips. Mute counts. Solo doesn’t.</p>
    <div class="row"><button class="bright">Export${stems ? ` ${files.length} files` : ''}</button><button>Cancel</button></div></div>`;
}

function measurePart() {
  const pick = `<div class="row">${select('What to measure', ['Whole song', 'What’s playing now, for 8 bars'])}<button ${is('measuring') ? 'disabled' : ''}>Measure</button></div>`;
  if (is('measuring')) return pick + progress('Measuring', 40, 'Bar 26 of 64');
  if (is('mfail')) return pick + fail('Couldn’t measure', '“Grains” on Dust stopped working, so the song couldn’t be rendered.', '<button>Show Dust</button>');
  if (!has) return pick + '<p class="dim">Loudness, balance and clashes, in numbers. Agents get the same ones.</p>';
  const li = (a, b, c) => `<div class="li"><span>${a}</span><b>${b}</b><span class="dim">was ${c}</span></div>`;
  return `${pick}${is('stale') ? '<p><b>The song has changed since.</b></p>' : ''}
    <div>${li('Loudness', '−10.8 LUFS', '−12.1')}${li('Highest peak', '−1.0 dB', '−2.3')}${li('Clipping', 'none', 'none')}${li('Silent tracks', 'none', 'Dust')}</div>
    <div class="stack" style="gap:6px"><h3>Balance, against the whole mix</h3>
      <div class="bd">${BANDS.map(([n, a, b, hz]) => `<span title="${hz}">${n}</span><div class="bar" title="${hz}, was ${minus(b)} dB"><b style="width:${(a + 24) * 4}%"></b><u style="left:${(b + 24) * 4}%"></u></div><span>${minus(a)} dB</span>`).join('')}</div>
      <label class="ck small"><input type="checkbox" checked> Compare at the same loudness</label><p class="dim small">The line is where it was.</p></div>
    <div><h3>Worst clashes</h3><div class="li"><span>Kick and Bass<br><span class="dim">45–90 Hz, beats 1, 2.5 and 4</span></span><button aria-label="Show Kick and Bass">Show</button></div>
      <div class="li"><span>Chords and Lead<br><span class="dim">400–900 Hz, beat 3</span></span><button aria-label="Show Chords and Lead">Show</button></div></div>
    <button class="left">Keep as before</button>`;
}

const has = is('measured', 'stale', 'reached', 'export', 'stems', 'exporting', 'done', 'failed');
function masterTab() {
  const short = is('reached');
  const aim = is('pushing') ? progress('Finding Push for −9 LUFS', 50, 'Try 2')
    : short ? '<div class="msg" role="status"><span>Push is at its most, and the song reaches −9.8 LUFS, not −9.</span><button>Undo</button></div>'
    : '<button class="left">Set Push to reach −9</button>';
  return `<div class="stack"><div class="f"><span>Aim for</span>${select('Loudness aim', ['−9 LUFS, club', '−14 LUFS, streaming', '−7 LUFS, loud', 'Another number…'])}
    <span>Now</span>${has ? `<span>${short ? '−9.8' : '−10.8'} LUFS <span class="dim">${short ? '0.8' : '1.8'} quieter</span></span>` : '<span class="dim">Not measured yet</span>'}</div>
    <div class="row"><b>Limiter</b><button class="bright" aria-pressed="true" aria-label="Limiter">On</button></div>
    <div class="row">${kn('Ceiling', '−1.0 dB', 1.4)}${kn('Push', short ? '+12.0 dB' : '+3.6 dB', short ? 2.36 : -.94)}
      <div class="dim small" style="flex:1">Taking off 2.1 dB<div class="bar" style="margin-top:6px"><b class="go" style="left:auto;right:0;width:22%"></b></div></div></div>${aim}</div>
    ${exportPart()}<div class="stack"><h3>Measurements</h3>${measurePart()}</div>`;
}
