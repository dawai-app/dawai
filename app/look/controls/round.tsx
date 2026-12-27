// The small round knob of a send. It's a Knob, so it does all one does: only its size, colour and what's written differ.
import { reads } from "../dial.ts";
import { trackVars } from "../tokens.ts";
import { Knob, type KnobProps } from "./dials.tsx";

/** 24 px, in the colour of the track it goes to. Its name and number are said on pointing. `unused`: a faint ring. */
export function RoundKnob({ colour, unused, ...p }: Omit<KnobProps, "size" | "onRename"> & { colour: number; unused?: boolean }) {
  return <span className={"round-knob" + (unused ? " unused" : "")} style={trackVars(colour)} title={`${p.name}: ${reads(p)}`}><Knob {...p} size="small" /></span>;
}

/** Where there can't be one: a dot that says why on pointing. */
export const NoKnob = ({ name, why }: { name: string; why: string }) => <span className="round-knob none" role="img" aria-label={`${name}: ${why}`} title={why} />;
