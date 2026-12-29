// How settings change along the song and in a clip: a row for each lane in Song, and one lane below Clips and Sound.
// Pressing and dragging the points is in ../points.tsx.
import { cutAt, dimAfter } from "../end.ts";
import { useLayoutEffect, useRef } from "react";
import { Actions, Button, Choices, Drawing, colours, drawGrid, drawLine, drawPlayhead, drawPoint, letters, mix, reads, trackPaint, type MenuItem } from "../../look/index.ts";
import { corners, covered, places, repeated, said, yOf, type Corner, type Repeats } from "../automation.ts";
import { useKept, useOpened } from "../kept.ts";
import { MACROS, notYet, wayBack, type Automates, type Point } from "../model.ts";
import { drafted, usePoints } from "../points.tsx";
import { LaneRow } from "../row.tsx";
import { tab, type Open, type TabPart } from "../slot.ts";

/** A setting, by `Automates.id`. */
export interface AtLane { id: string }
export const openAutomation = (open: Open, track: string, id: string) => open({ tab: "automation", track, at: { id } });

const FIRST = 3; // lanes that are open until someone says otherwise
const NONE: readonly Point[] = [];
const PLAYS = "The clip’s line plays here";
const APART = 6; // pixels: a point closer than this to the last dot gets none
const hasLine = (a: Automates) => !!(a.song || a.clips?.size);

