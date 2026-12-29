// The window a person opens, on the dawai that's running. The Mac app in app/shell hands out this page, answers /where, and starts dawai.
import { createRoot } from "react-dom/client";
import { Dawai } from "../link/dawai.ts";
import { Live } from "../link/live.tsx";
import type { PickFor } from "../link/messages.ts";
import type { Picking } from "../views/model.ts";
import { connectTo, read, stuckAt, type Ended, type Stuck } from "../link/socket.ts";

/** Only the Mac app, which hands out this page itself, can show the Mac's own dialog: see shell/main.ts. */
const pick = location.protocol === "dawai:" ? async (what: PickFor): Promise<Picking> => {
  const answer = await fetch("/pick", { method: "POST", body: JSON.stringify({ for: what }) });
  return answer.status === 204 || answer.status === 409 ? {} : answer.json(); // 409: it's open already
} : undefined;
const root = createRoot(document.getElementById("root")!);
let stuck: Stuck | Ended | undefined;
const show = (now?: Stuck | Ended) => { stuck = now; root.render(<Live dawai={dawai} quit="To quit dawai, press Cmd Q." stuck={stuck} onFirst={onFirst} onAgain={onAgain} pick={pick} />); };
/** Whether that worked is what /where says next. */
let beginning: Promise<unknown> | undefined, begun = 0;
const begin = (how: "/first-song" | "/start") => () => {
  if (beginning) return;
  begun++;
  beginning = fetch(how, { method: "POST", signal: AbortSignal.timeout(10_000) }).catch(() => {}).finally(() => { beginning = undefined; });
  show();
};
const onFirst = begin("/first-song"), onAgain = begin("/start");

const dawai = new Dawai(connectTo(async () => {
  await beginning;
  const asked = begun, answer = await fetch("/where", { cache: "no-store" }), now = await stuckAt(answer.clone());
  if (asked !== begun) throw new Error("That was before it was asked to start");
  if (JSON.stringify(now) !== JSON.stringify(stuck)) show(now);
  return read(answer);
}));
addEventListener("pagehide", () => dawai.close()); // the music goes on
addEventListener("pageshow", (e) => { if (e.persisted) location.reload(); }); // the browser had kept the page, but its connection is closed for good
show();
