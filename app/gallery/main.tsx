import { createRoot } from "react-dom/client";
import { Controls } from "./controls.tsx";
import { Patch } from "./patch.tsx";
import { Pretending } from "./pretend.tsx";
import { Views } from "./views.tsx";

// Without ?view or ?patch it shows the shared controls.
const ask = new URLSearchParams(location.search);
createRoot(document.getElementById("root")!).render(ask.has("pretend") ? <Pretending /> : ask.has("view") ? <Views /> : ask.has("patch") ? <main className="patch-page"><Patch many={ask.get("patch") === "many"} /></main> : <Controls />);
