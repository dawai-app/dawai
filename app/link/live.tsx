// The window on a real song: what dawai says, given to the views, and what a person does, given to dawai.
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { useFrame, type Person } from "../look/index.ts";
import { barAt } from "../views/bars.ts";
import { placedAt, type Change, type Now, type Said, type Saved, type Trouble } from "../views/model.ts";
import { Reaching } from "../views/opening.tsx";
import { Window } from "../views/window.tsx";
import { acting, sentence } from "./act.ts";
import type { Dawai, Known } from "./dawai.ts";
import type { Saving } from "./messages.ts";
import { comingOf, peopleOf, songOf } from "./now.ts";

const savedAs = (s: Saving): Saved => (s.saving === "failing" ? { failing: s.why } : s.saving);
/** Until there's a first song nothing is wrong yet: that takes less than a blink. */
const troubleOf = (known: Known): Trouble | undefined => ({ opening: undefined, on: undefined, lost: "lost", away: "away", stopped: "ended", fault: "fault", other: "other" } as const)[known.state];

export function Live({ dawai, quit, first }: { dawai: Dawai; quit?: string; first?: Parameters<typeof Window>[0]["first"] }) {
  const known = useSyncExternalStore(dawai.watch, dawai.known), { playback, music, takes } = known;
  const [said, setSaid] = useState<Said[]>([]), [refused, setRefused] = useState<ReadonlyMap<string, string>>(new Map());
  const say = useCallback((m: Said) => setSaid((all) => [...all.filter((o) => o.id !== m.id), m]), []), unsay = useCallback((id: string) => setSaid((all) => all.filter((m) => m.id !== id)), []);
  const gesture = useGesture();
  const act = useMemo(() => acting(dawai, {
    say, ...gesture, elsewhere: () => { const at = document.activeElement; return !!at && at !== document.body && !at.matches("input.rename"); },
    refuse: (row, why) => setRefused((all) => { const next = new Map(all); if (why) next.set(row, why); else next.delete(row); return next; }),
  }), [dawai, takes, say, gesture]);

  const who = useMemo(() => peopleOf(known), [known.people, known.you]);
  const coming = useComing(dawai, known, who);
  const song = useMemo(() => songOf(known, coming, refused, who), [music, coming, refused, who, known.happened]);
  const now = useMemo<Now>(() => ({
    playing: playback.playing, beat: dawai.beat,
    clipAt: (t, c) => { const p = placedAt(t, dawai.beat()); return p?.clip === c ? ((dawai.beat() - p.from + (p.into ?? 0)) % c.beats) / c.beats : 0; }, // from Clips nothing is launched yet
  }), [dawai, playback.playing]);

  useHeardLater(known, who, say, unsay);
  useArrivals(known, say);
  useEffect(() => { if (known.restarted) say({ id: "restarted", stays: true, text: `dawai stopped and started again. ${known.saving.saving === "never" ? "Everything you and agents did before that wasn’t saved, and is gone." : "Your song was saved."}` }); }, [known.restarted]);

  useEffect(() => {
    const save = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() !== "s" || !(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey) return;
      e.preventDefault(); // or the browser saves this page
      const { saving } = dawai.known(), text = { never: "dawai can’t save yet. When dawai stops, everything you and agents did here is gone.", yes: "Your song is saved. dawai saves it as you go.", failing: saving.saving === "failing" ? saving.why : "" }[saving.saving];
      if (!e.repeat && ["on", "lost", "away"].includes(dawai.known().state)) say({ id: "save", text, stays: saving.saving === "failing" });
    };
    addEventListener("keydown", save, true); // before a field, which keeps its keys to itself
    return () => removeEventListener("keydown", save, true);
  }, [dawai, say]);

  // Nothing else in the window says the song's name.
  const name = known.state === "opening" ? "" : music?.name;
  useEffect(() => { document.title = name || "dawai"; }, [name]);

  const fault = useMemo(() => known.fault && { title: known.fault.wrong, text: sentence(known.fault.fix).trim() }, [known.fault]);
  if (known.state === "opening") return <NotYet there={known.there} quit={quit} />;
  return <Window none={!music} fault={fault} quit={quit} song={song} now={now} act={act} trouble={troubleOf(known)} saved={savedAs(known.saving)} unheard={playback.unheard} said={said} onSaid={unsay} first={first} />;
}

