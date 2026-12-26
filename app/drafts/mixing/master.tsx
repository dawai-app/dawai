// The Master tab's lines that aren't built: "Right now" (#1385), under "Whole song", and "Takes off" (#1383), beside Push and
// Ceiling. The rest is in views/mastering.tsx, export.tsx and measure.tsx.
import { Heading, Reading } from "../../look/index.ts";
import { is } from "./state.ts";

export const MasterTab = () => (
  <section className="stack">
    <Heading>Loudness</Heading>
    <div className="pair"><span>Right now</span><span>−11.2 LUFS</span></div>
    <Heading>Limiter</Heading>
    <div className="knobs"><Reading name="Takes off" text={is("limiter-off") ? "Off" : "2.1 dB"} meter={() => (is("limiter-off") ? 0 : 0.22)} from="right" /></div>
  </section>
);
