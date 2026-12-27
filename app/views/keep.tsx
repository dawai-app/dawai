// The box under "Capture": how many bars, and where they go. It decides nothing: the song says what that
// would do, and why it didn't.
import { useEffect, useRef, useState } from "react";
import { Button, Choices, Field, Heading, PanelUnder, useFrame } from "../look/index.ts";
import { barAt } from "./bars.ts";
import { typed, type Act, type NotKept, type Now, type Song, type WouldKeep } from "./model.ts";

/** Why it was opened. `of`: to change that Capture, by its line in History. Without it, it's a new one.
 *  `newest`: the one being changed captured the newest bars, so it opens on those. `n`: a new one each time, so it
 *  starts over. `beside`: it was opened from a notice, so it stands where that was. */
export interface KeepAsked { n: number; bars: number; of?: string; newest?: true; beside?: true }

const HEARD = "Where I heard them", FROM = "From a bar";
const LENGTHS = ["4 bars", "8 bars", "16 bars"] as const;

export function KeepBox({ asked, under, song, now, act, onClose }: { asked: KeepAsked; under: HTMLElement; song: Song; now: Now; act: Act; onClose: () => void }) {
  const [v, set] = useState({ bars: String(asked.bars), where: HEARD as typeof HEARD | typeof FROM, from: String(song.bars + 1) });
  // The last answer stays until the next one is here, so the box doesn't jump about while a number is typed.
  // `gone`: the newest bars were chosen and have no place of their own, so there's no button to go back with.
  const [would, answer] = useState<WouldKeep & { gone?: boolean }>({});
  // A new one says what the bars would be, and the song plays on, so it asks again at every bar.
  const [bar, at] = useState(0);
  useFrame(() => { if (asked.of === undefined) at(barAt(song, now.beat())); });
  // The newest bars, chosen instead of the usual start.
  const [chosen, choose] = useState(!!asked.newest);
  const [no, refuse] = useState<Extract<NotKept, { refused: string }>>();
  const box = useRef<HTMLDivElement>(null), questions = useRef(0), edits = useRef(0), pressed = useRef(false), there = useRef(true), many = useRef(asked.bars);
  const bars = typed(v.bars), from = would.jumped || v.where === FROM ? typed(v.from) : undefined, what = { bars, from, of: asked.of, moment: would.moment, newest: chosen ? would.newest ?? true as const : undefined };
  if (Number.isInteger(bars) && bars >= 1) many.current = bars;
  useEffect(() => {
    there.current = true;
    const field = box.current!.querySelector("input");
    if (field) field.select();
    else box.current!.querySelector<HTMLElement>('[data-chosen="true"]')!.focus();
    return () => { there.current = false; };
  }, []);
  // Asked again when the song changes, because what's replaced may have.
  useEffect(() => {
    const mine = ++questions.current;
    void Promise.resolve(act.wouldKeep?.(what)).then((w) => {
      if (w?.says !== undefined && mine === questions.current) answer((old) => ({ jumped: old.jumped, newest: old.newest, moment: old.moment, ...w, gone: chosen && !!w.jumped }));
    });
  }, [bars, from, song, chosen, bar]);
  // The button has gone from under the keyboard.
  useEffect(() => { if (would.gone) [...box.current!.querySelectorAll("input")].at(-1)!.select(); }, [would.gone]);
  const change = (by: Partial<typeof v>) => { edits.current++; refuse(undefined); set({ ...v, ...by }); };
  // Another length has other newest bars, so it starts on the usual ones again.
  const length = (bars: string) => { choose(false); change({ bars }); };
  const other = () => { edits.current++; refuse(undefined); choose(!chosen); };
  const keep = () => {
    if (pressed.current) return; // held down, or pressed twice before the answer
    pressed.current = true;
    const at = edits.current;
    void Promise.resolve(act.keep(what)).then((no) => {
      pressed.current = false;
      if (!there.current) return;
      if (!no) onClose();
      else if ("place" in no) answer((w) => ({ ...w, jumped: true, moment: no.moment }));
      else if (at === edits.current) refuse(no);
    });
  };
  const title = asked.of !== undefined ? "Change what was captured" : would.jumped ? `Where should these ${many.current} bars go?` : "Capture";
  const under_ = (field: "bars" | "from") => (no?.field === field ? no.refused : undefined);
  return (
    <PanelUnder under={under} label={title} onClose={onClose}>
      {/* Enter in a field is Capture, and nothing more: the keyboard is back on the button by then, which it would press again. */}
      <div className="keep-box" ref={box} onKeyDown={(e) => { if (e.key === "Enter" && (e.target as Element).matches("input")) e.preventDefault(); }}>
        <Heading>{title}</Heading>
        {asked.of !== undefined
          ? <div aria-live="polite"><Field label="How many" unit="bars" value={v.bars} problem={under_("bars")} onChange={length} onEnter={keep} /></div>
          : <><p className="dim">Puts the last bars you heard into Song.</p><Choices label="How many" options={LENGTHS} value={`${v.bars} bars` as (typeof LENGTHS)[number]} onChoose={(to) => length(String(parseInt(to)))} />{under_("bars") && <p className="problem" role="alert">{under_("bars")}</p>}</>}
        {asked.of !== undefined && !would.jumped && <Choices label="Where they go" options={[HEARD, FROM] as const} value={v.where} onChoose={(where) => change({ where })} />}
        {(would.jumped || v.where === FROM) && <div aria-live="polite"><Field label="From bar" value={v.from} problem={under_("from")} onChange={(from) => change({ from })} onEnter={keep} /></div>}
        <p className="says" aria-live="polite">{no?.refused === would.says ? undefined : would.says /* it's said below, once */}{would.jumped && " The song jumped while you played, so they have no place of their own."}</p>
        {would.newest && !would.gone && <span className="newest"><Button kind="quiet" onPress={other}><span>{chosen ? `Start ${would.newest.starts}` : many.current === 1 ? "Use the newest bar" : `Use the newest ${many.current} bars`}</span></Button></span>}
        {no && !no.field && <p className="problem" role="alert">{no.refused}</p>}
        <span className="buttons"><Button kind="main" onPress={keep}>Capture</Button><Button kind="quiet" onPress={onClose}>Cancel</Button></span>
      </div>
    </PanelUnder>
  );
}
