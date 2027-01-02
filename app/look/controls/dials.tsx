import { hinted, hintOn } from "../hinted.ts";
import { createContext, useContext, useId, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode, type RefObject } from "react";
import { useFrame } from "../clock.ts";
import { arrivesAt, backLine, comingAloud, comingLine, heardBeside, aloud, heardReads, untilLine, isOff, middle, moverLine, nowWords, movedNow, reads, settled, useDial, type Arriving, type Back, type Mover, type Named, type Setting } from "../dial.ts";
import { EMPTY, falls, gone } from "../falls.ts";
import { useSelect } from "../several.ts";
import { Mark, type Person } from "../who.tsx";
import { BackButton, Rename, useBackMenu, type MenuItem } from "./basic.tsx";

/** What a meter reads now, 0 to 1. Read on every frame, so it never goes through React. */
export type Meter = () => number;
export { gone };

// A knob turns from 7 o'clock to 5 o'clock.
const FIRST = -135, SWEEP = 270;
const point = (r: number, turn: number) => {
  const a = ((FIRST + SWEEP * turn) * Math.PI) / 180;
  return `${(50 + r * Math.sin(a)).toFixed(2)} ${(50 - r * Math.cos(a)).toFixed(2)}`;
};
const arc = (r: number, a: number, b: number) => {
  const [x, y] = a < b ? [a, b] : [b, a];
  return y - x < 0.002 ? "" : `M${point(r, x)}A${r} ${r} 0 ${(y - x) * SWEEP > 180 ? 1 : 0} 1 ${point(r, y)}`;
};

/** The names of the song's macros. The window gives them: what one of them moves is "Mapped", and anything else "moved by". */
export const MappedNames = createContext<ReadonlySet<string>>(new Set());
function useMapped<T extends Setting>(s: T): T {
  const names = useContext(MappedNames);
  return s.movedBy && names.has(s.movedBy) ? { ...s, mapped: true } : s;
}

/** While choosing what to connect: it can be, it can't, or it will be when the pointer is let go. */
export type Picked = "can" | "cannot" | "over";
/** What the knobs inside are for whoever is choosing, by their names. A patch says it for the knobs on its boxes. */
export const PickIn = createContext<((knob: string) => Picked | undefined) | undefined>(undefined);

export interface KnobProps extends Setting {
  size?: "small" | "normal" | "large" | "row"; // on a node, on its own, big, and lying in a row with its words beside it
  naming?: ReactNode; // what stands as its name, such as a button that opens something
  centre?: boolean; // zero is in the middle
  ramp?: { to: number; text: string }; // "to 90 %, 3 bars left"
  changed?: { by: Person; what: string }; // someone else set it, a moment ago. `what`: the line about that
  pick?: Picked; // while choosing what to connect
  menu?: MenuItem[]; // on Cmd+Enter or a right-click
  onRename?: (name: string | undefined) => string | void | Promise<string | void>; // while it's being renamed where it stands. Answer with what's wrong, if anything
  select?: string; // what it's selected by, with others: see several.ts
}

/** "A": its automation is off, where there's no room for the words. */
const OffMark = ({ setting }: { setting: Setting }) => <span className="off-mark" aria-hidden data-hint={reads(setting)}>A</span>;
/** Something else has this setting. It stands where the "A" does, and in its place while it's so. */
/** What a macro moves. */
export const Wave = () => <span className="wave" aria-hidden><svg viewBox="0 0 16 16"><path d="M2.5 8C4 4 6.5 4 8 8s4 4 5.5 0" /></svg></span>;
/** Draws where other things have it now, on every frame and never through React. `draw` gets nothing while it's where it was
 *  left, and as `at` where a ramp, a player or a curve has it, which `live` alone doesn't say. */
function useLive(s: Setting, turning: boolean, draw: (live: number | undefined, at: number | undefined) => void) {
  const step = () => {
    const at = s.at?.();
    draw(at ?? (turning && s.at ? undefined : s.live), at);
  };
  useFrame(step);
  useLayoutEffect(step); // what a render has just put there may be another
}
/** What pointing says of one that a cable moves: "Mapped: Energy, now 2.1 kHz", with `also` before it, such as what waits.
 *  New numbers at most twice a second, so they can be read. Nothing for a screen reader, which would hear them all the time. */
