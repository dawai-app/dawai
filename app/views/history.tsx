// History in the Agents panel: the list, the menu of whose changes it shows, and at its end the older ones.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Button, Day, LiveList, Menu } from "../look/index.ts";
import { byDay } from "./days.ts";
import type { Act, Event as Line, Song } from "./model.ts";

const EVERYONE = "Everyone";

/** True once it has been on for half a second, so what's quick says nothing. */
function useSlow(on: boolean) {
  const [slow, set] = useState(false);
  useEffect(() => {
    if (!on) { set(false); return; }
    const timer = setTimeout(() => set(true), 500);
    return () => clearTimeout(timer);
  }, [on]);
  return on && slow;
}

/** The list's end. Older lines are asked for when it comes near what's in sight, one page at a time. */
function End({ song, act, count }: { song: Song; act: Act; count: number }) {
  const h = song.paged!, end = useRef<HTMLDivElement>(null), slow = useSlow(h.loading === "older");
  const wanted = h.more && !h.full && !h.failed && !h.loading;
  // The picked one's first page didn't come: the connection was made again, say.
  const owed = h.who !== undefined && h.who !== h.of?.id && !h.failed && !h.loading;
  useEffect(() => { if (owed) act.olderHistory?.(); }, [owed, h.who, act]);
  useEffect(() => {
    if (!wanted) return;
    // A new one looks at once, so a page that leaves the end in sight is followed by the next.
    const seen = new IntersectionObserver(([e]) => { if (e!.isIntersecting) act.olderHistory?.(); }, { root: end.current!.closest(".scrolls"), rootMargin: "0px 0px 200px 0px" });
    seen.observe(end.current!);
    return () => seen.disconnect();
  }, [wanted, count, h.of?.id, act]);
  return (
    <div ref={end} className="history-end">
      {slow && <p className="dim">Loading…</p>}
      {h.failed && <p className="dim">Older changes couldn’t be loaded. <Button small onPress={() => act.olderHistory?.()}>Try again</Button></p>}
      {h.full && <p className="dim">Only the newest 2,000 are shown.{!h.of && h.choices.length > 1 && " Pick one person to go further back."}</p>}
    </div>
  );
}

/** What's read out once for each page and each pick. */
function ReadOut({ song }: { song: Song }) {
  const { came, of } = song.paged!, changes = (n: number) => (n === 1 ? "change" : "changes");
  // Only what comes while the list is here: not the last page again each time the panel opens.
  const before = useRef(came?.n);
  const [said, say] = useState("");
  useEffect(() => {
    if (!came || came.n === before.current) return;
    before.current = came.n;
    say(came.older ? `${came.count} older ${changes(came.count)} loaded.` : `${of?.name ?? EVERYONE}: ${came.count} ${changes(came.count)}`);
  }, [came?.n]);
  return <span className="history-aloud" role="status"><span key={came?.n}>{said}</span></span>;
}

export function History({ song, act, row }: { song: Song; act: Act; row: (e: Line) => ReactNode }) {
  const h = song.paged, lines = h?.theirs ?? song.happened;
  const first = useSlow(h?.loading === "first");
  const picked = h?.choices.find((c) => c.id === h.who)?.name ?? EVERYONE;
  const menu = h && act.historyOf && (h.choices.length > 1 || h.who !== undefined) &&
    <>{first && <span className="dim">Loading…</span>}<Menu small label="Whose changes" options={[EVERYONE, ...h.choices.map((c) => c.name)]} value={picked} onChoose={(name) => act.historyOf!(h.choices.find((c) => c.name === name)?.id)} /></>;
  const empty = h?.of ? `Nothing from ${h.of.you ? "you" : h.of.name} yet.` : "Changes to the song show up here, and any of them can be undone.";
  return (
    <>
      <LiveList heading="History" action={menu || undefined} empty={empty} gone="No longer listed" of={h?.of?.id} olderBelow foot={h && <End song={song} act={act} count={lines.length} />}>
        {byDay(lines).flatMap(({ day, line }) => [day && <Day key={day.key}>{day.name}</Day>, row(line)])}
      </LiveList>
      {h && <ReadOut song={song} />}
    </>
  );
}
