// A heading in the browser's lists that folds what's under it, and what the browser remembers of that on this computer,
// never in the song: which half is shown and which headings are folded.
import { useState, type CSSProperties, type ReactNode } from "react";
import { Icon, type IconName } from "../../look/index.ts";

export type Half = "Devices" | "Files";
/** The headings that fold. `song` is the open song's own row. */
export type Group = "instruments" | "effects" | "racks" | "song" | "sounds" | "folders";
interface Kept { half: Half; folded: Group[] }

const KEPT = "dawai.browser";
const FIRST: Kept = { half: "Devices", folded: [] };
// For a browser with no storage: it's then kept for as long as the window is open.
let held = FIRST;

function remembered(): Kept {
  try {
    const text = localStorage.getItem(KEPT);
    if (text === null) return FIRST;
    const { half, folded } = JSON.parse(text) as Partial<Kept>;
    return { half: half === "Files" ? "Files" : "Devices", folded: Array.isArray(folded) ? folded : [] };
  } catch {
    return held; // no storage, or it isn't ours
  }
}

export function useBrowser() {
  const [kept, setKept] = useState(remembered);
  const change = (by: (now: Kept) => Kept) => setKept((now) => {
    const next = by(now);
    held = next;
    try {
      localStorage.setItem(KEPT, JSON.stringify(next));
    } catch {}
    return next;
  });
  return {
    half: kept.half,
    show: (half: Half) => change((k) => ({ ...k, half })),
    open: (group: Group) => !kept.folded.includes(group),
    fold: (group: Group, open: boolean) => change((k) => ({ ...k, folded: [...k.folded.filter((g) => g !== group), ...(open ? [] : [group])] })),
  };
}

/** The heading's row. Folded, it says how many things it holds. `says` stands at its right when it's open. `depth`: how far
 *  in it stands. `children`: more words on the row, which aren't part of the heading's name. */
export function Fold({ id, name, icon, open, holds, says, depth = 0, now, onFold, children }: {
  id: string;
  name: string;
  icon?: IconName;
  open: boolean;
  holds?: number | string;
  says?: string;
  depth?: number;
  now?: boolean; // it's the one that's open in the window
  onFold: (open: boolean) => void;
  children?: ReactNode;
}) {
  const side = open ? says : says ?? holds;
  return (
    <li className={now ? "day fold is-song" : "day fold"} style={{ "--depth": depth } as CSSProperties}>
      <button type="button" id={`fold-${id}`} data-item aria-expanded={open} onClick={() => onFold(!open)}>
        <Icon name={open ? "down" : "right"} />
        {icon && <Icon name={icon} />}
        <span className="name" data-hint={name}>{name}</span>
        {side !== undefined && <span className="at-end">{side}</span>}
      </button>
      {children}
    </li>
  );
}
