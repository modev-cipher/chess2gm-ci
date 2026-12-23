import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { assertClientImport } from "../../scripts/import-boundaries.mjs";
export default defineConfig({
  plugins: [
    {
      name: "chess2gm-runtime-boundaries",
      enforce: "pre",
      resolveId(source, importer) {
        if (importer) assertClientImport(source, importer);
        return null;
      },
    },
    react(),
    tailwindcss(),
  ],
  server: {
    host: process.env.TAURI_DEV_HOST || "127.0.0.1",
    port: 5173,
    strictPort: true,
    proxy: { "/api": { target: "http://127.0.0.1:3001" } },
  },
  build: { target: ["es2022", "safari16.4", "chrome111"], sourcemap: true },
});
