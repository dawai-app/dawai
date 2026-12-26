import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import { readyPlayers } from "../ready.ts";

export default defineConfig({
  root: fileURLToPath(new URL(".", import.meta.url)),
  plugins: [react(), readyPlayers()],
  build: { outDir: "../dist/window", emptyOutDir: true },
});
