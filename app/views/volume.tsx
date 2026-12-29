// Volume, in the top bar: how loud it is here. It's never part of the song.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Icon, IconButton, hinted, PanelUnder, useDial, useFrame } from "../look/index.ts";
import { roundAlong, roundValues } from "../link/units.ts";
import type { Act, Volume as State } from "./model.ts";

const LOWEST = -60, START = -24; // dB
/** The pixels of dragging from Off to Full, however short the level is drawn: about half a dB each. */
const DRAG = 120;
/** Upward the sound follows at 30 dB a second, as in dawai itself. The bar shows that. */
const RISES = 30 / -LOWEST;
const placeOf = (db: State["db"]) => (db === "off" ? 0 : Math.max(0, Math.min(1, 1 - db / LOWEST)));
/** What a place on it is, in tenths of a dB. All the way down it's off. */
export const volumeAt = (place: number): State["db"] => (place <= 0 ? "off" : place >= 1 ? 0 : Math.max(LOWEST, Math.min(-0.1, Math.round((1 - place) * LOWEST * 10) / 10)));
/** Every 1 dB. */
const ROUND = roundAlong(roundValues("db", LOWEST, 0), (db) => 1 - db / LOWEST);
export const volumeText = (db: State["db"]) => (db === "off" ? "Off" : db >= 0 ? "Full" : `−${Math.max(1, Math.round(-db))} dB`);

const HELP = "Your listening volume, not exported";
/** Why it can't be moved, in a word where the number stands, and what's said on pointing at it. */
const why = (v: State) => (v.muted ? { word: "Muted", help: "Started muted: to hear it, start dawai without --muted." }
  : v.noSound ? { word: "No sound", help: "dawai has no sound on this Mac, so there’s nothing to turn up." } : undefined);

/** The speaker and the level. With no room in the top bar the speaker alone stays, and opens the level in a panel. */
export function Volume({ volume, act }: { volume: State; act: Act }) {
  const [under, open] = useState<HTMLElement>(), at = useRef<HTMLSpanElement>(null);
  const hint = why(volume)?.help ?? `${volumeText(volume.db)}. ${HELP}${volume.moved ? "." : ", quiet at each start."}`;
  return (
    <span className={"volume" + (why(volume) ? " none" : "")} data-hint={hint}>
      <Icon name="volume" />
      <span ref={at} className="speaker"><IconButton icon="volume" label="Volume" hint={hint} pressed={!!under} onPress={() => open(under ? undefined : at.current!.querySelector("button")!)} /></span>
      <Level volume={volume} act={act} />
      {under && <PanelUnder under={under} label="Volume" onClose={() => open(undefined)}><span className={"volume" + (why(volume) ? " none" : "")}><Level volume={volume} act={act} /></span></PanelUnder>}
    </span>
  );
}

function Level({ volume, act }: { volume: State; act: Act }) {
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
  const { props, turning } = useDial({ name: "Volume", value: place, text, start: placeOf(START), round: ROUND, disabled: !!no, onTurn: turn }, { along: "right", reach: DRAG });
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
  const hint = no?.help ?? `${text}. ${HELP}${volume.moved || mine !== undefined ? "." : ", quiet at each start."}`;
  return (
    <span ref={bar} className="bar" {...props} {...hinted(hint)}>
      {no ? <span className="why">{no.word}</span> : <><i className="fill" /><i className="handle" style={{ left: `calc(${place} * (100% - 4px))` }} /></>}
    </span>
  );
}
