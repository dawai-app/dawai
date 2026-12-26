// The box under "Keep what I'm hearing": how many bars, and where they go. It decides nothing: the song says what that
// would do, and why it didn't.
import { useEffect, useRef, useState } from "react";
import { Button, Choices, Field, Heading, PanelUnder } from "../look/index.ts";
import { typed, type Act, type NotKept, type Song, type WouldKeep } from "./model.ts";

/** Why it was opened. `of`: to change that Keep, by its line in What's happened. `place`: the song jumped, so a press needs
 *  to be told where. `newest`: the one being changed kept the newest bars, so it opens on those. `n`: a new one each time, so it
 *  starts over. `beside`: it was opened from a notice, so it stands where that was. */
export interface KeepAsked { n: number; bars: number; of?: string; newest?: true; place?: boolean; moment?: number; beside?: true }

const HEARD = "Where I heard them", FROM = "From a bar";

export function KeepBox({ asked, under, song, act, onClose }: { asked: KeepAsked; under: HTMLElement; song: Song; act: Act; onClose: () => void }) {
  const [v, set] = useState({ bars: String(asked.bars), where: HEARD as typeof HEARD | typeof FROM, from: String(song.bars + 1) });
  // The last answer stays until the next one is here, so the box doesn't jump about while a number is typed.
  // `gone`: the newest bars were chosen and have no place of their own, so there's no button to go back with.
  const [would, answer] = useState<WouldKeep & { gone?: boolean }>({ jumped: asked.place });
  // The newest bars, chosen instead of the usual start.
  const [chosen, choose] = useState(!!asked.newest);
  const [no, refuse] = useState<Extract<NotKept, { refused: string }>>();
  const box = useRef<HTMLDivElement>(null), questions = useRef(0), edits = useRef(0), pressed = useRef(false), there = useRef(true), many = useRef(asked.bars);
  const bars = typed(v.bars), from = would.jumped || v.where === FROM ? typed(v.from) : undefined, what = { bars, from, of: asked.of, moment: asked.moment, newest: chosen ? would.newest ?? true as const : undefined };
  if (Number.isInteger(bars) && bars >= 1) many.current = bars;
  useEffect(() => {
    there.current = true;
    box.current!.querySelector("input")!.select();
    return () => { there.current = false; };
  }, []);
  // Asked again when the song changes, because what's replaced may have.
  useEffect(() => {
    const mine = ++questions.current;
    void Promise.resolve(act.wouldKeep?.(what)).then((w) => {
      if (w?.says !== undefined && mine === questions.current) answer((old) => ({ jumped: old.jumped, newest: old.newest, ...w, gone: chosen && !!w.jumped }));
    });
  }, [bars, from, song, chosen]);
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
      else if ("place" in no) answer((w) => ({ ...w, jumped: true }));
      else if (at === edits.current) refuse(no);
    });
  };
  const title = asked.place ? `Where should ${many.current === 1 ? "this bar" : `these ${many.current} bars`} go?` : "Change what was kept";
  const under_ = (field: "bars" | "from") => (no?.field === field ? no.refused : undefined);
  return (
    <PanelUnder under={under} label={title} onClose={onClose}>
      {/* Enter in a field is Keep, and nothing more: the keyboard is back on the button by then, which it would press again. */}
      <div className="keep-box" ref={box} onKeyDown={(e) => { if (e.key === "Enter" && (e.target as Element).matches("input")) e.preventDefault(); }}>
        <Heading>{title}</Heading>
        <div aria-live="polite"><Field label="How many" unit="bars" value={v.bars} problem={under_("bars")} onChange={length} onEnter={keep} /></div>
        {!would.jumped && <Choices label="Where they go" options={[HEARD, FROM] as const} value={v.where} onChoose={(where) => change({ where })} />}
        {(would.jumped || v.where === FROM) && <div aria-live="polite"><Field label="From bar" value={v.from} problem={under_("from")} onChange={(from) => change({ from })} onEnter={keep} /></div>}
        <p className="says" aria-live="polite">{would.says}{would.jumped && " The song jumped while you played, so they have no place of their own."}</p>
        {would.newest && !would.gone && <span className="newest"><Button kind="quiet" onPress={other}><span>{chosen ? `Start ${would.newest.starts}` : many.current === 1 ? "Use the newest bar" : `Use the newest ${many.current} bars`}</span></Button></span>}
        {no && !no.field && <p className="problem" role="alert">{no.refused}</p>}
        <span className="buttons"><Button kind="main" onPress={keep}>Keep</Button><Button kind="quiet" onPress={onClose}>Cancel</Button></span>
      </div>
    </PanelUnder>
  );
}
