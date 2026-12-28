// Upcoming changes on the next 8 bars, under the top bar. It only takes room while there's something to show there.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { Drawing, WaitingLabel, colours, letters, useArrows, useFrame } from "../look/index.ts";
import { barAt } from "./bars.ts";
import { nextBars } from "./loop.ts";
import { drawn, landsAt, marked, type Change, type Now, type Song } from "./model.ts";

const AHEAD = 8; // bars
/** A ramp that's under way. It can only be stopped where it is. */
export const running = (c: Change) => !!c.long && c.bar <= 0 && !c.when;

/** Whether there's a reason for the strip: a change to the song or a fade with a place on it, or a loop that goes round or is
 *  about to. A launch, a stop or a jump alone isn't one: in Clips the grid would move away under the next click. */
export const hasRoad = (song: Song) => song.coming.some((c) => marked(c) && !c.when && (!c.cue || !!c.long)) || !!song.loop?.now?.on || !!song.loop?.waiting;

const HOLD = 1000; // ms after a click
/** What the next 8 bars move when they come or go, while the pointer is over it: the view with the panel below, the
 *  notices that float over it, and the next 8 bars themselves. */
const UNDER = ".frame > .view:hover, .frame > .road.next:hover, .frame:not(.has-side) > .notices:hover";

/** `wanted`, but it only changes while nothing would jump under the pointer: not while the mouse is down, nor within a
 *  second of it, nor, where it `moves` something, while the pointer is over that. */
export function useSteady(wanted: boolean, moves: boolean) {
  const [shown, show] = useState(wanted), mouse = useRef({ down: false, at: -HOLD });
  useEffect(() => {
    const done = new AbortController(), on = (type: string, fn: (e: PointerEvent) => void) => addEventListener(type, fn as EventListener, { capture: true, signal: done.signal });
    const press = () => { mouse.current = { down: true, at: performance.now() }; };
    const release = () => { if (mouse.current.down) mouse.current = { down: false, at: performance.now() }; };
    on("pointerdown", press);
    for (const type of ["pointerup", "pointercancel", "contextmenu"]) on(type, release);
    on("blur", (e) => { if ((e.target as unknown) === window) release(); }); // the window's own: each button says it too
    on("pointermove", (e) => { if (!e.buttons) release(); }); // let go where the window didn't hear it
    // A drag of a file or a sound takes the pointer's events away, and says where it is all the time instead.
    for (const type of ["dragover", "drop", "dragend"]) on(type, () => { mouse.current = { down: false, at: performance.now() }; });
    return () => done.abort();
  }, []);
  useEffect(() => {
    if (shown === wanted) return;
    let later: ReturnType<typeof setTimeout>;
    const done = new AbortController();
    const look = () => {
      clearTimeout(later);
      const { down, at } = mouse.current, left = down ? HOLD : at + HOLD - performance.now();
      if (left > 0) later = setTimeout(look, left);
      else if (!(moves && document.querySelector(UNDER))) show(wanted);
    };
    // The pointer has gone somewhere else, or out of the window. What it's over is read once the page knows.
    const gone = () => { clearTimeout(later); later = setTimeout(look); };
    for (const type of ["pointerover", "pointerout"]) addEventListener(type, gone, { capture: true, signal: done.signal });
    look();
    return () => { done.abort(); clearTimeout(later); };
  }, [shown, wanted, moves]);
  return shown;
}

