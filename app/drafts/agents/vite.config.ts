import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

export default defineConfig({
  root: fileURLToPath(new URL(".", import.meta.url)),
  plugins: [react()],
  server: { port: 5316, strictPort: true, fs: { allow: ["../.."] } },
  build: { outDir: "../../dist/drafts-agents", emptyOutDir: true },
});
