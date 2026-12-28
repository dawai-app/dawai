// The saved racks in the browser: a row for each, under what kind it is.
import { Icon, Row, type RefusalProps } from "../../look/index.ts";
import type { SavedRack } from "../../link/messages.ts";
import { begins, isShort } from "../short.ts";

export const rackName = (r: SavedRack) => r.name || "Rack"; // a damaged one may have none

/** Whether what's typed is in its name or in what's inside. One or two letters only begin a word. */
export function found(r: SavedRack, typed: string) {
  const text = [r.name, ...(r.holds ?? [])].join(" ");
  return isShort(typed) ? begins(text, typed) : text.toLowerCase().includes(typed.trim().toLowerCase());
}

/** By name, under "Instruments", "Effects" (a rack with only controls too) and those that can't be used. */
export function headings(all: readonly SavedRack[]): [string, SavedRack[]][] {
  const by = (is: (r: SavedRack) => boolean) => all.filter(is).sort((a, b) => a.name.localeCompare(b.name) || a.saved - b.saved);
  return ([
    ["Instruments", by((r) => r.sort === "instrument")],
    ["Effects", by((r) => r.sort === "effect" || r.sort === "control")],
    ["Can’t be used", by((r) => r.wrong !== undefined)],
  ] as [string, SavedRack[]][]).filter(([, rows]) => rows.length);
}

export function RackRow({ rack, searching, chosen, refusal, onMenu }: { rack: SavedRack; searching: boolean; chosen: boolean; refusal?: RefusalProps; onMenu: () => void }) {
  const name = rackName(rack), holds = rack.holds?.join(", "), kind = rack.sort === "instrument" ? "Instrument rack" : "Effect rack";
  return (
    <Row id={`sound-rack-${rack.saved}`} flat title="" past={rack.wrong === "newer"} hint={name} refusal={refusal}
      what={<>
        <Icon name="rack" />
        <span className="name" data-hint={name}>{name}</span>
        {rack.wrong === "newer" ? <span className="dim">Needs a newer dawai</span>
          : rack.wrong ? <span className="cant">Can’t be read</span>
          : <span className="dim holds" data-hint={holds}>{searching ? `${kind} · ${holds}` : holds}</span>}
        {rack.by !== undefined && !rack.wrong && <span className="dim by">by {rack.by}</span>}
        {chosen && <i data-chosen hidden />}
      </>}
      actions={[{ name: "⋯", label: `${name} menu`, onPress: onMenu }]} />
  );
}
