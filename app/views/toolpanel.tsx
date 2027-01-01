// A note tool's panel: a control for each setting, and each time one is let go, the tool is asked for again on the notes
// as they were when the panel opened. It works out nothing about notes itself.
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { Button, Choices, Heading, Knob, Mark } from "../look/index.ts";
import type { SettingInfo } from "../link/messages.ts";
import { asNumber, atPlace, inFull, place, readStanding, roundOf, written } from "../link/units.ts";
import type { NoteTool } from "./model.ts";
import type { LetGo, On } from "./notes.ts";
import type { ToolPart } from "./slot.ts";

/** The one setting that goes by its name: a `seed` is no knob but "Try again", which asks for the next one. */
const SEED = "seed";

type Value = string | number | boolean;
type Values = Readonly<Record<string, Value>>;
const same = (a: Values, b: Values) => Object.keys(a).every((id) => a[id] === b[id]);

export function ToolPanel({ tool, close, clip, notes, stretch, step, song, act }: ToolPart & { tool: NoteTool; close: () => void }) {
  // Which notes, and where the settings start, are settled as it opens.
  const [on] = useState<On | undefined>(() => (notes?.length ? { notes } : stretch && { from: stretch[0], until: stretch[1] }));
  const [starts] = useState<Values>(() => Object.fromEntries(tool.settings.map((s) => [s.id, s.id === tool.grid ? step() : (s.start as Value)])));
  const [shaping] = useState(() => act.shaping(clip!.id!, tool, on));
  const [values, set] = useState(starts), [line, say] = useState<Extract<LetGo, { is: "changed" }>>();
  // As they are now, as they were last let go, and as dawai last took them.
  const now = useRef(starts), sent = useRef(starts), taken = useRef(starts), byKey = useRef(false);
  const show = (to: Values) => set((now.current = to));
  useEffect(() => () => shaping.close(), [shaping]);

  const letGo = () => {
    const asked = now.current;
    if (same(asked, sent.current)) return;
    sent.current = asked;
    void shaping.letGo(asked).then((o) => {
      if (o.is === "done") { taken.current = asked; say(undefined); }
      else if (o.is === "changed") { show((sent.current = taken.current = starts)); say(o); }
      else if (o.is === "no notes") close();
      else if (sent.current === asked) show((sent.current = taken.current)); // nothing was let go since
    });
  };
  const choose = (id: string, v: Value) => { show({ ...now.current, [id]: v }); letGo(); };

  /** A knob has turned to `at`. A key moves it a hundredth of its length, which can be less than a whole step. */
  const turn = (s: SettingInfo, at: number) => {
    const was = asNumber(s, now.current[s.id])!;
    let x = asNumber(s, atPlace(s, at))!;
    if (byKey.current && x === was && at !== place(s, was) && (s.moves === "never" || s.unit === "count")) x = Math.max(s.low!, Math.min(s.high!, was + Math.sign(at - place(s, was))));
    show({ ...now.current, [s.id]: x });
  };

  // While it's open the keys are its own, and none reach the window or the track behind it.
  const keys = (e: KeyboardEvent) => {
    e.stopPropagation();
    if (e.key !== "Escape" || e.defaultPrevented) return; // a knob that's being dragged takes it first
    e.preventDefault();
    shaping.back();
    close();
  };

  const knobs = tool.settings.filter((s) => s.id !== SEED && s.unit !== "choice" && s.unit !== "switch");
  const rest = tool.settings.filter((s) => s.unit === "choice" || s.unit === "switch"), seed = tool.settings.find((s) => s.id === SEED);
  const many = notes?.length;
  return (
    <div className="tool-panel" onKeyDown={keys} onKeyUp={(e) => e.stopPropagation()}
      onKeyDownCapture={() => { byKey.current = true; }} onPointerDownCapture={() => { byKey.current = false; }}
      // Pressed beside a control, the keyboard stays where it is, so the keys stay the panel's.
      onMouseDown={(e) => { if (!(e.target as Element).closest("button, input, [role=slider]")) e.preventDefault(); }}>
      <Heading>{tool.name}</Heading>
      {knobs.length > 0 && (
        <div className="knobs">{knobs.map((s) => {
          const x = asNumber(s, values[s.id])!;
          return <Knob key={s.id} name={s.name} value={place(s, x)} text={written(s, x)} start={place(s, asNumber(s, s.start as Value)!)} round={roundOf(s)} onTurn={(at) => turn(s, at)} onDone={letGo}
            onType={Object.assign((text: string, stands: string) => { const is = readStanding(s, text, stands); if ("wrong" in is) return is.wrong; show({ ...now.current, [s.id]: is.value }); letGo(); }, { opens: inFull(s, x) })} />;
        })}</div>
      )}
      <div aria-live="polite">{line && <p className="dim says">{line.by && <Mark who={song.people.find((p) => p.name === line.by) ?? { name: line.by, shape: 1 }} />} {line.text}</p>}</div>
      {rest.map((s) => (s.unit === "choice"
        ? <Choices key={s.id} label={s.name} options={s.choices!} value={values[s.id] as string} onChoose={(v) => choose(s.id, v)} />
        : <Button key={s.id} small on={values[s.id] as boolean} onPress={() => choose(s.id, !now.current[s.id])}>{s.name}</Button>))}
      {seed && <Button small onPress={() => { const n = now.current[seed.id] as number; choose(seed.id, n < seed.high! ? n + 1 : seed.low!); }}>Try again</Button>}
      <p className="dim">{tool.about} On {many ? `${many} selected ${many === 1 ? "note" : "notes"}` : stretch ? "the selected stretch" : "every note"}.</p>
    </div>
  );
}
