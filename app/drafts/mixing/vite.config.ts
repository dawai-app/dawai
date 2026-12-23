import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// In app/: npx vite --config drafts/mixing/vite.config.ts
export default defineConfig({
  root: fileURLToPath(new URL(".", import.meta.url)),
  plugins: [react()],
  server: { port: 5320, strictPort: true, fs: { allow: ["../.."] } },
});
