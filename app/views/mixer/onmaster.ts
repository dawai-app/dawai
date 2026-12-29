// What stands for Master's devices in Song's row and in Master's column: each device, and each rack as one thing.
import { failed } from "../../look/index.ts";
import { rackState } from "../graph/rack.tsx";
import { withWhat, type Master, type Node, type Song } from "../model.ts";

const bad = (n: Node) => !!n.lack?.wrong || failed(n.state);

/** One button. `id`: the device's, or the rack's. `holds`: the ids of all it stands for. `coming`: all of it is new.
 *  `someNew`: a rack in which only some of the devices are. */
export interface OnMaster { id: string; holds: readonly string[]; rack?: true; name: string; state?: string; bad: boolean; coming: boolean; someNew?: true; label: string; title: string }

export function onMaster(song: Pick<Song, "racks">, m: Master): OnMaster[] {
  const racks = new Map((song.racks ?? []).filter((r) => r.track === m.id).map((r) => [r.id, r])), seen = new Set<string>();
  const coming = (n: Node) => !!m.coming?.boxes.has(n.id);
  return m.nodes.filter((n) => !n.inside).flatMap((n): OnMaster[] => {
    const rack = n.rack === undefined ? undefined : racks.get(n.rack);
    if (!rack) return [{ id: n.id, holds: [n.id], name: n.name, state: n.state, bad: bad(n), coming: coming(n),
      label: [withWhat(n), n.state, n.lack?.why].filter(Boolean).join(", "), title: n.lack ? `${withWhat(n)}. ${n.lack.why}` : [withWhat(n), n.state].filter(Boolean).join(", ") }];
    if (seen.has(rack.id)) return [];
    seen.add(rack.id);
    // It says of itself what it says folded in a graph.
    const inside = [...m.nodes, ...m.controls].filter((x) => x.rack === rack.id), { state, bad: wrong } = rackState(rack, inside, false);
    const names = inside.map((x) => x.name).join(", "), why = inside.find((x) => x.lack?.wrong)?.lack?.why;
    // As on the rack in "Whole song": it's dashed all round only when every device in it is new.
    const devices = m.nodes.filter((x) => x.rack === rack.id), all = devices.every(coming);
    const some = all ? [] : devices.flatMap((x) => { const by = m.coming?.boxes.get(x.id); return by ? [`new in it: ${x.name}, ${by.who.name}: ${by.text}`] : []; });
    return [{ id: rack.id, holds: [rack.id, ...inside.map((x) => x.id)], rack: true, name: rack.name, state, bad: !!wrong, coming: all, ...(some.length && { someNew: true as const }),
      label: [rack.name, "rack", state, why, `with ${names}`, ...some].filter(Boolean).join(", "), title: why ?? `Rack: ${names}` }];
  });
}
