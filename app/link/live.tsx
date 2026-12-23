// The window on a real song: what dawai says, given to the views, and what a person does, given to dawai.
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { useFrame, type Person } from "../look/index.ts";
import { placedAt, type Change, type Now, type Said, type Saved, type Trouble } from "../views/model.ts";
import { Window } from "../views/window.tsx";
import { acting } from "./act.ts";
import type { Dawai, Known } from "./dawai.ts";
import type { Saving } from "./messages.ts";
import { comingOf, peopleOf, songOf } from "./now.ts";

const savedAs = (s: Saving): Saved => (s.saving === "failing" ? { failing: s.why } : s.saving);
/** Until there's a first song nothing is wrong yet: that takes less than a blink. */
const troubleOf = (known: Known): Trouble | undefined => ({ opening: undefined, on: undefined, lost: "lost", stopped: "stopped", other: "other" } as const)[known.state];

export function Live({ dawai, first }: { dawai: Dawai; first?: Parameters<typeof Window>[0]["first"] }) {
  const known = useSyncExternalStore(dawai.watch, dawai.known), { playback, waiting, music, takes } = known;
  const [said, setSaid] = useState<Said[]>([]), [refused, setRefused] = useState<ReadonlyMap<string, string>>(new Map());
  const say = useCallback((m: Said) => setSaid((all) => [...all.filter((o) => o.id !== m.id), m]), []), unsay = useCallback((id: string) => setSaid((all) => all.filter((m) => m.id !== id)), []);
  const gesture = useGesture();
  const act = useMemo(() => acting(dawai, {
    say, gesture, elsewhere: () => { const at = document.activeElement; return !!at && at !== document.body && !at.matches("input.rename"); },
    refuse: (row, why) => setRefused((all) => { const next = new Map(all); if (why) next.set(row, why); else next.delete(row); return next; }),
  }), [dawai, takes, say, gesture]);

  const who = useMemo(() => peopleOf(known), [known.people, known.you]);
  const coming = useComing(dawai, known, who);
  const song = useMemo(() => songOf(known, coming, refused, who), [music, coming, refused, who, known.happened]);
  const now = useMemo<Now>(() => ({
    playing: playback.playing, beat: dawai.beat,
    clipAt: (t, c) => { const p = placedAt(t, dawai.beat()); return p?.clip === c ? ((dawai.beat() - p.from + (p.into ?? 0)) % c.beats) / c.beats : 0; }, // from Clips nothing is launched yet
    meter: () => () => 0, // dawai doesn't say yet how loud it is
  }), [dawai, playback.playing]);

  useHeardLater(known, who, say);
  useEffect(() => { if (known.restarted) say({ id: "restarted", stays: true, text: `dawai stopped and started again. ${known.saving.saving === "never" ? "Everything you and agents did before that wasn’t saved, and is gone." : "Your song was saved."}` }); }, [known.restarted]);

  if (known.state === "opening") return null;
  return <Window song={song} now={now} act={act} trouble={troubleOf(known)} saved={savedAs(known.saving)} unheard={playback.unheard} said={said} onSaid={unsay} first={first} />;
}

/** Another number after each press or key is let go. */
function useGesture() {
  const n = useRef(0);
  useEffect(() => {
    const next = () => { n.current++; }, all = ["pointerup", "pointercancel", "keyup", "blur"] as const;
    all.forEach((e) => addEventListener(e, next));
    return () => all.forEach((e) => removeEventListener(e, next));
  }, []);
  return useCallback(() => n.current, []);
}

/** What's waiting, counted again when what's waiting changes, or the bar that's playing. */
function useComing(dawai: Dawai, { waiting, music }: Known, who: ReadonlyMap<string, Person>) {
  const [coming, set] = useState<Change[]>([]), last = useRef("");
  const count = () => {
    const now = music ? comingOf(waiting, who, music, dawai.beat(), dawai.running()) : [], text = JSON.stringify(now);
    if (text !== last.current) { last.current = text; set(now); }
  };
  useFrame(() => { if (waiting.length || last.current.length > 2) count(); });
  return coming;
}

/** The first change after each press of Play says that it's heard later. The rest only have the button in the top bar. */
function useHeardLater({ playback, happened }: Known, who: ReadonlyMap<string, Person>, say: (m: Said) => void) {
  const { playing, unheard } = playback, owed = useRef(false), top = useRef(happened[0]?.change.edit);
  useEffect(() => { owed.current = playing; }, [playing]);
  useEffect(() => {
    const latest = happened[0]?.change, fresh = latest && latest.edit !== top.current;
    if (!playing) top.current = latest?.edit;
    if (!owed.current || !playing || !unheard || !fresh) return;
    owed.current = false;
    const by = who.get(latest.who), whose = !by || by.shape === 0 ? "this" : `${by.name}’s change`;
    say({ id: "heard later", text: `You’ll hear ${whose} after you pause and press Play again.` });
  }, [playing, unheard, happened]);
}