function useNow(s: Setting, turning: boolean) {
  const was = useRef<{ words: string; since: number } | null>(null);
  return (swing: readonly [number, number] | undefined, also?: string) => {
    const by = s.movedBy ? `${s.mapped ? "Mapped:" : "Moved by"} ${s.movedBy}` : s.cabled?.by, time = performance.now(), last = was.current;
    let now = swing && !turning ? nowWords(s, swing) : undefined;
    if (!now) was.current = null;
    else if (!last || time - last.since >= 500) was.current = { words: now, since: time };
    else now = last.words;
    const before = also ?? by;
    if (!now || !before) return now;
    return before.endsWith(".") ? `${before} Now${now.slice(3)}` : `${before}, ${now}`;
  };
}
/** Who a ramp is by, and how long it still takes. The window gives it, because the controls know neither people nor bars. */
export const Movers = createContext<(m: Mover) => Pick<Named, "who" | "left">>(() => ({}));
/** What has it now. That's another a few times in a ramp, not on every frame, so it can go through React. */
function useMover(s: Setting, turning: boolean) {
  const [now, set] = useState<Named>(), was = useRef(""), names = useContext(Movers);
  const step = () => {
    const m = !turning && s.at?.() !== undefined ? s.mover?.() : undefined, { ends: _, ...next } = m ? { ...m, ...names(m) } : ({} as Named), is = m ? JSON.stringify(next) : "";
    if (is === was.current) return;
    was.current = is;
    set(m && next);
  };
  useFrame(step);
  useLayoutEffect(step);
  return now;
}
/** Whose a change that waits is, and when it lands, by its number. The window gives it. Nothing for one that isn't on its way. */
export const Arrivals = createContext<(change: number) => Pick<Arriving, "who" | "when"> | undefined>(() => undefined);
/** What it's going to be. Not under a hand: that comes after. */
export function useComing(s: Pick<Setting, "coming">, turning = false) {
  const [now, set] = useState<Arriving>(), was = useRef(""), find = useContext(Arrivals);
  const step = () => {
    const c = turning ? undefined : s.coming?.(), by = c && find(c.change), next = c && by && { ...c, ...by }, is = next ? JSON.stringify(next) : "";
    if (is === was.current) return;
    was.current = is;
    set(next);
  };
  useFrame(step);
  useLayoutEffect(step);
  return now;
}
/** Nearer than this there's no room for dashes, so only the tick shows. */
const CLOSE = 0.08;

/** While a ramp is on its way. What's only connected, such as a macro, isn't that. */
function useRamping(s: Setting, turning: boolean) {
  const has = useMover(s, turning);
  return has?.does === "ramp" && has.on;
}
/** A setting's number where it stands apart from its control, such as beside a name: what's heard while something else moves it,
 *  bright. For the eye only: its control says it. */
export function HeardNumber(s: Setting) {
  const ref = useRef<HTMLSpanElement>(null), running = useRunning(s);
  useLive(s, false, (_, at) => {
    const words = running(at);
    rewrite(ref.current, words ?? s.text);
    flag(ref.current, "data-moving", words !== undefined);
  });
  return <span ref={ref} className="dim heard-number" aria-hidden>{s.text}</span>;
}
/** The line under such a control: what moves it, as far as that's known, and while something does, where it was left. */
export function LeftAt(s: Setting) {
  const { mapped } = useMapped(s);
  const ref = useRef<HTMLSpanElement>(null), by = s.movedBy && !s.back ? (mapped ? `Mapped: ${s.movedBy}` : `Moved by ${s.movedBy}`) : undefined, left = `left at ${s.text}`;
  const rest = by ?? `Left at ${s.text}`;
  useLive(s, false, (_, at) => {
    rewrite(ref.current, at === undefined ? rest : by ? `${by}, ${left}` : rest);
    flag(ref.current, "hidden", at === undefined && !by);
  });
  return <span ref={ref} className="dim" aria-hidden hidden={!by}>{rest}</span>;
}
/** At a knob's top right: an agent's shape for its ramp, "A" once that has left its automation off, and otherwise the wave. */
function Has({ m }: { m?: Named }) {
  if (m?.does !== "ramp" || (!m.who && m.on)) return <Wave />;
  if (!m.on && m.curved) return <span className="off-mark now" aria-hidden>A</span>;
  return m.who ? <span className="by"><Mark who={m.who} /></span> : <Wave />;
}
/** The words for where it is, as they're shown: at most 10 new ones a second, so they can be read, and once they've stood
 *  still for half a second without end zeros. Nothing while it's where it was left. */
