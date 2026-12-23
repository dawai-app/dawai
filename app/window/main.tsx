// The window a person opens, on the dawai that's running. Whoever hands out this page answers /where, and starts dawai.
import { createRoot } from "react-dom/client";
import { Dawai } from "../link/dawai.ts";
import { Live } from "../link/live.tsx";
import { connectTo, read, stuckAt, type Stuck } from "../link/socket.ts";

// Cmd Q only closes the browser it's in.
const QUIT = "To quit dawai, press Control C in the Terminal window you started it from.";
const AGAIN = "To try again, start dawai again in Terminal.";

const root = createRoot(document.getElementById("root")!);
let stuck: Stuck | undefined;
const show = (now?: Stuck) => { stuck = now; root.render(<Live dawai={dawai} quit={QUIT} stuck={stuck} again={AGAIN} onFirst={beginAnew} />); };
/** With First song. Whether that worked is what /where says next. */
let beginning: Promise<unknown> | undefined, begun = 0;
const beginAnew = () => {
  if (beginning) return;
  begun++;
  beginning = fetch("/first-song", { method: "POST", signal: AbortSignal.timeout(10_000) }).catch(() => {}).finally(() => { beginning = undefined; });
  show();
};

const dawai = new Dawai(connectTo(async () => {
  await beginning;
  const asked = begun, answer = await fetch("/where", { cache: "no-store" }), now = await stuckAt(answer.clone());
  if (asked !== begun) throw new Error("That was before First song was asked for");
  if (JSON.stringify(now) !== JSON.stringify(stuck)) show(now);
  return read(answer);
}));
addEventListener("pagehide", () => dawai.close()); // the music goes on
addEventListener("pageshow", (e) => { if (e.persisted) location.reload(); }); // the browser had kept the page, but its connection is closed for good
show();
