// "Open Recent" in the menu under the song's name: the songs that were open last, each with its folder, and under them the
// other songs there are. One that isn't where it was says so, and can be found again.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Button, Heading, useArrows } from "../look/index.ts";
import { Hints } from "./songform.tsx";
import type { Act, NotOpened, Now, RecentSong, Song, WhichSong } from "./model.ts";

/** Until something that takes long says so, in milliseconds. */
const SOON = 500;

/** Whether something has gone on for so long that it's worth saying. */
function useLong(on: boolean) {
  const [long, set] = useState(false);
  useEffect(() => {
    if (!on) return;
    const t = setTimeout(() => set(true), SOON);
    return () => { clearTimeout(t); set(false); };
  }, [on]);
  return on && long;
}

const keyOf = (s: RecentSong) => s.song ?? `named ${s.name}`;
/** The same song: a name is taken only within its folder. */
const same = (a: RecentSong, b: RecentSong) => a.name === b.name && (a.in === undefined || b.in === undefined || a.in === b.in);
type Listed = readonly RecentSong[] | { wrong: string };
/** A song that couldn't be opened, and why. */
/** `picked`: what was chosen to take its place isn't taken, and `why.wrong` says why. */
export interface NotFound { song: RecentSong; why: NotOpened & { picked?: true } }

/** `refused`: one that couldn't be opened from the Mac's menu. */
export function Recent({ song, now, act, refused, onChoosing, onBack }: { song: Song; now: Now; act: Act; refused?: NotFound; onChoosing: (choosing: boolean) => void; onBack: () => void }) {
  const at = useRef<HTMLDivElement>(null), arrows = useArrows<HTMLDivElement>("list");
  const [list, have] = useState<Listed>(), [rest, haveRest] = useState<Listed>([]), [no, refuse] = useState(refused), [going, go] = useState<number | string>();
  const here = useRef(true);
  useEffect(() => { here.current = true; return () => { here.current = false; }; }, []);
  useEffect(() => {
    let still = true;
    const none = { wrong: "dawai didn’t answer. Close this and open it again." };
    void Promise.all([act.recentSongs!(), act.otherSongs ? act.otherSongs() : []]).then(([got, other]) => {
      if (!still) return;
      haveRest(other ?? none);
      have(got ?? none);
    });
    return () => { still = false; };
  }, []);
  const looks = useLong(!list), opens = useLong(going !== undefined);
  // Once the songs are here the keyboard goes to the first of them.
  useLayoutEffect(() => { if (list) (at.current!.querySelector<HTMLElement>(".rows [data-item]") ?? at.current!.querySelector<HTMLElement>(".back button"))?.focus(); }, [list]);
  const start = async (row: RecentSong, which: WhichSong) => {
    if (going !== undefined) return;
    refuse(undefined);
    go(keyOf(row));
    onChoosing(true);
    const wrong = await act.openSong!(which);
    if (!wrong) return; // the other song is on its way, and all of this goes
    onChoosing(false);
    if (!here.current) return act.notOpened?.(row.name, wrong); // it was closed meanwhile
    go(undefined);
    refuse({ song: row, why: wrong });
  };
  const open = (row: RecentSong) => void start(row, row.song === undefined ? row.name : { song: row.song });
  const find = async (row: RecentSong) => {
    const got = await act.chooseSong!();
    if (!got) return;
    if (!("wrong" in got)) return start(row, { song: got.song, ...(row.song !== undefined && { instead: row.song }) });
    if (here.current) refuse({ song: row, why: { wrong: got.wrong, why: "not_there", picked: true } });
    else act.notOpened?.(row.name, got);
  };
  const songs = list && !("wrong" in list) ? list : [];
  const others = list && !("wrong" in rest) ? rest.filter((o) => !songs.some((s) => same(s, o))) : [];
  // One from the Mac's menu has its row, also if the list has gone on without it.
  const rows = no && list && ![...songs, ...others].some((s) => keyOf(s) === keyOf(no.song)) ? [no.song, ...songs] : songs;
  const wrong = [list, rest].flatMap((l) => (l && "wrong" in l ? [l.wrong] : []))[0];
  const draw = (s: RecentSong) => {
    const key = keyOf(s), mine = going === key, why = no && keyOf(no.song) === key ? no.why : undefined;
    return <div key={key}>
      <button type="button" className="one" data-item aria-label={s.in ? `${s.name}, in ${s.in}` : s.name} aria-disabled={going !== undefined || undefined} onClick={() => open(s)}>
        <span className="name">{s.name}</span>
        {mine && opens ? <span className="dim" role="status">Opening…</span> : s.in && <span className="dim in">{s.in}</span>}
      </button>
      {why?.why === "not_there" && <div className="gone" role="alert"><span>Can’t be found</span>{act.chooseSong && <Button small onPress={() => void find(s)}>Find it…</Button>}</div>}
      {why && (why.why !== "not_there" || why.picked) && <p className="problem" role="alert">{why.wrong}</p>}
    </div>;
  };
  return (
    <div ref={at} className="recent" onKeyDown={(e) => {
      if (e.key !== "Escape") return;
      e.preventDefault(); // the panel stays: only this goes
      e.stopPropagation();
      onBack();
    }}>
      <Heading>Open Recent</Heading>
      <Hints song={song} now={now} act={act} />
      <div className="rows" {...arrows}>
        {rows.map(draw)}
        {others.length > 0 && <Heading>Other songs</Heading>}
        {others.map(draw)}
        {looks && <p className="dim" role="status">Looking for your songs…</p>}
        {wrong !== undefined && <p className="problem" role="alert">{wrong}</p>}
        {list && wrong === undefined && !rows.length && !others.length && <p className="dim">No other songs yet</p>}
      </div>
      <div className="buttons back"><Button onPress={onBack}>Back</Button></div>
    </div>
  );
}