function useRunning(s: Setting) {
  const was = useRef<{ words: string; since: number } | null>(null);
  return (at: number | undefined) => {
    if (at === undefined || !s.says) return void (was.current = null);
    const words = s.says(at), now = performance.now(), last = was.current;
    if (!last || (words !== last.words && now - last.since >= 100)) return (was.current = { words, since: now }).words;
    return words === last.words && now - last.since >= 500 ? settled(words) : last.words;
  };
}
/** Changes the words React put there, in its own text node, or React loses hold of it. */
const rewrite = (e: Element | null, words: string) => { const text = e?.firstChild; if (text && text.nodeValue !== words) text.nodeValue = words; };
const flag = (e: Element | null, name: string, on: boolean) => { if (e && e.hasAttribute(name) !== on) e.toggleAttribute(name, on); };
/** Writes it only if it's another, so one that stands still changes nothing. */
const put = (e: Element | null, name: string, text: string) => { if (e && e.getAttribute(name) !== text) e.setAttribute(name, text); };

/** `words` are what a screen reader is told of it and what pointing shows. With `now`, pointing shows that instead: it
 *  changes all the time, so it isn't read aloud. */
function pointed(e: Element, words: string | undefined, now: string | undefined) {
  if (now === undefined) return hintOn(e, words);
  if (words) put(e, "aria-description", words);
  else e.removeAttribute("aria-description");
  put(e, "data-hint", now);
}

/** "Type a value…" in its menu, where there's something to type: after "Rename" if there is one, otherwise first. */
function withTyping(s: Setting, items: MenuItem[] | undefined, open: () => void) {
  if (!s.onType || s.disabled) return items;
  const all = items ?? [], at = all.findIndex((m) => m.name === "Rename") + 1;
  return [...all.slice(0, at), { name: "Type a value…", keys: "↩", onPress: open }, ...all.slice(at)];
}

/** As Delete does, for one that has somewhere it started. */
const backToStart = (s: Setting) => {
  // One that's left there and heard elsewhere, under automation or a fade, goes back too.
  if (s.start === undefined || (s.value === s.start && s.at?.() === undefined)) return;
  s.onTurn(s.start);
  s.onDone?.(s.start);
};