/** The next 8 bars, moving left. What agents and people have waiting sits where it will land. Pressing it shows its row. */
export function Road({ song, now, onOpen }: { song: Song; now: Now; onOpen: (change: string) => void }) {
  const strip = useRef<HTMLDivElement>(null), arrows = useArrows<HTMLDivElement>("row");
  const [wide, measure] = useState(125); // one bar
  useLayoutEffect(() => {
    const watch = new ResizeObserver(([e]) => measure(e!.contentRect.width / AHEAD));
    watch.observe(strip.current!);
    return () => watch.disconnect();
  }, []);
  // Paused, the end of the second line says that what waits needs Play. It's measured, so labels can make room.
  const paused = !now.playing && song.coming.some((c) => marked(c) && !running(c) && !c.when), note = useRef<HTMLSpanElement>(null);
  const [noteWide, measureNote] = useState(0);
  useLayoutEffect(() => { measureNote(note.current ? note.current.offsetWidth + 14 : 0); });
  // Two lines of labels. A person's own get their places first, then agents' in what's left. What doesn't fit is counted at
  // the end of the second line, which then ends sooner.
  const first = song.coming.filter((c) => marked(c) && !c.when).sort((a, b) => Number(a.who.shape !== 0) - Number(b.who.shape !== 0) || landsAt(a) - landsAt(b));
  const place = (ends: [number, number]) => {
    const taken: [number, number][][] = [[], []];
    return first.map((c) => {
      const at = landsAt(c), to = at + ((c.long ? Math.max(60, c.long * wide) : Math.min(280, c.text.length * 6.6 + 30)) + 4) / wide;
      const line = taken.findIndex((there, i) => (AHEAD - at) * wide - ends[i]! >= 60 && there.every(([a, z]) => z <= at || a >= to));
      if (line >= 0) taken[line]!.push([at, to]);
      return { ...c, at, line, end: ends[line], on: !!c.long && at + c.long > AHEAD - (ends[line] ?? 0) / wide };
    });
  };
  let shown = place([4, 4 + noteWide]);
  if (shown.some((c) => c.line < 0)) shown = place([4, 76 + noteWide]);
  const hidden = shown.filter((c) => c.line < 0), across = shown.filter((c) => c.line >= 0).sort((a, b) => a.at - b.at || a.line - b.line); // as the arrows go
  useFrame(() => {
    const text = String(nextBars(song, now, AHEAD).into), style = strip.current?.style;
    if (style && style.getPropertyValue("--into") !== text) style.setProperty("--into", text);
  });
  return (
    <div className="road next" ref={strip}>
      <Drawing moves={() => [now.beat(), nextBars(song, now, AHEAD).into]} draw={(c, w, h) => {
        const { into, bars } = nextBars(song, now, AHEAD), wide = w / AHEAD;
        let before = barAt(song, now.beat());
        c.font = `${letters.normal} 12px ${letters.font}`;
        bars.forEach(({ bar, goes, waits }, i) => {
          const x = (i + 1 - into) * wide, section = song.sections.find((s) => s.bar + 1 === bar);
          c.strokeStyle = c.fillStyle = colours.ink;
          c.globalAlpha = goes || section ? 0.5 : 0.14; // no brighter where it goes back: the bright line at the left means now
          c.setLineDash(waits ? [4, 3] : []);
          c.beginPath();
          c.moveTo(x + 0.5, 0);
          c.lineTo(x + 0.5, h);
          c.stroke();
          c.globalAlpha = 1;
          if (goes) c.fillText(`${bar > before ? "On" : "Back"} to ${bar}`, x + 6, 13);
          else {
            c.fillStyle = colours.dim;
            c.fillText(String(bar), x + 6, 13);
            c.fillStyle = colours.ink;
            if (section) c.fillText(section.name, x + 28, 13);
          }
          before = bar;
        });
        c.setLineDash([]);
        c.fillStyle = now.silent === undefined ? colours.ink : colours.dim;
        c.fillRect(0, 0, 2, h);
      }} />
      <div role="group" aria-label="The next 8 bars" {...arrows}>
        {across.map((c) => {
          const track = drawn(song).find((t) => t.id === c.track);
          return <div key={c.id} className={"landing" + (c.long ? " lasts" : "") + (c.on ? " on" : "")} style={{ "--bar": c.at, "--long": c.long, "--line": c.line, right: c.end } as CSSProperties}><WaitingLabel who={c.who} text={c.text} track={track?.colour} lasts={!!c.long} onPress={() => onOpen(c.id)} /></div>;
        })}
      </div>
      {(paused || hidden.length > 0) && <div className="road-end">
        {paused && <span className="paused" ref={note}>Paused. These land once you press Play.</span>}
        {hidden.length > 0 && <WaitingLabel text={`${hidden.length} more`} onPress={() => onOpen(hidden[0]!.id)} />}
      </div>}
    </div>
  );
}
