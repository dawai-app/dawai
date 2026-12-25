// The form under "Change" after "Put in the song": from which bar the copy goes, and for how many. It decides nothing: dawai
// says why it can't be.
import { useEffect, useRef, useState } from "react";
import { Button, Field, Heading, PanelUnder } from "../look/index.ts";
import { typed } from "./model.ts";
import type { ClipActs, Put } from "./picked.ts";

export function PutBox({ put, under, change, onClose }: { put: Put; under: HTMLElement; change: ClipActs["changePut"]; onClose: () => void }) {
  const [v, set] = useState({ from: String(put.from), bars: String(put.bars) });
  const [no, refuse] = useState<{ refused: string; field?: "from" | "bars" }>();
  const box = useRef<HTMLDivElement>(null), pressed = useRef(false), there = useRef(true);
  useEffect(() => {
    there.current = true;
    box.current!.querySelector("input")!.select();
    return () => { there.current = false; };
  }, []);
  const edit = (by: Partial<typeof v>) => { refuse(undefined); set({ ...v, ...by }); };
  const go = () => {
    if (pressed.current) return; // held down, or pressed twice before the answer
    pressed.current = true;
    void Promise.resolve(change(put, typed(v.from), typed(v.bars))).then((done) => {
      pressed.current = false;
      if (!there.current) return;
      if (done && "refused" in done) refuse(done);
      else onClose();
    });
  };
  const title = `Where “${put.name}” goes`;
  return (
    <PanelUnder under={under} label={title} onClose={onClose}>
      {/* Enter in a field is Change, and nothing more. */}
      <div className="keep-box" ref={box} onKeyDown={(e) => { if (e.key === "Enter" && (e.target as Element).matches("input")) e.preventDefault(); }}>
        <Heading>{title}</Heading>
        <div aria-live="polite"><Field label="From bar" value={v.from} problem={no?.field === "from" ? no.refused : undefined} onChange={(from) => edit({ from })} onEnter={go} /></div>
        <div aria-live="polite"><Field label="How long" unit="bars" value={v.bars} problem={no?.field === "bars" ? no.refused : undefined} onChange={(bars) => edit({ bars })} onEnter={go} /></div>
        {no && !no.field && <p className="problem" role="alert">{no.refused}</p>}
        <span className="buttons"><Button kind="main" onPress={go}>Change</Button><Button kind="quiet" onPress={onClose}>Cancel</Button></span>
      </div>
    </PanelUnder>
  );
}
