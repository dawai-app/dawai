// Stutter fills, along the song.
import { Drawing, colours, drawGrid, drawPlayhead, letters, trackPaint } from "../../look/index.ts";
import type { Track } from "../model.ts";
import { tab, type Along } from "../slot.ts";

export default tab({
  order: 40,
  row: { order: 30, name: "Stutter fills" },
  name: () => "Fills",
  Show: ({ track, inSong }) => <Fills track={track} {...inSong} />,
});

const RATES = ["1/4", "1/8", "1/16", "1/32"];

function Fills({ track, line, at }: { track: Track } & Along) {
  const paint = trackPaint(track.colour);
  return (
    <div className="lane fills">
      <Drawing label={`Stutter fills: ${track.fills.length || "none"}`} moves={() => [at(), ...line.moves()]} draw={(c, w, h) => {
        const { beat } = line, row = h / 4, now = at();
        c.fillStyle = colours.ink;
        for (let r = 0; r < 4; r += 2) {
          c.globalAlpha = 0.05;
          c.fillRect(0, r * row, w, row);
        }
        c.globalAlpha = 1;
        drawGrid(c, { x: 0, y: 0, w, h }, line.view, line.bars());
        for (const f of track.fills) {
          const hits = f.beats * 2 ** f.rate, step = (f.beats * beat) / hits, on = !track.silent && !track.paused && now >= f.from && now < f.from + f.beats;
          c.fillStyle = on ? paint.colour : paint.editor.note;
          for (let i = 0; i < hits; i++) {
            c.globalAlpha = 1 - (0.45 * i) / hits;
            c.fillRect(line.x(f.from) + i * step, f.rate * row + 3, Math.max(1, step - 1), row - 6);
          }
        }
        c.globalAlpha = 1;
        c.font = `${letters.normal} 12px ${letters.font}`;
        RATES.forEach((name, r) => {
          c.fillStyle = colours.well;
          c.fillRect(0, r * row + row / 2 - 8, 36, 16);
          c.fillStyle = colours.dim;
          c.fillText(name, 7, r * row + row / 2 + 4);
        });
        drawPlayhead(c, line.x(now), 0, h, track.silent);
      }} />
    </div>
  );
}