/** Solid arc: where it was left. Thin arc: how far other things have moved it. The hand points at what's heard. */
export function Knob(given: KnobProps) {
  const p = useMapped(given), { size = "normal", value } = p, moved = useRef<SVGPathElement>(null), hand = useRef<SVGPathElement>(null);
  const dial = useDial(p, { along: "up", reach: 160 }), pick = useContext(PickIn), has = useMover(p, dial.turning), coming = useComing(p, dial.turning), said = useId();
  const nowOf = useNow(p, dial.turning);
  const dashes = useRef<SVGPathElement>(null), tick = useRef<SVGPathElement>(null), whole = useRef<HTMLDivElement>(null), face = useRef<HTMLDivElement>(null), number = useRef<HTMLSpanElement>(null), running = useRunning(p);
  const several = useSelect(p.select, dial.props, () => backToStart(p), withTyping(p, p.disabled ? undefined : p.menu, dial.startTyping), p.disabled);
  const { props: opens, menu } = useBackMenu(p.name, several.items, p.back);
  const small = size === "small", row = size === "row", off = isOff(p);
  // A ramp or a player that's running is what's said. Once it's done, that it's off or held.
  const roomy = size === "large" || row, mapped = p.movedBy && (movedNow(has) || !p.mapped ? `Moved by ${movedNow(has) ?? p.movedBy}` : `Mapped: ${p.movedBy}`);
  const full = p.ramp?.text ?? (has && roomy ? moverLine(has) : undefined) ?? (coming && roomy ? comingLine(coming) : undefined) ?? mapped ?? (p.back && !small ? (!off ? "Overridden" : p.back.again ? `Automation back ${p.back.again}` : "Automation off") : undefined);
  // In a row there's one short line. The face has the shape of whoever's fade it is.
  const note = row && (p.ramp || has?.does === "ramp" || (!has && coming)) ? /* who is in the hint */ full?.replace(/^[^:]+: /, "").replace(/\sleft$/, "") : full;
  useLive(p, dial.turning, (there = value, at) => {
    // A cable's part is in the hand, and the thin arc covers all it swings over. The number stays.
    const swing = p.cabled?.at(), live = swing ? middle(swing, p.notches) : there;
    const [from, to_] = swing && !p.notches ? [Math.min(value, swing[0]), Math.max(value, swing[1])] : [value, live];
    put(moved.current, "d", to_ - from > 0.004 || from - to_ > 0.004 ? arc(37, from, to_) : "");
    put(hand.current, "d", `M${point(12, live)}L${point(29, live)}`);
    // While something else has it, the solid arc is at the waiting value already.
    const to = coming && at === undefined ? arrivesAt({ value, live }, coming) : undefined;
    put(dashes.current, "d", to !== undefined && Math.abs(to - live) >= CLOSE ? arc(52, live, to) : "");
    put(tick.current, "d", to !== undefined ? `M${point(46, to)}L${point(58, to)}` : "");
    // A hand that has it is what moves it, also before it has turned.
    // What waits, moves it or has a hand on it is shown, and not that it was just changed.
    const fresh = !!p.changed && !coming && !p.ramp && !dial.turning && at === undefined;
    flag(whole.current, "data-changed", fresh);
    // By another attribute, as the label is also how a knob is found.
    if (fresh) put(face.current, "aria-labelledby", said);
    else face.current?.removeAttribute("aria-labelledby");
    const away = at !== undefined && !dial.turning, title = away ? (coming ? untilLine(p, has) : heardReads(p, has, true)) : coming ? `${reads(p)}, ${comingLine(coming)}` : off ? reads(p) : undefined;
    const stands = running(at) ?? p.text;
    rewrite(number.current, stands);
    put(face.current, "data-value", stands);
    flag(number.current, "data-moving", at !== undefined);
    flag(whole.current, "data-moving", away);
    put(face.current, "aria-valuetext", spoken(away ? heardReads(p, has) : reads(p), coming));
    // A small knob in the graph has no words for what moves it, so a screen reader is told here.
    if (face.current) pointed(face.current, title ?? (p.movedBy ? undefined : p.cabled?.by), nowOf(swing, title));
  });
  return (
    <div ref={whole} data-watch={p.cabled?.of} className={`knob ${size}${dial.turning ? " turning" : ""}`} data-pick={p.pick ?? pick?.(p.name)} data-disabled={p.disabled || undefined} {...several.attrs}>
      <div ref={face} className="face" {...several.props} {...opens}>
        <svg viewBox="0 0 100 100" aria-hidden>
          <path className="track" d={arc(44, 0, 1)} />
          <path className="value" d={arc(44, p.centre ? 0.5 : 0, value)} />
          <path ref={dashes} className="dashes" />
          <path ref={tick} className="tick" />
          {p.ramp && <path className="ramp" d={arc(44, value, p.ramp.to)} />}
          <circle className="cap" cx="50" cy="50" r="33" />
          <path ref={moved} className="live" />
          <path ref={hand} className="hand" />
          {p.ramp && <path className="target" d={`M${point(38, p.ramp.to)}L${point(50, p.ramp.to)}`} />}
        </svg>
        {p.changed && <span className="by changed" data-hint={p.changed.what} aria-hidden><Mark who={p.changed.by} /></span>}
        {(small || row) && off && <OffMark setting={p} />}
        {p.at && <Has m={has} />}
      </div>
      {p.onRename ? <Rename label={`Name of ${p.name}`} name={p.name} onDone={p.onRename} /> : p.naming ? <div className="name">{p.naming}</div> : <span className="name" aria-hidden>{p.name}</span>}
      {dial.typing ? <Type setting={p} close={dial.stopTyping} /> : <span ref={number} className="reads" aria-hidden>{p.text}</span>}
      {/* "Moved by" has room for who has it, so nothing below shifts. Under a large knob the macro keeps the room. */}
      {(note || row) && <span className={p.movedBy ? "note moved" : "note"} data-hint={full}>{note}</span>}
      {p.back && !small && !row && <Way setting={p} back={p.back} home=".knob" />}
      {p.changed && <span id={said} hidden>{`${p.name}, just changed by ${p.changed.by.name}`}</span>}
      {menu}
    </div>
  );
}

