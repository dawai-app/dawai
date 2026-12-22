import { createRoot } from "react-dom/client";
import { Controls } from "./controls.tsx";
import "./gallery.css";

createRoot(document.getElementById("root")!).render(<Controls />);
