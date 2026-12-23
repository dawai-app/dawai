import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// Port 4173, Vite's usual one, belongs to another app on this Mac.
export default defineConfig({
  root: fileURLToPath(new URL(".", import.meta.url)),
  plugins: [react()],
  server: { port: 5310, strictPort: true, fs: { allow: ["../.."] } },
  build: { outDir: "../../dist/gallery", emptyOutDir: true },
});
