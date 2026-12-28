// What a box with a trigger listens to: a small box under it in the patch, and in its panel.
import { useEffect, useRef, useState } from "react";
import { ActionsAt, Button, Choices } from "../look/index.ts";
import { useConnects } from "./connecting.tsx";
import { followed } from "./picktrack.ts";
import { heardAt, type Act, type Node, type Song, type Tap } from "./model.ts";

/** "Kick", or "Kick and Snare" when an agent has connected both. */
export const heardSays = (song: Pick<Song, "tracks">, from: readonly string[]) => {
  const names = from.map((id) => heardAt(song, id).name);
  return names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0] ?? "";
};

/** "Sidechain: Kick", with "Change…" and "Remove" in its menu. `always`: in the panel it's there also when nothing's
 *  followed, to begin with. In the graph only what follows something has it. */
export function Listens({ song, node, act, always }: { song: Song; node: Node; act: Act; always?: boolean }) {
  const { from } = node.hears!, connects = useConnects(), at = useRef<HTMLDivElement>(null);
  const [menu, showMenu] = useState<{ x: number; y: number }>();
  // Why it wasn't removed, for as long as it still listens to what it did then.
  const [no, setNo] = useState<{ why: string; at: string }>();
  // Under a tall box it can come up below the edge of what's shown.
  const said = useRef<HTMLParagraphElement>(null);
  useEffect(() => { said.current?.scrollIntoView({ block: "nearest", inline: "nearest" }); }, [no]);
  if (!from.length && !always) return null;
  const name = from.length === 1 ? followed(song, from[0]!) ?? heardSays(song, from) : heardSays(song, from);
  const remove = async () => {
    setNo(undefined);
    const why = await act.listen(node.id);
    if (why) return setNo({ why, at: from.join() });
    // The row is gone from the graph with what it followed: the keyboard goes to the device.
    if (document.activeElement === document.body) document.querySelector<HTMLElement>(`[data-box-id="${CSS.escape(node.id)}"] > .node > [data-item]`)?.focus();
  };
  const press = () => {
    if (!from.length) return connects.pickTrack(node.id, "sidechain");
    const r = at.current!.getBoundingClientRect();
    showMenu({ x: r.left, y: r.bottom + 4 });
  };
  return (
    <div ref={at} className="listens" data-listens={node.id}>
      {/* On a plate like a device's, above the cables that end at it. */}
      <div className="node"><Button small label={from.length ? `Sidechain: ${name}, ${node.name}` : `Sidechain… for ${node.name}`} onPress={press}>{from.length ? `Sidechain: ${name}` : "Sidechain…"}</Button></div>
      {menu && <ActionsAt at={menu} label={`Sidechain: ${name}`} onClose={() => showMenu(undefined)}
        items={[{ name: "Change…", onPress: () => connects.pickTrack(node.id, "sidechain") }, { name: "Remove", onPress: () => void remove() }]} />}
      {no && no.at === from.join() && <p ref={said} className="bad" role="alert">{no.why}</p>}
    </div>
  );
}

const TAPS: Record<Tap, string> = { raw: "Ignore mute", after: "Post-fader", before: "Pre-fader" };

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
