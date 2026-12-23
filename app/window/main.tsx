// The window a person opens, on the dawai that's running. Whoever hands out this page answers /where.
import { createRoot } from "react-dom/client";
import { Dawai } from "../link/dawai.ts";
import { Live } from "../link/live.tsx";
import { connectTo, read } from "../link/socket.ts";

// Cmd Q only closes the browser it's in.
const QUIT = "To quit dawai, press Control C in the Terminal window you started it from.";

const dawai = new Dawai(connectTo(async () => read(await fetch("/where", { cache: "no-store" }))));
addEventListener("pagehide", () => dawai.close()); // the music goes on
addEventListener("pageshow", (e) => { if (e.persisted) location.reload(); }); // the browser had kept the page, but its connection is closed for good
createRoot(document.getElementById("root")!).render(<Live dawai={dawai} quit={QUIT} />);
