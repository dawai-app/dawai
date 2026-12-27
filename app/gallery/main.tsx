import { createRoot } from "react-dom/client";
import { KEPT, remember } from "../views/layout.ts";
import { Controls } from "./controls.tsx";
import { Graph } from "./graph.tsx";
import { Low } from "./lowgraph.tsx";
import { LowMixer } from "./lowmixer.tsx";
import { Mixer } from "./mixer.tsx";
import { Patch } from "./patch.tsx";
import { Pretending } from "./pretend.tsx";
import { Views } from "./views.tsx";

// Without ?view or ?patch it shows the shared controls.
const ask = new URLSearchParams(location.search);
// The window here starts with Agents and Pinned open and the browser shut, so that most tests have what they look at. With &layout=first it starts as when dawai is first opened.
if (ask.get("layout") !== "first" && localStorage.getItem(KEPT) === null) remember({ browser: false, agents: true, pinned: ask.get("pinned") !== "0" });
createRoot(document.getElementById("root")!).render(ask.has("mixer") ? <Pretending as={Mixer} /> : ask.has("lowmixer") ? <Pretending as={LowMixer} /> : ask.has("graph") ? <Pretending as={Graph} /> : ask.has("lowgraph") ? <Pretending as={Low} /> : ask.has("pretend") ? <Pretending /> : ask.has("view") ? <Views /> : ask.has("patch") ? <main className="patch-page"><Patch many={ask.get("patch") === "many"} /></main> : <Controls />);
