// What a box with a trigger listens to: a small box under it in the patch, and in its panel.
import { useEffect, useRef, useState } from "react";
import { Choices, Menu } from "../look/index.ts";
import { heardAt, type Act, type Node, type Song, type Tap, type Channel } from "./model.ts";

/** "Kick", or "Kick and Snare" when an agent has connected both. */
export const heardSays = (song: Pick<Song, "tracks">, from: readonly string[]) => {
  const names = from.map((id) => heardAt(song, id).name);
  return names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0] ?? "";
};

/** What can be chosen: every other track, and the Notes boxes of one that has several. Not the whole of its own. */
function choices(song: Song, own: Channel): { name: string; from: string }[] {
  const taken = new Map<string, number>();
  return song.tracks.flatMap((t) => {
    const boxes = t.nodes.filter((n) => n.holds && !n.inside);
    return [...(t.id === own.id ? [] : [{ name: t.name, from: t.id }]), ...(boxes.length > 1 ? boxes.map((n) => ({ name: `${t.name}: ${n.name}`, from: n.id })) : [])];
  }).map(({ name, from }) => {
    // Two may go by the same name, and the menu must tell them apart.
    const n = (taken.get(name) ?? 0) + 1;
    taken.set(name, n);
    return { name: n > 1 ? `${name} (${n})` : name, from };
  });
}

export function Listens({ song, track, node, act }: { song: Song; track: Channel; node: Node; act: Act }) {
  const { from, sound } = node.hears!, all = choices(song, track), own = sound ? "Its own sound" : "Nothing";
  // Why the last choice wasn't made, for as long as it still listens to what it did then.
  const [no, setNo] = useState<{ why: string; at: string }>();
  // Under a tall box it can come up below the edge of what's shown.
  const said = useRef<HTMLParagraphElement>(null);
  useEffect(() => { said.current?.scrollIntoView({ block: "nearest", inline: "nearest" }); }, [no]);
  const chosen = !from.length ? own : (from.length === 1 && all.find((c) => c.from === from[0])?.name) || heardSays(song, from);
  const options = [own, ...(chosen === own || all.some((c) => c.name === chosen) ? [] : [chosen]), ...all.map((c) => c.name)];
  const choose = async (name: string) => {
    const to = all.find((c) => c.name === name)?.from;
    if (to === undefined && name !== own) return;
    setNo(undefined);
    const why = await act.listen(node.id, to);
    if (why) setNo({ why, at: from.join() });
  };
  return (
    <div className="listens" data-listens={node.id}>
      <div className="node"><span>Listens to</span><Menu small label={`What ${node.name} listens to`} options={options} value={chosen} onChoose={(name) => void choose(name)} /></div>
      {no && no.at === from.join() && <p ref={said} className="bad" role="alert">{no.why}</p>}
    </div>
  );
}

const TAPS: Record<Tap, string> = { raw: "Even when it’s muted", after: "After its level", before: "Before its level" };

/** Where a track's sound is taken, and whether a muted one is heard all the same. */
export function Taken({ song, node, act }: { song: Song; node: Node; act: Act }) {
  const { from, tap } = node.hears!, muted = tap === "after" ? [] : from.map((id) => heardAt(song, id).track).filter((t) => t?.muted);
  // With two there's one to choose first: a choice here would be for one of them.
  const only = from.length === 1 && tap ? from[0]! : undefined;
  return (
    <>
      {only && <Choices label={`Where ${node.name} takes it`} options={(["raw", "after", ...(tap === "before" ? ["before"] : [])] as Tap[]).map((t) => TAPS[t])} value={TAPS[tap!]}
        onChoose={(name) => void act.listen(node.id, only, (Object.keys(TAPS) as Tap[]).find((t) => TAPS[t] === name))} />}
      {muted.length > 0 && <p className="dim">{[...new Set(muted.map((t) => t!.name))].join(" and ")} {muted.length > 1 ? "are" : "is"} muted, but this still hears {muted.length > 1 ? "them" : "it"}.</p>}
    </>
  );
}
