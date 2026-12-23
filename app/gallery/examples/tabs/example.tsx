// A tab that takes scrolling, keys and dropped sounds for itself, and remembers how far it was scrolled.
import { useEffect, useRef, useState } from "react";
import { useKept, useOpened } from "../../../views/kept.ts";
import { tab, type TabPart } from "../../../views/slot.ts";

export default tab({ order: 90, name: () => "Example", for: (t) => t.id !== "voice", Show: Example, Tools: () => <p className="dim">Its tools</p> });

function Example(p: TabPart) {
  if (new URLSearchParams(location.search).get("examples") === "broken") throw new Error("this tab always fails");
  const ref = useRef<HTMLDivElement>(null), reads = useRef<HTMLElement>(null), [said, say] = useKept(p.kept, "said", "nothing yet"), [opened, count] = useState(0);
  useOpened<string>(p, (at) => { say(`opened at ${at}`); count((n) => n + 1); });
  useEffect(() => {
    const e = ref.current!, show = (n: number) => { p.kept.put("scrolled", n); reads.current!.textContent = String(n); };
    show(p.kept.get("scrolled", 0));
    // Up and down, as far as 1000. The rest goes on.
    const wheel = (w: WheelEvent) => {
      const was = p.kept.get("scrolled", 0), to = Math.max(0, Math.min(1000, was + w.deltaY));
      if (w.metaKey || Math.abs(w.deltaX) > Math.abs(w.deltaY) || to === was) return;
      w.preventDefault();
      show(to);
    };
    e.addEventListener("wheel", wheel, { passive: false });
    return () => e.removeEventListener("wheel", wheel);
  }, []);
  return (
    <div ref={ref} className="lane example" tabIndex={0} role="group" aria-label="Example"
      onKeyDown={(e) => { if (!"1m".includes(e.key)) return; e.preventDefault(); say(`pressed ${e.key}`); }}
      onDragOver={(e) => { if (sound(e.dataTransfer)) e.preventDefault(); }}
      onDrop={(e) => { if (!sound(e.dataTransfer)) return; e.preventDefault(); say("took a sound"); }}>
      <p className="inside"><span>Scrolled <b ref={reads} />, {said}, opened {opened} times</span></p>
    </div>
  );
}

const sound = (d: DataTransfer) => [...d.items].some((i) => i.type.startsWith("audio/"));
