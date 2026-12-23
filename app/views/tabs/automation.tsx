// How a setting changes along the song.
import { Drawing, colours, drawGrid, drawLine, drawPlayhead, drawPoint, letters, trackPaint } from "../../look/index.ts";
import type { Track } from "../model.ts";
import { tab, type Along } from "../slot.ts";

export default tab({
  order: 30,
  row: { order: 20 },
  name: () => "Automation",
  Show: ({ track, inSong }) => <Automation track={track} {...inSong} />,
});

function Automation({ track, line, at }: { track: Track } & Along) {
  const a = track.automation, paint = trackPaint(track.colour);
  if (!a) return <div className="lane"><p className="none inside">Nothing is automated yet. Turn a knob while recording moves, or draw here.</p></div>;
  return (
    <div className="lane">
      <Drawing label={`${a.name} automation, ${a.points.length} points`} moves={() => [at(), ...line.moves()]} draw={(c, w, h) => {
        const x = (b: number) => line.x(b), y = (v: number) => 8 + (1 - v) * (h - 16);
        drawGrid(c, { x: 0, y: 0, w, h }, line.view, line.bars());
        drawLine(c, a.points.map(([b, v]) => ({ x: x(b), y: y(v) })), { paint, floor: h });
        for (const [b, v] of a.points) drawPoint(c, x(b), y(v));
        c.font = `${letters.normal} 12px ${letters.font}`;
        const wideText = c.measureText(a.name).width;
        c.fillStyle = colours.well;
        c.fillRect(0, 0, wideText + 14, 20);
        c.fillStyle = colours.ink;
        c.fillText(a.name, 7, 14);
        drawPlayhead(c, x(at()), 0, h);
      }} />
    </div>
  );
}