/** "Turn back on", or "Back to 35 %", under a control with room for it. */
function Way({ setting, back, home }: { setting: Setting; back: Back; home: string }) {
  const words = back.held === undefined ? "Re-enable" : backLine(back);
  return <BackButton name={`${words}: ${setting.name}`} words={words} back={back} home={home} />;
}

/** A setting that isn't turned, such as which recording plays: its name and what's in it, where a knob would be. `size`: as the knobs beside it. */
export function Holds({ name, text, size = "normal" }: { name: string; text: string; size?: KnobProps["size"] }) {
  return <div className={`knob holds ${size}`}><span className="name">{name}</span><span className="reads">{text}</span></div>;
}

/** `back`: puts the keyboard back, when it isn't a dial. */
export function Type({ setting, close, back, first }: { setting: Setting; close: () => void; back?: () => void; first?: string }) { // `first`: what has been typed already
  // What's heard stands in it, also while a ramp or a curve has it elsewhere than where it was left.
  const [stands] = useState(() => { const at = setting.at?.(); return at !== undefined && setting.says ? setting.says(at) : (setting.onType?.opens ?? setting.text); });
  const [text, setText] = useState(first ?? stands);
  const [problem, setProblem] = useState<string>();
  const box = useRef<HTMLInputElement>(null);
  const leave = () => {
    const dial = box.current?.closest(".knob, .level, .amount, .drag-number")?.querySelector<HTMLElement>("[role=slider]");
    close();
    back ? back() : dial?.focus();
  };
  return (
    <span className="typing">
      <input ref={box} autoFocus aria-label={`${setting.name}, type a value`} aria-invalid={problem ? true : undefined} value={text}
        onFocus={(e) => first === undefined && e.target.select()} onChange={(e) => setText(e.target.value)} onBlur={close}
        onKeyDown={(e) => {
          e.stopPropagation();
          // Taken here, or a list that the field stands in would close too.
          if (e.key === "Escape") { e.preventDefault(); leave(); }
          if (e.key !== "Enter") return;
          // Nothing typed sets nothing: what's shown is rounded, and would move it a little.
          const wrong = text === stands ? undefined : setting.onType?.(text, stands);
          if (wrong) setProblem(wrong);
          else leave();
        }} />
      {problem && <span className="problem" role="alert">{problem}</span>}
    </span>
  );
}

/** Moves a bar and its peak without React. `ref` goes on the element holding `.fill` and `.peak`. */
export function useMeter(ref: RefObject<HTMLElement | null>, meter: Meter | undefined) {
  const shown = useRef(EMPTY);
  // Only when it reads differently from what's there, which a render may have put there. So one that stands still changes nothing.
  const write = (name: string, v: number) => { const { style } = ref.current!, text = v.toFixed(4); if (style.getPropertyValue(name) !== text) style.setProperty(name, text); };
  useFrame(() => {
    // Muted, or nobody can read it: what was there isn't fallen from later.
    if (!meter || meter === gone) shown.current = EMPTY;
    if (!meter || !ref.current) return;
    if (meter !== gone) shown.current = falls(shown.current, Math.max(0, Math.min(1, meter())), performance.now());
    write("--now", shown.current.bar);
    write("--peak", shown.current.peak);
  });
}

