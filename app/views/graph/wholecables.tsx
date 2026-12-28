// The cables of the whole song, and what lights up while a track or a macro is pointed at. Pointing changes only classes
// on what's drawn: nothing is measured or drawn again, however many tracks there are.
import { useEffect, useLayoutEffect, useRef, useState, type FocusEvent, type PointerEvent, type RefObject } from "react";
import { trackVars } from "../../look/index.ts";
import { heardAt, lineOf, listeners, type Channel, type Song } from "../model.ts";

interface Way { kind: "out" | "send" | "side"; from: string; to: string; d: string; colour?: number; idle?: boolean; waits?: boolean; end?: [number, number] }

/** It goes in the cards' parent. `channels`: the cards, Master last. `heard`: the tracks that sound goes through now. */
export function Cables({ song, channels, heard }: { song: Song; channels: readonly Channel[]; heard: ReadonlyMap<string, string> }) {
  const [ways, set] = useState<Way[]>([]), playing = [...heard.keys()].join();
  const svg = useRef<SVGSVGElement>(null);
  // The parent, as its ref isn't set yet when this first runs.
  const parent = () => svg.current!.parentElement!;
  useLayoutEffect(() => {
    const all = parent();
    const measure = () => set(find(all, song, channels, heard));
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(all);
    void document.fonts.ready.then(() => all.isConnected && measure());
    return () => watch.disconnect();
  }, [song.tracks, song.master, song.going, playing]);
  useLayoutEffect(() => light(parent()), [ways]);
  return (
    <svg ref={svg} className="song-cables" aria-hidden>
      {ways.map((w, i) => (
        <g key={i} style={w.colour === undefined ? undefined : trackVars(w.colour)}>
          <path className={w.kind + (w.idle ? " idle" : "") + (w.waits ? " waits" : "")} data-a={w.from} data-b={w.to} d={w.d} />
          {w.end && <circle data-a={w.from} data-b={w.to} cx={w.end[0]} cy={w.end[1]} r={3} />}
        </g>
      ))}
    </svg>
  );
}

const SEND = 6;

/** Where every cable goes, from where the cards are. */
function find(all: HTMLElement, song: Song, channels: readonly Channel[], heard: ReadonlyMap<string, string>): Way[] {
  // Master stands under the hubs, so that what goes straight to it passes below them.
  const master = all.querySelector<HTMLElement>(":scope > .song-master"), hubs = [...all.querySelectorAll<HTMLElement>(":scope > .song-hubs")];
  if (master) master.style.marginTop = hubs.length ? `${Math.max(...hubs.map((h) => h.offsetHeight)) - 8}px` : "";
  const origin = all.getBoundingClientRect();
  const box = (e: Element) => { const r = e.getBoundingClientRect(); return { left: r.left - origin.left, right: r.right - origin.left, top: r.top - origin.top, bottom: r.bottom - origin.top }; };
  const columns = [all.querySelector<HTMLElement>(":scope > .song-rows")!, ...hubs, ...(master ? [master] : [])];
  const places = columns.map(box), cards = new Map<string, { card: HTMLElement; column: number; name: ReturnType<typeof box>; box: ReturnType<typeof box> }>();
  columns.forEach((column, i) => {
    for (const card of column.querySelectorAll<HTMLElement>(":scope > .song-card")) cards.set(card.dataset.track!, { card, column: i, name: box(card.querySelector(".song-head > .track-name")!), box: box(card) });
  });
  const by = new Map(channels.map((t) => [t.id, t])), waits = (t?: Channel) => !!(t?.coming?.whole || t?.leaving);
  const found: Way[] = [];
  let straight = 0;
  for (const t of channels) {
    const from = cards.get(t.id);
    if (!from) continue;
    // With no output, a send is all that's heard of it, so it's drawn as one.
    const output = t.goes?.some((g) => !g.send);
    for (const g of t.goes ?? []) {
      const send = !!g.send && !!output;
      const to = cards.get(g.to);
      if (!to) continue;
      const hub = from.column > 0, y = (from.name.top + from.name.bottom) / 2, end = hub ? from.box.right : places[0]!.right;
      const x = to.box.left, at = (to.name.top + to.name.bottom) / 2 + (send ? 7 : 0);
      // A send leaves a few pixels under the output and runs beside it, so that both can be followed.
      const out = send ? y + SEND : y;
      let d = `M${hub ? from.box.right : from.name.left + 20} ${out}H${end}`;
      const between = places.slice(from.column + 1, to.column), under = Math.max(0, ...between.map((p) => p.bottom));
      if (between.length && y < under) {
        const gap = under + 13 + ((straight++ % 7) - 3) * 4, first = between[0]!.left, last = between[between.length - 1]!.right;
        d += `C${end + 40} ${out} ${first - 50} ${gap} ${first} ${gap}H${last}C${last + 24} ${gap} ${x - 24} ${at} ${x} ${at}`;
      } else {
        const pull = Math.max(30, Math.min(60, Math.abs(x - end) / 2));
        d += `C${end + pull} ${out} ${x - pull} ${at} ${x} ${at}`;
      }
      found.push({ kind: send ? "send" : "out", from: t.id, to: g.to, d, colour: t.colour, idle: !heard.has(t.id), waits: waits(t) || waits(by.get(g.to)) });
    }
  }
  // Who listens to whom, from the name down the left edge and between the rows.
  let sides = 0;
  for (const t of channels) {
    const drawn = new Set<string>();
    for (const { at, hears } of listeners(t)) {
      for (const id of hears.from) {
        const of = heardAt(song, id).track, source = of && cards.get(of.id), node = lineOf(t, at);
        if (!of || of.id === t.id || !source || drawn.has(`${of.id} ${node}`)) continue;
        const device = cards.get(t.id)?.card.querySelector(`[data-node="${node}"], [data-holds~="${node}"]`);
        if (!device) continue;
        drawn.add(`${of.id} ${node}`);
        const q = box(device), x = 16 - (sides++ % 3) * 5, over = q.top - 4, down = q.left + 14;
        found.push({ kind: "side", from: of.id, to: t.id, colour: of.colour, idle: !heard.has(of.id), end: [down, q.top],
          d: `M${source.name.left} ${(source.name.top + source.name.bottom) / 2}H${x}V${over}H${down}V${q.top}` });
      }
    }
  }
  return found;
}

