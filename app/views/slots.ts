// Every lane, tab, drawing and note tool, found by its file. What they're given and give back is in slot.ts.
import { listed, type Lanes, type Over, type Slots, type Tab, type Tools } from "./slot.ts";

export const slots: Slots = {
  tabs: listed(import.meta.glob<Tab>("./tabs/*.tsx", { eager: true, import: "default" })),
  lanes: listed(import.meta.glob<Lanes>("./lanes/*.tsx", { eager: true, import: "default" })),
  over: listed(import.meta.glob<Over>("./over/*.ts", { eager: true, import: "default" })),
  tools: listed(import.meta.glob<Tools>("./tools/*.tsx", { eager: true, import: "default" })),
};