/** What's read aloud, with what's coming after it. It says nothing that changes from bar to bar. */
const spoken = (words: string, coming?: Arriving) => (coming ? `${words}${words.endsWith(".") ? "" : "."} ${comingAloud(coming)}` : words);

/** Puts the mark for it on a level or an amount: `--live`, and `data-live` while there is one. And the number that's heard in
 *  the bubble, with where it was left. The same for what's coming: `--heard` and `--to`, and `data-coming`. */
function useMark(ref: RefObject<HTMLElement | null>, s: Setting, turning: boolean, bubble: RefObject<HTMLElement | null>, running: ReturnType<typeof useRunning>) {
  const has = useMover(s, turning), coming = useComing(s, turning), nowOf = useNow(s, turning);
  useLive(s, turning, (there, at) => {
    const e = ref.current;
    if (!e) return;
    // The line is at the middle of what a cable swings it over, and a bar covers all of it. The number stays.
    const swing = s.cabled?.at(), mid = swing && middle(swing), away_ = mid !== undefined && Math.abs(mid - s.value) > 0.004, wide = !!swing && swing[1] - swing[0] > 0.004;
    const live = swing ? (away_ || wide ? mid : undefined) : there;
    flag(e, "data-swing", wide);
    if (wide) for (const [name, x] of [["--least", swing[0]], ["--most", swing[1]]] as const) if (e.style.getPropertyValue(name) !== x.toFixed(4)) e.style.setProperty(name, x.toFixed(4));
    const away = at !== undefined && !turning, words = running(at);
    // "-12.4 dB, left at -8 dB", and then whatever else is said of it.
    const later = coming ? `, ${comingLine(coming)}` : "";
    const stands = (words === undefined ? reads(s) : away ? words + heardBeside(s, has) : words) + later;
    // Pointing adds where a cable has it now, in the bubble and in the bar at the bottom.
    const now = nowOf(swing);
    rewrite(bubble.current, now === undefined ? stands : `${stands}, now ${now.slice(Math.max(now.lastIndexOf("now "), now.lastIndexOf("Now ")) + 4)}`);
    // An amount with its words under it has no bubble.
    const hint = !bubble.current && later ? reads(s) + later : undefined;
    pointed(e, hint, now);
    put(e, "data-value", words ?? s.text);
    put(e, "aria-valuetext", spoken(away ? heardReads(aloud(s), has) : reads(aloud(s)), coming));
    const from = live ?? s.value, to = coming && at === undefined ? arrivesAt({ value: s.value, live: from }, coming) : undefined;
    if (to === undefined) e.removeAttribute("data-coming");
    else {
      put(e, "data-coming", Math.abs(to - from) < CLOSE ? "near" : to > from ? "up" : "down");
      for (const [name, x] of [["--heard", from], ["--to", to]] as const) if (e.style.getPropertyValue(name) !== x.toFixed(4)) e.style.setProperty(name, x.toFixed(4));
    }
    if (live === undefined) { if (e.dataset.live !== undefined) delete e.dataset.live; return; }
    const text = live.toFixed(4);
    if (e.style.getPropertyValue("--live") !== text) e.style.setProperty("--live", text);
    if (e.dataset.live === undefined) e.dataset.live = "";
  });
}
/** A hollow handle is where it was left, and not what's heard. A hand that has it makes it solid. */
const hollow = (s: Setting) => (s.movedBy ? " hollow" : "");

/** A track's level and what's sounding, in one. The colour is the sound, the pale handle is the level. Without a `meter`
 *  nobody knows what's sounding, so it's a line and not an empty well, which would say that nothing is. */