export default tab({
  order: 30,
  along: "Automation",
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
  /** The lanes stay as they are from the first change to a line, also when one's line then goes. */
  const pin = () => { if (!chosen) choose(open); };
  return { all, lanes: open.map((id) => by.get(id)!), open, choose, pin };
}

/** What a place without a lane says. */
const without = (all: readonly Automates[]) => (all.some(hasLine) ? "No lane is open." : "No automation yet.");

/** "Has automation" first, then the track or Master, each box, the sends and the macros. */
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

/** The lane that was asked for is brought into sight, once it's there, and takes the keyboard. */
function useAsked(p: TabPart, choose: (id: string) => void) {
  const asked = useRef<string>(undefined);
  useOpened<AtLane>(p, ({ id }) => { asked.current = id; choose(id); });
  useLayoutEffect(() => {
    const lane = asked.current === undefined ? null : document.querySelector<HTMLElement>(`[data-lane="${CSS.escape(asked.current)}"]`);
    if (!lane) return;
    asked.current = undefined;
    // Only up and down: along the song it stays where the timeline has it.
    const box = lane.closest(".along-song"), at = lane.getBoundingClientRect(), seen = box?.getBoundingClientRect();
    if (box && seen) box.scrollTop += Math.max(0, at.bottom - seen.bottom) + Math.min(0, at.top - seen.top);
    // Once what it was chosen from has gone.
    requestAnimationFrame(() => lane.focus({ preventScroll: true }));
  });
}

function Several(p: TabPart) {
  const { all, lanes, open, choose, pin } = useLanes(p), left = all.filter((a) => !open.includes(a.id));
  useAsked(p, (id) => { if (!open.includes(id)) choose([...open, id]); });
  return (
    <>
      {lanes.map((a, i) => (
        <LaneRow key={i} name={a.name} head={<>
          <Head p={p} a={a} items={menu(all, a.id, (id) => choose(swapped(open, i, id)))} onClose={() => choose(open.filter((x) => x !== a.id))} />
        </>}>
          <Lane key={a.id} p={p} a={a} onEdit={pin} />
        </LaneRow>
      ))}
      {(!lanes.length || left.length > 0) && (
        <div className="pair-row">
          <div className="row-head lane-head">
            {left.length > 0 && <Actions small button="+ Lane" says="Add a lane" label="Add a lane" items={menu(left, undefined, (id) => choose([...open, id]))} />}
          </div>
          {lanes.length ? <span /> : <div className="lane auto"><p className="none inside">{without(all)}</p></div>}
        </div>
      )}
    </>
  );
}

function One(p: TabPart) {
  const { all, lanes, open, choose, pin } = useLanes(p), a = lanes[0];
  useAsked(p, (id) => choose(open.includes(id) ? swapped(open, 0, id) : [id, ...open.slice(1)]));
  return (
    <div className="pair-row auto-one">
      <div className="row-head lane-head">
        {a ? <Head p={p} a={a} items={menu(all, a.id, (id) => choose(swapped(open, 0, id)))} />
          : all.length > 0 && <Actions small button="+ Lane" says="Add a lane" label="Add a lane" items={menu(all, undefined, (id) => choose([id]))} />}
      </div>
      {a ? <Lane key={a.id} p={p} a={a} onEdit={pin} /> : <div className="lane auto"><p className="none inside">{without(all)}</p></div>}
    </div>
  );
}

/** Which of the two lines shows. The clip that's shown can have one for any of its track's own settings: `clip` is its id. */
function useWhich({ inClip, kept }: TabPart, a: Automates) {
  const clip = a.group === MACROS ? undefined : inClip && (inClip.clip.id ?? inClip.id);
  const has = clip === undefined ? undefined : a.clips?.get(clip);
  const [chosen, show] = useKept<"Song" | "Clip" | undefined>(kept, `which ${a.id}`, undefined);
  const which = chosen ?? (has ? "Clip" : "Song");
  return { clip, has, onClip: clip !== undefined && which === "Clip", which, show };
}

/** Beside a lane: its setting, which is a menu, and which of the two lines shows. */
function Head({ p, a, items, onClose }: { p: TabPart; a: Automates; items: MenuItem[]; onClose?: () => void }) {
  const { clip, which, show } = useWhich(p, a);
  return (
    <>
      <span className="line-up">
        <Actions small button={<span className="lane-name" data-hint={a.name}>{a.name}</span>} label="Which setting this lane shows" items={items} />
        {onClose && <Button small kind="quiet" label={`Hide ${a.name}`} onPress={onClose}>Hide</Button>}
      </span>
      {clip !== undefined && <Choices label={`Which ${a.name} line to show`} options={["Song", "Clip"] as const} value={which} onChoose={show} />}
    </>
  );
}

function Lane({ p, a, onEdit }: { p: TabPart; a: Automates; onEdit: () => void }) {
  const ref = useRef<HTMLDivElement>(null), { alongSong, inSong, inClip, track } = p, { clip, has, onClip } = useWhich(p, a);
  const { line, at } = onClip ? inClip! : inSong;
  const grey = track.id === "main" || a.group === MACROS, paint = grey ? { colour: colours.dim, tint: mix(colours.dim, colours.ground, 0.16) } : trackPaint(track.colour); // Master has no colour, and a macro belongs to no track
  const shape: Repeats | undefined = inClip && { from: inClip.from, until: inClip.until, into: inClip.into, every: inClip.clip.beats };
  const points = (onClip ? has : a.song) ?? NONE;
  // The other one is faint behind. Below Clips and Sound the two don't share their beats, so there it can't be.
  const behind = alongSong ? (onClip ? a.song : has) : undefined;
  // A hand that has moved the setting stops both lines. While it's on it, the lane says whose it is and where, and once it
  // has let go, that the automation is off.
  const hand = p.song.hands?.get(a.id), held = hand?.on ? hand : undefined, off = hand?.off ? hand : undefined, still = held ?? off;
  const back = off && wayBack(p.act, { id: a.id, ...(off.since && { since: off.since }), ...(off.again && { again: off.again }) });
  const cover = !onClip && !hand && a.song ? covered(track, a) : [];
  const pointer = usePoints({ part: p, a, box: ref, line, onEdit, ...(onClip && { clip: { ...shape!, id: clip!, of: inClip!.clip } }) });
  // The menu stands beside the lane, not in it: a press on one of its items is no press on the lane.
  return (
    <>
      <div className={off ? "lane-of off" : "lane-of"}>
        <div ref={ref} className="lane auto" data-lane={a.id} role="application" tabIndex={0} aria-label={`${a.name} line`} {...pointer.on}>
          <Drawing label={`${said(a.name, points.length ? points : undefined)}${cover.length ? `. ${PLAYS}.` : ""}${off ? (off.again ? `. Automation back ${off.again}.` : ". Automation off.") : ""}`}
            when={() => [points, behind, a.steps, paint.colour, alongSong, shape?.from, shape?.until, shape?.into, shape?.every, p.kept.changes, still?.value, !!off, off?.again, cover.join(), cutAt(p.song, line), line.bars(), ...line.view]}
            draw={(c, w, h) => {
              const view = line.view, wide = view[1] - view[0];
              const x = (b: number) => (alongSong ? line.x(b) : ((b - view[0]) * w) / wide), y = (v: number) => yOf(v, h);
              const shown = drafted(points, pointer.draft()), picked = pointer.picked(), added = pointer.draft()?.added?.id;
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
              // Along the song, what's after an end that's set isn't heard.
              const cut = alongSong ? cutAt(p.song, line) : undefined, dim = () => { if (cut !== undefined) dimAfter(c, line.x(cut), w, h); };
              if (behind) draw(of(behind, !onClip), true);
              if (onClip) { // outside the clip its line says nothing
                const l = Math.max(0, Math.min(w, x(shape!.from))), r = Math.max(0, Math.min(w, x(shape!.until)));
                c.fillStyle = colours.ground;
                c.globalAlpha = 0.7;
                c.fillRect(0, 0, l, h);
                c.fillRect(r, 0, w - r, h);
                c.globalAlpha = 1;
              }
              c.font = `${letters.normal} 12px ${letters.font}`;
              /** A level line where the hand has or left it. */
              const level = () => { if (still) drawLine(c, [{ x: 0, y: y(still.value) }, { x: w, y: y(still.value) }], { paint }); };
              if (!shown.length) {
                level();
                c.fillStyle = colours.dim;
                c.fillText(a.song || a.clips?.size ? "No line here." : "Nothing is automated yet.", 8, h / 2 + 4);
                dim();
                return;
              }
              const all = of(shown, onClip), covers = cover.map(([f, u]) => [Math.max(0, x(f)), Math.min(w, x(u))] as const).filter(([l, r]) => r > l);
              /** Draws only in the covered stretches, or with `outside`, everywhere else. */
              const within = (outside: boolean, what: () => void) => {
                c.save();
                c.beginPath();
                if (outside) c.rect(0, 0, w, h);
                for (const [l, r] of covers) c.rect(l, 0, r - l, h);
                c.clip("evenodd");
                what();
                c.restore();
              };
              if (covers.length) {
                within(true, () => draw(all, !!still));
                within(false, () => draw(all, true));
              } else draw(all, !!still);
              level();
              let last: { x: number; y: number } | undefined, told: { x: number; y: number; value: number } | undefined;
              for (const k of places(shown, view, onClip ? shape : undefined)) {
                const dot = { x: x(k.at), y: y(k.value) }, on = picked.has(k.id) || k.id === added;
                // A selected point always has its dot.
                if (!on && last && Math.hypot(dot.x - last.x, dot.y - last.y) < APART) continue;
                drawPoint(c, dot.x, dot.y, on);
                last = dot;
                if (on && !told && (picked.size === 1 || k.id === added)) told = { ...dot, value: k.value };
              }
              dim();
              const area = pointer.boxed();
              if (area) {
                const l = x(area.from), t = y(area.high), wide = x(area.to) - l, high = y(area.low) - t;
                c.save();
                c.fillStyle = c.strokeStyle = colours.ink;
                c.globalAlpha = 0.14;
                c.fillRect(l, t, wide, high);
                c.globalAlpha = 1;
                c.strokeRect(l + 0.5, t + 0.5, wide - 1, high - 1);
                c.restore();
              }
              if (covers.length) words(PLAYS, covers[0]![0] + 2, 2);
              const text = told && p.act.heightAt(a.id, told.value).text;
              if (told && text) words(text, told.x + 12, Math.max(2, Math.min(h - 20, told.y - 9))); // what it says, beside it
              function words(text: string, x: number, top: number) {
                const long = c.measureText(text).width + 12, left = Math.max(0, Math.min(w - long, x));
                c.fillStyle = colours.well;
                c.fillRect(left, top, long, 18);
                c.fillStyle = colours.ink;
                c.fillText(text, left + 6, top + 13);
              }
            }}
            moves={() => [at(), ...line.moves()]}
            over={(c, w, h) => {
              const view = line.view, now = at();
              if (now >= view[0] && now <= view[1]) drawPlayhead(c, alongSong ? line.x(now) : ((now - view[0]) * w) / (view[1] - view[0]), 0, h);
            }} />
          {held && <span className="lane-held">Overridden by {held.who.shape === 0 ? "you" : held.who.name}: {held.text}</span>}
        </div>
        {/* Beside the lane's own box, not in it: a press or a key on these is none on the line. */}
        {off && back && (
          <span className="lane-off">
            <span data-hint={reads({ text: off.text, back })}>{off.again ? `Automation back ${off.again}` : "Automation off"}: {off.text}</span>
            <Button small kind="quiet" label={`Re-enable: ${a.name}`} cannot={notYet(p.act, "giveBack")} onPress={() => { ref.current!.focus({ preventScroll: true }); back.onBack(); }}>Re-enable</Button>
          </span>
        )}
      </div>
      {pointer.menu}
    </>
  );
}
