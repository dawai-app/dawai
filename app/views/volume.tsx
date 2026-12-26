// Volume, at the foot of the left column: how loud it is here. It's never part of the song.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useDial, useFrame } from "../look/index.ts";
import type { Act, Volume as State } from "./model.ts";

const LOWEST = -60, START = -24; // dB
/** Upward the sound follows at 30 dB a second, as in dawai itself. The bar shows that. */
const RISES = 30 / -LOWEST;
const placeOf = (db: State["db"]) => (db === "off" ? 0 : Math.max(0, Math.min(1, 1 - db / LOWEST)));
/** What a place on it is, in tenths of a dB. All the way down it's off. */
export const volumeAt = (place: number): State["db"] => (place <= 0 ? "off" : place >= 1 ? 0 : Math.max(LOWEST, Math.min(-0.1, Math.round((1 - place) * LOWEST * 10) / 10)));
export const volumeText = (db: State["db"]) => (db === "off" ? "Off" : db >= 0 ? "Full" : `−${Math.max(1, Math.round(-db))} dB`);

const HELP = "Volume. Only what you hear here. It never changes the song, or a file made from it.";
/** Why it can't be moved, in a word where the number stands, and what's said on pointing at it. */
const why = (v: State) => (v.muted ? { word: "Muted", help: "Volume. dawai was started muted, so nothing is heard here. To hear it, start dawai without --muted." }
  : v.noSound ? { word: "No sound", help: "Volume. dawai has no sound on this Mac, so there’s nothing to turn up." } : undefined);

export function Volume({ volume, act }: { volume: State; act: Act }) {
  const no = why(volume), told = placeOf(volume.db);
  // While a hand is on it, or dawai hasn't answered, it shows where the hand put it. What comes from another window waits.
  const [mine, setMine] = useState<number>(), [waits, setWaits] = useState(0);
  const place = no ? told : mine ?? told, db = volumeAt(place);
  const turn = (to: number) => {
    setMine(to);
    setWaits((n) => n + 1);
    void Promise.resolve(act.volume(volumeAt(to))).finally(() => setWaits((n) => n - 1));
  };
  const text = no ? no.word : volumeText(db);
  const { props, turning } = useDial({ name: "Volume", value: place, text, start: placeOf(START), disabled: !!no, onTurn: turn }, { along: "right", reach: "itself" });
  // An answer can come before React has drawn the waiting for it. So it looks again whenever the hand's place changes.
  useEffect(() => { if (!turning && !waits) setMine(undefined); }, [turning, waits, mine]);
  // What's heard: up slowly and down at once. It's drawn on every frame, and never goes through React.
  const bar = useRef<HTMLSpanElement>(null), heard = useRef(place), was = useRef(performance.now());
  const draw = () => bar.current?.style.setProperty("--now", String(heard.current));
  useFrame(() => {
    const now = performance.now(), since = (now - was.current) / 1000;
    was.current = now;
    if (heard.current === place) return;
    heard.current = place < heard.current ? place : Math.min(place, heard.current + since * RISES);
    draw();
  });
  useLayoutEffect(draw, [no?.word]);
  return (
    <div className={"volume" + (no ? " none" : "")} title={no?.help ?? HELP}>
      <div className="says"><b>Volume</b><span>{text}</span></div>
      <span ref={bar} className="bar" {...props} aria-description={no?.help ?? HELP}>
        {!no && <><i className="fill" /><i className="handle" style={{ left: `calc(${place} * (100% - 4px))` }} /></>}
      </span>
      {!no && <p className={volume.moved || mine !== undefined ? "gone" : undefined}>Starts quiet each time</p>}
    </div>
  );
}
