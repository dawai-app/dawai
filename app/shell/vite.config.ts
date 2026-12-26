import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// Only main.ts and what it takes in from this folder. Electron and Node are in the app already.
export default defineConfig({
  root: fileURLToPath(new URL(".", import.meta.url)),
  build: { ssr: "main.ts", outDir: "../dist/shell", emptyOutDir: true, rolldownOptions: { external: ["electron"] } },
});
