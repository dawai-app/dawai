// "Use" makes the new sound as loud as the old one, which dawai finds out by playing both where nobody hears them. That's
// mostly over at once, so the sound's row says so only after half a second, or the press would look missed.
import { useEffect, useState, type ReactNode } from "react";

const SOON = 500;

/** Stands in a row while its sound takes another's place. `children`: what stands there until then. */
export function Matching({ className = "", children }: { className?: string; children?: ReactNode }) {
  const [long, slow] = useState(false);
  useEffect(() => {
    const t = setTimeout(() => slow(true), SOON);
    return () => { clearTimeout(t); };
  }, []);
  return long ? <span className={`dim matching ${className}`} role="status">Matching level…</span> : children;
}
