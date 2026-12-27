// What stands in place of the next 8 bars while dawai or the sound isn't well.
import { useLayoutEffect, useMemo, useRef } from "react";
import { Blank } from "../look/index.ts";
import { LAST_LOST, LOST, MAYBE, canSilence, kept, notYet, type Act, type Fault, type Saved, type Trouble } from "./model.ts";

/** Instead of the next 8 bars, which mean nothing while nothing plays. */
export function SoundTrouble({ trouble, none, act, saved, fault, quit }: { trouble: Trouble; none: boolean; act: Act; saved: Saved; fault?: Fault; quit?: string }) {
  const cannot = notYet(act, "startSound"), again = cannot ? undefined : { name: "Restart dawai", main: true, onPress: act.startSound };
  // When the button goes, the keyboard goes to the message. Read while drawing: afterwards the button has lost it.
  const road = useRef<HTMLDivElement>(null), silences = canSilence(act, trouble, fault);
  const had = useMemo(() => !silences && !!road.current?.contains(document.activeElement), [silences]);
  useLayoutEffect(() => {
    if (had && trouble === "fault") road.current?.focus();
  }, [had]);
  return (
    <div className={"road" + (none ? " grows" : "")} ref={road} {...(trouble === "fault" && { tabIndex: -1, "data-read": true })}>
      {trouble === "lost" && <Blank wide aloud title="Reconnecting to the sound…">The music may still be playing. Until it’s back you can look around, but not change anything.</Blank>}
      {trouble === "away" && <Blank wide aloud title="Can’t reach dawai">This window keeps trying. If you still hear music, leave dawai open. {kept(saved, MAYBE, "If it has stopped, everything you and agents did is gone, because this song wasn’t saved.", "Your last changes weren’t saved. If dawai has stopped, they’re gone.")}</Blank>}
      {trouble === "ended" && <Blank wide aloud title="dawai has stopped" action={again}>
        {kept(saved, fault ? MAYBE : "Your song is saved.", LOST, LAST_LOST)}{cannot && " Open dawai again to start it."}
      </Blank>}
      {trouble === "starting" && (saved === "yes" ? <Blank wide aloud title="Starting the sound again…">Your song is saved. It’ll be paused where it stopped.</Blank>
        : <Blank wide aloud title="Starting dawai again…">{kept(saved, "", "What you and agents did wasn’t saved.", LAST_LOST)}</Blank>)}
      {trouble === "stopped" && <Blank wide aloud failed title={saved === "yes" ? "The sound has stopped" : "dawai has stopped"} action={again}>
        {kept(saved, "Something went wrong in the part of dawai that plays. Your song is saved, up to the last second.", `Something went wrong. ${LOST}`, `Something went wrong. ${LAST_LOST}`)}{cannot && " Open dawai again to start it."}
      </Blank>}
      {trouble === "fault" && <Blank wide aloud failed title={fault?.title ?? "Something went wrong in dawai"} action={silences ? { name: "Silence it", main: true, onPress: act.silence } : undefined}>{fault?.text} {quit} {kept(saved, MAYBE, LOST, LAST_LOST)}</Blank>}
      {trouble === "other" && <Blank wide aloud title="dawai was updated while it was running">
        This window can’t show your song until you quit dawai and open it again. Any music goes on until then. {quit}
      </Blank>}
    </div>
  );
}
