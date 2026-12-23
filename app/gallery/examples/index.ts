// Other epics' files, as they'd be: `&examples` adds them, and with `&examples=broken` some of them fail. dawai has none of them.
import { listed, type Lanes, type Over, type Slots, type Tab, type Tools } from "../../views/slot.ts";
import { slots } from "../../views/slots.ts";

const all = <T extends { order: number; id: string }>(a: readonly T[], b: readonly T[]) => [...a, ...b].sort((x, y) => x.order - y.order);
export const withExamples: Slots = {
  tabs: all(slots.tabs, listed(import.meta.glob<Tab>("./tabs/*.tsx", { eager: true, import: "default" }))),
  lanes: all(slots.lanes, listed(import.meta.glob<Lanes>("./lanes/*.tsx", { eager: true, import: "default" }))),
  over: all(slots.over, listed(import.meta.glob<Over>("./over/*.ts", { eager: true, import: "default" }))),
  tools: all(slots.tools, listed(import.meta.glob<Tools>("./tools/*.tsx", { eager: true, import: "default" }))),
};
