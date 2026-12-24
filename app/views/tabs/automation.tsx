// How settings change along the song and in a clip: a row for each lane in an open track, and one lane below Clips and Sound.
// Nothing can be drawn here yet: that's #167.
import { useRef } from "react";
import { Actions, Button, Choices, Drawing, colours, drawGrid, drawLine, drawPlayhead, drawPoint, letters, mix, trackPaint, type MenuItem } from "../../look/index.ts";
import { corners, places, repeated, said, type Corner, type Repeats } from "../automation.ts";
import { useKept, useOpened } from "../kept.ts";
import { SHARED, type Automates, type Point } from "../model.ts";
import { LaneRow } from "../row.tsx";
import { tab, type Open, type TabPart } from "../slot.ts";
import { useWide } from "../timeline.ts";

/** A setting, by `Automates.id`. */
export interface AtLane { id: string }
export const openAutomation = (open: Open, track: string, id: string) => open({ tab: "automation", track, at: { id } });

const FIRST = 3; // lanes that are open until someone says otherwise
const APART = 6; // pixels: a point closer than this to the last dot gets none
const hasLine = (a: Automates) => !!(a.song || a.clips?.size);

export default tab({
  order: 30,
  row: { order: 20 },
  name: () => "Automation",
  Show: One,
  Rows: Several,
});

/** Every setting there is, and the lanes that are open, by their settings' ids. Before anyone has chosen, up to three that have
 *  a line, the track's own first. */
function useLanes(p: TabPart) {
  const all = [...(p.track.automation ?? []), ...(p.song.shared ?? [])], by = new Map(all.map((a) => [a.id, a]));
  const [chosen, choose] = useKept<readonly string[] | undefined>(p.kept, "lanes", undefined);
  const open = (chosen ?? all.filter(hasLine).slice(0, FIRST).map((a) => a.id)).filter((id) => by.has(id));
  return { all, lanes: open.map((id) => by.get(id)!), open, choose };
}

/** What a place without a lane says. */
const without = (all: readonly Automates[]) => (all.some(hasLine) ? "No lane is open." : "Nothing is automated yet.");

/** "Has automation" first, then the track, each box, the sends and what's shared. */
function menu(all: readonly Automates[], now: string | undefined, choose: (id: string) => void): MenuItem[] {
  const has = all.filter(hasLine), rest = all.filter((a) => !hasLine(a));
  const item = (a: Automates, heading?: string): MenuItem => ({ name: a.name, ...(now !== undefined && { ticked: a.id === now }), ...(heading && { heading }), onPress: () => choose(a.id) });
  return [...has.map((a, i) => item(a, i ? undefined : "Has automation")), ...rest.map((a, i) => item(a, rest[i - 1]?.group === a.group ? undefined : a.group))];
}

/** One lane's setting is changed for another. One that's open already changes places with it. */
const swapped = (open: readonly string[], at: number, id: string) => {
  const there = open.indexOf(id), out = [...open];
  if (there >= 0) out[there] = open[at]!;
  out[at] = id;
  return out;
};

function Several(p: TabPart) {
  const { all, lanes, open, choose } = useLanes(p), left = all.filter((a) => !open.includes(a.id));
  useOpened<AtLane>(p, ({ id }) => { if (!open.includes(id)) choose([...open, id]); });
  return (
    <>
      {lanes.map((a, i) => (
        <LaneRow key={i} name={a.name} head={<>
          {!i && <h3>Automation</h3>}
          <Head p={p} a={a} items={menu(all, a.id, (id) => choose(swapped(open, i, id)))} onClose={() => choose(open.filter((x) => x !== a.id))} />
        </>}>
          <Lane p={p} a={a} />
        </LaneRow>
      ))}
      {(!lanes.length || left.length > 0) && (
        <div className="pair-row">
          <div className="row-head lane-head">
            {!lanes.length && <h3>Automation</h3>}
            {left.length > 0 && <Actions small button="Add lane" label="Add a lane" items={menu(left, undefined, (id) => choose([...open, id]))} />}
          </div>
          {lanes.length ? <span /> : <div className="lane auto"><p className="none inside">{without(all)}</p></div>}
        </div>
      )}
    </>
  );
}

function One(p: TabPart) {
  const { all, lanes, open, choose } = useLanes(p), a = lanes[0];
  useOpened<AtLane>(p, ({ id }) => choose(open.includes(id) ? swapped(open, 0, id) : [id, ...open.slice(1)]));
  return (
    <div className="pair-row auto-one">
      <div className="row-head lane-head">
        {a ? <Head p={p} a={a} items={menu(all, a.id, (id) => choose(swapped(open, 0, id)))} />
          : all.length > 0 && <Actions small button="Add lane" label="Add a lane" items={menu(all, undefined, (id) => choose([id]))} />}
      </div>
      {a ? <Lane p={p} a={a} /> : <div className="lane auto"><p className="none inside">{without(all)}</p></div>}
    </div>
  );
}