export function Level({ along = "up", meter, muted, clipped, onSeen, menu: items, noMark, select, ...given }: Setting & {
  select?: string; // see several.ts
  along?: "up" | "right";
  menu?: MenuItem[];
  noMark?: boolean; // what's round it says it's off, such as a strip in Clips with its button
  meter?: Meter;
  muted?: boolean;
  clipped?: boolean; // Master has been over 0 dB. It stays until it's pressed
  onSeen?: () => void;
}) {
  const ref = useRef<HTMLDivElement>(null), s = useMapped<Setting>(given);
  const dial = useDial(s, { along, reach: "itself" });
  const several = useSelect(select, dial.props, () => backToStart(s), withTyping(s, items, dial.startTyping), s.disabled);
  const { props: opens, menu } = useBackMenu(s.name, several.items, s.back);
  useMeter(ref, muted ? undefined : meter);
  const ramping = useRamping(s, dial.turning);
  const bubble = useRef<HTMLSpanElement>(null), running = useRunning(s);
  // Lying down it takes room from the level, so it comes only once no hand or ramp has it: nothing moves under a hand.
  const mark = !noMark && isOff(s) && (along === "up" || (!dial.turning && !ramping));
  useMark(ref, s, dial.turning, bubble, running);
  return (
    <div data-watch={s.cabled?.of} className={`level ${along}${meter ? "" : " unmetered"}${muted ? " muted" : ""}${hollow(s)}${dial.turning ? " turning" : ""}${mark ? " marked" : ""}`} {...several.attrs}>
      {mark && <OffMark setting={s} />}
      <div ref={ref} className="slot" style={{ "--at": s.value } as CSSProperties} {...several.props} {...opens}>
        <span className="well">{!muted && <><i className="fill" /><i className="peak" /></>}</span>
        <i className="dashes" />
        <i className="tick" />
        <i className="swing" />
        <i className="live" />
        <i className="handle" />
        <span ref={bubble} className="bubble" aria-hidden>{reads(s)}</span>
      </div>
      {menu}
      {clipped && <button type="button" className="clipped" onClick={onSeen} aria-label={`Clipped: ${s.name}. Clear the mark`}>Clipped</button>}
      {dial.typing && <Type setting={s} close={dial.stopTyping} />}
    </div>
  );
}

/** A signed amount with zero in the middle: pan, or how far one thing moves another. `text` such as "+7 semitones". */
export function Amount({ ends, showText = true, menu: items, select, ...given }: Setting & { ends?: [string, string]; showText?: boolean; menu?: MenuItem[]; select?: string }) {
  const s = useMapped<Setting>(given);
  const ref = useRef<HTMLDivElement>(null), dial = useDial({ start: 0.5, ...s }, { along: "right", reach: "itself" });
  const several = useSelect(select, dial.props, () => backToStart({ start: 0.5, ...s }), withTyping(s, items, dial.startTyping), s.disabled);
  const { props: opens, menu } = useBackMenu(s.name, several.items, s.back);
  // With its words under it, as a send, they say it. A pan has no room, and gets the "A" as a level does.
  const ramping = useRamping(s, dial.turning), mark = !showText && isOff(s) && !dial.turning && !ramping;
  const bubble = useRef<HTMLSpanElement>(null), running = useRunning(s);
  useMark(ref, s, dial.turning, bubble, running);
  return (
    <div data-watch={s.cabled?.of} className={"amount" + hollow(s) + (dial.turning ? " turning" : "") + (mark ? " marked" : "")} {...several.attrs}>
      {mark && <OffMark setting={s} />}
      <div ref={ref} className="slot" style={{ "--at": s.value, "--low": Math.min(0.5, s.value), "--high": Math.max(0.5, s.value) } as CSSProperties} {...several.props} {...opens}>
        <span className="well"><i className="fill" /><i className="zero" /></span>
        <i className="dashes" />
        <i className="tick" />
        <i className="swing" />
        <i className="live" />
        <i className="handle" />
        {!showText && <span ref={bubble} className="bubble" aria-hidden>{reads(s)}</span>}
      </div>
      {ends && <span className="ends" aria-hidden><span>{ends[0]}</span><span>{ends[1]}</span></span>}
      {dial.typing ? <Type setting={s} close={dial.stopTyping} /> : showText && <span className="reads" aria-hidden>{s.text}</span>}
      {showText && s.back && <><span className="note">{s.back.held === undefined ? "Automation off" : "Overridden"}</span><Way setting={s} back={s.back} home=".amount" /></>}
      {menu}
    </div>
  );
}