/** While a track is pointed at, its own cables stand out and the rest fade. Otherwise only the chosen one's sends do. */
function light(all: HTMLElement) {
  const { over, chosen } = all.dataset, at = over ?? chosen;
  all.classList.toggle("pointing", !!over);
  for (const e of all.querySelectorAll<SVGElement>(":scope > .song-cables [data-a]")) e.classList.toggle("near", e.dataset.a === at || e.dataset.b === at);
}

/** For the cards' parent: the track under the pointer, or else under the keyboard, and the macro. */
export function usePointing(content: RefObject<HTMLDivElement | null>, song: Song, selected: string | undefined, macroAt: (id: string) => HTMLElement | null | undefined) {
  const track = (on: EventTarget | null) => (on as Element | null)?.closest?.<HTMLElement>(".song-card")?.dataset.track;
  const pointed = useRef<{ under?: string; on?: string }>({});
  const show = () => {
    const all = content.current, over = pointed.current.under ?? pointed.current.on;
    if (!all) return; // a card with the keyboard is blurred while it goes
    if (over === undefined) delete all.dataset.over;
    else all.dataset.over = over;
    light(all);
  };
  useLayoutEffect(() => { content.current!.dataset.chosen = selected ?? ""; show(); });

  useEffect(() => {
    const macro = (at: EventTarget | Element | null) => song.macros.find((m) => macroAt(m.id)?.contains(at as globalThis.Node | null))?.id;
    let under: string | undefined; // the pointer. Without one, the macro the keyboard is on.
    const look = () => {
      const all = content.current;
      if (!all) return;
      const moving = new Set([under ?? macro(document.querySelector(":focus-visible"))].filter((id) => id !== undefined));
      for (const id of moving) song.macros.find((m) => m.id === id)?.movesMacros.forEach((other) => moving.add(other));
      const lit = new Set<Element>();
      for (const m of song.macros.filter((m) => moving.has(m.id))) for (const to of m.moves) {
        const t = to.track === "main" ? song.master : song.tracks.find((o) => o.id === to.track);
        const device = t && all.querySelector(`.song-card[data-track="${CSS.escape(to.track)}"] :is([data-node="${lineOf(t, to.node)}"], [data-holds~="${lineOf(t, to.node)}"])`);
        if (device) lit.add(device);
      }
      all.classList.toggle("macro", lit.size > 0);
      for (const e of all.querySelectorAll(".song-devices > :is([data-node], [data-holds])")) e.toggleAttribute("data-moved", lit.has(e));
    };
    const over = (e: globalThis.PointerEvent) => { under = macro(e.target); look(); };
    const out = (e: globalThis.PointerEvent) => { if (!e.relatedTarget) { under = undefined; look(); } }; // it left the window
    const focus = (e: globalThis.FocusEvent) => { if (macro(e.target)) under = undefined; look(); };
    const blur = (e: globalThis.FocusEvent) => { if (!e.relatedTarget) look(); };
    addEventListener("pointerover", over);
    addEventListener("pointerout", out);
    addEventListener("focusin", focus);
    addEventListener("focusout", blur);
    look();
    return () => {
      removeEventListener("pointerover", over);
      removeEventListener("pointerout", out);
      removeEventListener("focusin", focus);
      removeEventListener("focusout", blur);
    };
  }, [song.macros, song.tracks, song.master, macroAt]);

  return {
    onPointerOver: (e: PointerEvent) => { pointed.current.under = track(e.target); show(); },
    onPointerLeave: () => { pointed.current.under = undefined; show(); },
    onFocus: (e: FocusEvent) => { pointed.current.on = e.target.matches(":focus-visible") ? track(e.target) : undefined; show(); },
    onBlur: (e: FocusEvent) => { if (!e.currentTarget.contains(e.relatedTarget)) { pointed.current.on = undefined; show(); } },
  };
}
