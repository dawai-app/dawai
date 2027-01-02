// The saved racks in the browser: a row for each, under what kind it is.
import type { ReactNode } from "react";
import { Icon, Row, type Action, type RefusalProps } from "../../look/index.ts";
import type { SavedRack } from "../../link/messages.ts";
import { Matching } from "./matching.tsx";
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

/** `coming`: it's on its way into the song. `says`: "Playing", or why a press wasn't heard, which stands where what's in it
 *  did. `naming`: the field its new name is typed in, which has the row to itself. */
export function RackRow({ rack, searching, chosen, coming, matching, says, plays, naming, refusal, actions }: { rack: SavedRack; searching: boolean; chosen: boolean; coming: boolean; matching?: boolean; says?: string; plays?: boolean; naming?: ReactNode; refusal?: RefusalProps; actions: Action[] }) {
  const name = rackName(rack), holds = rack.holds?.join(", "), kind = rack.sort === "instrument" ? "Instrument rack" : "Effect rack";
  // Why it can't be used may be cut short in the row, so the bar at the bottom says it whole.
  const cant = rack.wrong === "newer" ? "Needs a newer dawai" : rack.wrong && "Can’t be read";
  return (
    <Row id={`sound-rack-${rack.saved}`} flat title="" past={rack.wrong === "newer"} hint={cant ?? name} refusal={refusal}
      what={<>
        <Icon name="rack" />
        {naming ?? <span className="name" data-hint={cant ?? name}>{name}</span>}
        {naming ? null : cant ? <span className={rack.wrong === "newer" ? "dim" : "cant"} data-hint={cant}>{cant}</span>
          : coming && matching ? <Matching className="coming"><span className="dim coming">Adding…</span></Matching>
          : coming ? <span className="dim coming">Adding…</span>
          : says ? <span className={plays ? "says" : "says dim"}>{says}</span>
          /* In one box, so that with no room they take none from the name. */
          : <span className="rest">
            <span className="dim holds" data-hint={holds}><span>{searching ? `${kind} · ${holds}` : holds}</span></span>
            {rack.by !== undefined && <span className="dim by" data-hint={`by ${rack.by}`}>by {rack.by}</span>}
          </span>}
        {chosen && <i data-chosen hidden />}
        {coming && <i data-coming hidden />}
      </>}
      actions={actions} />
  );
}
