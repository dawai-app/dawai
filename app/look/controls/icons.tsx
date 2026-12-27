import { cannotYet } from "./basic.tsx";

/** Each icon's lines, on a 16 px square, as drawn in the design. */
const ICONS = {
  browser: <><path d="M2.5 3h11M2.5 8h5M2.5 13h5" /><circle cx="11" cy="10" r="2.6" /><path d="M13 12l2 2" /></>,
  agents: <path d="M2.5 3h11v8h-6l-3 2.5V11h-2z" />,
  stop: <><path d="M8 2.5l5.5 10h-11z" /><path d="M2 2.5l12 11.5" /></>,
};
export type IconName = keyof typeof ICONS;

export const Icon = ({ name }: { name: IconName }) => <svg className="icon" viewBox="0 0 16 16" aria-hidden>{ICONS[name]}</svg>;

/** A button with only an icon. `label`: its name, read aloud. `hint`: what pointing at it says, and what the keyboard shows.
 *  `count`: a number beside the icon, and `counted`: what a screen reader says of it. `pressed`: makes it an on/off button,
 *  which looks pressed rather than bright. */
export function IconButton({ icon, label, hint, count, counted, pressed, cannot, onPress }: { icon: IconName; label: string; hint: string; count?: number; counted?: string; pressed?: boolean; cannot?: string; onPress: () => void }) {
  return (
    <button type="button" className="button icon-button" aria-label={label} aria-description={counted} aria-pressed={pressed} title={hint} {...cannotYet(cannot, onPress)}>
      <Icon name={icon} />
      {!!count && <span className="count" aria-hidden>{count}</span>}
    </button>
  );
}
