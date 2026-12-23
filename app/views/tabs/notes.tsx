// Notes, or Steps on drums: the clip's notes, and the tools that change them.
import { Blank, Drawing, colours, drawGrid, drawNotes, drawPlayhead, letters, trackPaint } from "../../look/index.ts";
import { ToolButtons } from "../buttons.tsx";
import { GridMenu } from "../grid.tsx";
import { pitches, type Clip, type Track } from "../model.ts";
import { tab } from "../slot.ts";
import type { Stretch } from "../timeline.ts";

export default tab({
  order: 10,
  name: (t) => (t.rows ? "Steps" : "Notes"),
  ofClip: true,
  Show: ({ track, inClip, openTrack }) => (inClip ? <Notes track={track} {...inClip} />
    : <div className="lane">{openTrack ? <p className="none inside">No clip here.</p> : <Blank title="No clip yet" action={{ name: "Add a clip", onPress: () => {} }} />}</div>),
  Tools: (p) => <div className="tools"><ToolButtons {...p} clip={p.inClip?.clip} />{!p.openTrack && <><span className="gap" /><GridMenu grid={p.grid} onGrid={p.onGrid} line={(p.inClip ?? p.inSong).line} /></>}</div>,
});

/** A clip's notes, repeated from `from` until `until`. In the grid that's once, and on the timeline it's as long as it lasts.
 *  `into`: how far into its loop it starts. */
function Notes({ track, clip, line, from = 0, until, into = 0, at }: { track: Track; clip: Clip; line: Stretch; from?: number; until?: number; into?: number; at: () => number }) {
  const paint = trackPaint(track.colour);
  return (
    <div className="lane notes" style={{ minHeight: track.rows ? track.rows.length * 30 : undefined }}>
      <Drawing label={`${clip.name}: ${clip.notes.length} notes`} moves={() => [at(), ...line.moves()]} draw={(c, w, h) => {
        const { view, beat } = line, all = { x: 0, y: 0, w, h }, end = until ?? from + clip.beats;
        const span = track.rows ? pitches(track, clip.notes) : wide(pitches(track, clip.notes), Math.floor(h / 12));
        const row = h / (span[1] - span[0] + 1), head = track.rows && row >= 44 ? 22 : 0; // a drum row's name goes above its steps
        for (let p = span[0]; p <= span[1]; p++) {
          const black = [1, 3, 6, 8, 10].includes(((p % 12) + 12) % 12);
          c.globalAlpha = track.rows ? (p % 2 ? 0.03 : 0.07) : black ? 0.05 : 0;
          c.fillStyle = colours.ink;
          c.fillRect(0, (span[1] - p) * row, w, row);
        }
        c.globalAlpha = 1;
        const lines = line.bars();
        drawGrid(c, all, view, lines);
        const now = at(), rows = track.rows ? track.rows.map((_, i) => span[1] - i) : [undefined];
        if (track.rows && beat > 24) {
          c.fillStyle = colours.ink;
          for (const bar of lines) for (let b = bar.at; b < Math.min(bar.at + bar.length, end, view[1]); b += 0.25) {
            if (b < Math.max(from, view[0])) continue;
            c.globalAlpha = (b - bar.at) % bar.beat === 0 ? 0.12 : 0.06;
            for (let i = 0; i < track.rows.length; i++) c.fillRect(line.x(b) + 1, i * row + head + 2, beat / 4 - 2, row - head - 5);
          }
          c.globalAlpha = 1;
        }
        for (let loop = from - into; loop < Math.min(end, view[1]); loop += clip.beats) {
          if (loop + clip.beats < view[0]) continue;
          // One that's held across the clip's start is heard from there.
          const notes = clip.notes.map((n) => { const at = Math.max(from, n.at + loop); return { ...n, at, long: n.at + loop + n.long - at }; }).filter((n) => n.at < end && n.long > 0);
          const on = notes.filter((n) => now >= n.at && now < n.at + n.long);
          for (const p of rows) {
            // Drums fill their row's steps. A piano roll is drawn in one go.
            const area = p === undefined ? all : { x: 1, y: (span[1] - p) * row + head + 2, w, h: row - head - 5 }, here = p === undefined ? span : ([p, p] as [number, number]);
            const mine = (list: typeof notes) => (p === undefined ? list : list.filter((n) => n.pitch === p));
            drawNotes(c, mine(notes), area, view, here, paint.editor, p === undefined ? 12 : area.h);
            drawNotes(c, mine(on), area, view, here, { ...paint.editor, note: paint.colour }, p === undefined ? 12 : area.h);
          }
        }
        c.font = `${letters.normal} 12px ${letters.font}`;
        track.rows?.forEach((name, i) => {
          if (!head) {
            c.fillStyle = colours.well;
            c.fillRect(0, i * row + row / 2 - 10, c.measureText(name).width + 14, 20);
          }
          c.fillStyle = colours.ink;
          c.fillText(name, 7, head ? i * row + 16 : i * row + row / 2 + 4);
        });
        if (now >= view[0] && now <= view[1]) drawPlayhead(c, line.x(now), 0, h);
      }} />
    </div>
  );
}

/** At least `rows` pitches, with the notes in the middle. */
const wide = ([low, high]: [number, number], rows: number): [number, number] => {
  const spare = Math.max(0, rows - (high - low + 1));
  return [low - Math.floor(spare / 2), high + Math.ceil(spare / 2)];
};