/** Before the first song: nothing for a blink, then that it's opening, and after ten seconds that something is wrong.
 *  `there`: dawai has answered, so it's only the song that takes long. */
function NotYet({ there, quit }: { there: boolean; quit?: string }) {
  const [at, set] = useState(0);
  useEffect(() => { const all = [500, 10_000].map((ms, i) => setTimeout(() => set(i + 1), ms)); return () => all.forEach(clearTimeout); }, []);
  return at ? <Reaching now={at < 2 ? "opening" : there ? "slow" : "away"} quit={quit} /> : null;
}

/** Another number after each press or key is let go, and when what's down now will be. */
function useGesture() {
  const [hand] = useState(() => ({ n: 0, pointer: false, down: undefined as { until: Promise<void>; go: () => void } | undefined }));
  useEffect(() => {
    const down = (e: Event) => {
      if (e.type === "pointerdown") hand.pointer = true;
      if (hand.down) return;
      hand.n++; // a double-click comes after its button is let go, and isn't part of the next press
      let go!: () => void;
      hand.down = { until: new Promise((r) => { go = r; }), go };
    };
    const up = (e: Event) => {
      if (e.type === "keyup" && hand.pointer) return; // such as Shift during a drag
      hand.pointer = false;
      hand.n++;
      hand.down?.go();
      hand.down = undefined;
    };
    const downs = ["pointerdown", "keydown"], ups = ["pointerup", "pointercancel", "keyup", "blur"];
    downs.forEach((e) => addEventListener(e, down, true)); // before whatever it's on, which may keep it to itself
    ups.forEach((e) => addEventListener(e, up));
    return () => { downs.forEach((e) => removeEventListener(e, down, true)); ups.forEach((e) => removeEventListener(e, up)); };
  }, [hand]);
  return useMemo(() => ({ gesture: () => hand.n, letGo: () => hand.down?.until }), [hand]);
}

/** Says who has come since the first song. dawai adds an agent when it first asks for something. */
function useArrivals({ state, people }: Known, say: (m: Said) => void) {
  const known = useRef<ReadonlySet<string>>(undefined);
  useEffect(() => {
    if (state !== "on") return;
    if (known.current) for (const p of people) if (!p.person && !known.current.has(p.id)) say({ id: `here ${p.id}`, text: `${p.name} is here.` });
    known.current = new Set(people.map((p) => p.id));
  }, [state, people]);
}

/** What's waiting, counted again when what's waiting changes, or the bar that's playing. */
function useComing(dawai: Dawai, { waiting, music }: Known, who: ReadonlyMap<string, Person>) {
  const [coming, set] = useState<Change[]>([]), last = useRef<unknown[]>([]);
  useFrame(() => {
    const beat = dawai.beat(), now = [waiting, who, music?.time, music && barAt(music, beat)];
    if (now.every((x, i) => x === last.current[i])) return;
    last.current = now;
    set(music ? comingOf(waiting, who, music, beat, dawai.running()) : []);
  });
  return coming;
}

/** The first change after each press of Play says that it's heard later. The rest only have the button in the top bar. */
function useHeardLater({ state, playback, last }: Known, who: ReadonlyMap<string, Person>, say: (m: Said) => void, unsay: (id: string) => void) {
  const { playing, unheard } = playback, owed = useRef(false), heard = useRef(last?.edit);
  useEffect(() => { if (state !== "on") unsay("heard later"); }, [state]); // there's no Play to press then
  useEffect(() => { owed.current = playing; }, [playing]);
  useEffect(() => {
    if (!playing) heard.current = last?.edit;
    if (!owed.current || !playing || !unheard || !last || last.edit === heard.current) return;
    owed.current = false;
    const by = who.get(last.who), whose = !by || by.shape === 0 ? "this" : `${by.name}’s change`;
    say({ id: "heard later", text: `You’ll hear ${whose} after you pause and press Play again.` });
  }, [playing, unheard, last]);
}
