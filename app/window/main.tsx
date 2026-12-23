// The window a person opens, on the dawai that's running. Whoever hands out this page answers /where.
import { createRoot } from "react-dom/client";
import { Dawai } from "../link/dawai.ts";
import { Live } from "../link/live.tsx";
import { connectTo, read } from "../link/socket.ts";

const dawai = new Dawai(connectTo(async () => read(await fetch("/where", { cache: "no-store" }))));
addEventListener("pagehide", () => dawai.close()); // the music goes on
createRoot(document.getElementById("root")!).render(<Live dawai={dawai} />);
