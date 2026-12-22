import { createRoot } from "react-dom/client";
import { Controls } from "./controls.tsx";
import { Views } from "./views.tsx";

// Without ?view it shows the shared controls.
createRoot(document.getElementById("root")!).render(new URLSearchParams(location.search).has("view") ? <Views /> : <Controls />);
