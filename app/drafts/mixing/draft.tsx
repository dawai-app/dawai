// A draft of what mixing and mastering adds to the views: only what isn't in app/views yet.
// Delete each part when its screen is built. ?state= is one of STATES in state.ts.
import { createRoot } from "react-dom/client";
import { Choices, Menu } from "../../look/index.ts";
import "../../views/views.css";
import "./draft.css";
import { MasterTab } from "./master.tsx";
import { Mixer } from "./mixer.tsx";
import { STATES, nothing, st } from "./state.ts";

createRoot(document.getElementById("root")!).render(
  <div className="draft">
    <main>
      <div className="pair"><span className="dim">Draft</span><Menu label="State" options={Object.values(STATES)} value={STATES[st]} onChoose={(v) => { location.search = "?state=" + Object.entries(STATES).find(([, name]) => name === v)![0]; }} /></div>
      <Mixer />
    </main>
    <aside className="side" aria-label="Master">
      <Choices tabs label="Panel" options={["Agents", "Sounds", "Master"] as const} value="Master" onChoose={nothing} />
      <div className="scrolls"><MasterTab /></div>
    </aside>
  </div>,
);
