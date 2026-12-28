// What a sound cable of a track's graph stands for. It offers "Disconnect" where its device's panel has "Remove".
import type { Channel, Node, SoundWay } from "../model.ts";
import type { Cut } from "./cuts.tsx";

const SILENCE = "It would silence everything.";

/** The cable drawn from one device to another, or to or from the level (nothing). `moving`: it's drawn to a device whose
 *  knobs the sound moves. */
export function soundCut(track: Channel, from: Node | undefined, to: Node | undefined, moving = false): Cut | undefined {
  const named = (id: string) => track.nodes.find((n) => n.id === id)?.name ?? "Level";
  const master = track.id === "main";
  // On Master what comes after the level hears it through this one cable.
  if (!from) return master && to ? { title: `Level → ${to.name}`, items: [{ name: "Disconnect", why: SILENCE }] } : undefined;
  const dest = to?.id ?? track.id;
  const ways = (node: Node, into: string): { way: SoundWay; node: Node }[] => (node.ways ?? []).filter((w) => w.to === into && !!w.knob === moving).map((way) => ({ way, node }));
  const all = ways(from, dest);
  // Out of a Notes box and on from there: the one line stands for both.
  const box = from.inside !== undefined && to?.id !== from.inside && to?.inside !== from.inside ? track.nodes.find((n) => n.id === from.inside) : undefined;
  if (box && !moving) all.push(...ways(from, box.id), ...ways(box, dest));
  if (!all.length) return undefined;
  // Master's level with nothing else going into it: that's the last cable into its end.
  const last = master && !to && !track.alsoMixes?.length;
  return {
    title: `${from.name} → ${named(dest)}`,
    items: all.map(({ way, node }) => {
      const off = way.stays || (last && all.length === 1);
      const name = moving ? `Disconnect ${way.knob!.says}` : all.length === 1 ? "Disconnect" : `Disconnect ${node.name} from ${named(way.to)}`;
      return off ? { name, why: SILENCE } : { link: way.id, name: moving && all.length === 1 ? "Disconnect" : name };
    }),
  };
}