/** The clip's own line, if the clip that's shown has one, and whether that's the one to show. */
function useWhich({ inClip, kept }: TabPart, a: Automates) {
  const clip = inClip && a.clips?.get(inClip.clip.id ?? inClip.id);
  const [which, show] = useKept<"Song" | "Clip">(kept, `which ${a.id}`, "Clip");
  return { clip, onClip: !!clip && which === "Clip", which, show };
}

/** Beside a lane: its setting, which is a menu, and which of the two lines shows. */
function Head({ p, a, items, onClose }: { p: TabPart; a: Automates; items: MenuItem[]; onClose?: () => void }) {
  const { clip, which, show } = useWhich(p, a);
  return (
    <>
      <span className="line-up">
        <Actions small button={<span className="lane-name" title={a.name}>{a.name}</span>} label="Which setting this lane shows" items={items} />
        {onClose && <Button small kind="quiet" label={`Close ${a.name}`} onPress={onClose}>Close</Button>}
      </span>
      {clip && <Choices label={`Which ${a.name} line to show`} options={["Song", "Clip"] as const} value={which} onChoose={show} />}
    </>
  );
}

function Lane({ p, a }: { p: TabPart; a: Automates }) {
  const ref = useRef<HTMLDivElement>(null), { openTrack, inSong, inClip, track } = p, { clip, onClip } = useWhich(p, a);
  const { line, at } = onClip ? inClip! : inSong;
  useWide(ref, ...(!openTrack && onClip ? [line] : [])); // in an open track it's the song's, which the ruler measures
  const grey = a.group === SHARED, paint = grey ? { colour: colours.dim, tint: mix(colours.dim, colours.ground, 0.16) } : trackPaint(track.colour); // a shared one belongs to no track
  const shape: Repeats | undefined = inClip && { from: inClip.from, until: inClip.until, into: inClip.into, every: inClip.clip.beats };
  const points = onClip ? clip : a.song;
  // The other one is faint behind. Below Clips and Sound the two don't share their beats, so there it can't be.
  const behind = openTrack && clip ? (onClip ? a.song : clip) : undefined;
  return (
    <div ref={ref} className="lane auto">
      <Drawing label={said(a.name, points)}
        when={() => [points, behind, a.steps, paint.colour, openTrack, shape?.from, shape?.until, shape?.into, shape?.every, line.bars(), ...line.view]}
        draw={(c, w, h) => {
          const view = line.view, wide = view[1] - view[0];
          const x = (b: number) => (openTrack ? line.x(b) : ((b - view[0]) * w) / wide), y = (v: number) => 8 + (1 - v) * (h - 16);
          const of = (list: readonly Point[], ofClip: boolean) => (ofClip ? repeated(list, shape!, view, a.steps) : corners(list, view, a.steps));
          const draw = (all: Corner[], faint: boolean) => {
            // What hasn't landed yet is dashed.
            for (let i = 1, from = 0; i < all.length; i++) {
              if (i + 1 < all.length && !all[i + 1]!.waiting === !all[i]!.waiting) continue;
              c.setLineDash(all[i]!.waiting ? [5, 4] : []);
              drawLine(c, all.slice(from, i + 1).map((k) => ({ x: x(k.at), y: y(k.value) })), { paint, faint, ...(!faint && { floor: h }) });
              from = i;
            }
            c.setLineDash([]);
          };
          drawGrid(c, { x: 0, y: 0, w, h }, view, line.bars());
          if (behind) draw(of(behind, !onClip), true);
          if (onClip) { // outside the clip its line says nothing
            const l = Math.max(0, Math.min(w, x(shape!.from))), r = Math.max(0, Math.min(w, x(shape!.until)));
            c.fillStyle = colours.ground;
            c.globalAlpha = 0.7;
            c.fillRect(0, 0, l, h);
            c.fillRect(r, 0, w - r, h);
            c.globalAlpha = 1;
          }
          if (points) {
            draw(of(points, onClip), false);
            let last: { x: number; y: number } | undefined;
            for (const k of places(points, view, onClip ? shape : undefined)) {
              const dot = { x: x(k.at), y: y(k.value) };
              if (last && Math.hypot(dot.x - last.x, dot.y - last.y) < APART) continue;
              drawPoint(c, dot.x, dot.y);
              last = dot;
            }
          } else {
            c.font = `${letters.normal} 12px ${letters.font}`;
            c.fillStyle = colours.dim;
            c.fillText("Nothing is automated yet.", 8, h / 2 + 4);
          }
        }}
        moves={() => [at(), track.silent, ...line.moves()]}
        over={(c, w, h) => {
          const view = line.view, now = at();
          if (now >= view[0] && now <= view[1]) drawPlayhead(c, openTrack ? line.x(now) : ((now - view[0]) * w) / (view[1] - view[0]), 0, h, track.silent);
        }} />
    </div>
  );
}