/** Something to read, not to move: how far a limiter turns down, a node's own reading, loudness against its aim. */
export function Reading({ name, text, says, meter, value, was, from = "left", bare }: {
  name: string;
  text?: string;
  says?: () => string; // instead of `text`, for words that change by themselves
  bare?: boolean; // there's nothing to measure, so no bar
  meter?: Meter; // moves by itself
  value?: number; // or stands still
  was?: { at: number; text: string }; // the earlier value, as a mark
  from?: "left" | "right";
}) {
  const ref = useRef<HTMLDivElement>(null), words = useRef<HTMLElement>(null);
  useMeter(ref, meter);
  const write = () => { const now = says?.(); if (now !== undefined && words.current && words.current.textContent !== now) words.current.textContent = now; };
  useFrame(write);
  useLayoutEffect(write);
  return (
    <div className="reading">
      <span className="words"><span>{name}</span>{says ? <b ref={words} /> : text && <b>{text}</b>}{was && <span className="dim">was {was.text}</span>}</span>
      {!bare && <div ref={ref} className={"well " + from} style={{ "--now": value ?? 0, "--was": was?.at } as CSSProperties} aria-hidden>
        <i className="fill" />
        {meter && <i className="peak" />}
        {was && <i className="was" />}
      </div>}
    </div>
  );
}

/** So far is a press still a click, which opens it for typing. */
const CLICK = 4;

/** A number for a narrow line, where a knob is too tall. Up or down on it drags it, with Shift to round values, with Cmd finely, and the arrows move it. A
 *  click, Return or a typed digit opens it for typing. It's read out by `name`, which isn't written on it. */
export function DragNumber(s: Setting) {
  const dial = useDial(s, { along: "up", reach: 400 }), press = useRef<{ y: number; dragged: boolean }>(undefined);
  const [first, type] = useState<string>();
  const open = (digit?: string) => { type(digit); dial.startTyping(); };
  const { onPointerDown, onPointerMove, onKeyDown } = dial.props;
  return (
    <span className={"drag-number" + (dial.turning ? " turning" : "")}>
      <span {...dial.props}
        onPointerDown={(e) => { press.current = { y: e.clientY, dragged: false }; onPointerDown(e); }}
        onPointerMove={(e) => {
          const p = press.current;
          if (!p || (!p.dragged && Math.abs(e.clientY - p.y) < CLICK)) return;
          p.dragged = true;
          onPointerMove(e);
        }}
        onClick={() => { const p = press.current; press.current = undefined; if (p && !p.dragged && !s.disabled && s.onType) open(); }}
        onKeyDown={(e) => {
          if (!s.disabled && s.onType && /^[0-9.,]$/.test(e.key) && !e.metaKey && !e.ctrlKey && !e.altKey) { e.preventDefault(); e.stopPropagation(); return open(e.key); }
          if (e.key === "Enter") type(undefined);
          onKeyDown(e);
        }}>{s.text}</span>
      {dial.typing && <Type setting={s} first={first} close={dial.stopTyping} />}
    </span>
  );
}

/** The top edge of a part of the window that can be made taller. Put it first in that part. */
export function Edge(s: Omit<Setting, "live" | "movedBy" | "onType"> & { reach: number }) { // `reach`: pixels from the lowest to the tallest
  const dial = useDial(s, { along: "up", reach: s.reach });
  return <div className={"edge" + (dial.turning ? " turning" : "")} {...dial.props} data-value={undefined} {...hinted("Drag to make it taller. Double-click puts it back")}><i /></div>;
}
