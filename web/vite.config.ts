import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Vite config for the Remo PWA. See docs/ANALISIS.md 9.
export default defineConfig({
  plugins: [react()],
  server: {
    host: true,
    port: 5173,
    // Proxy API calls to the Rust backend so the browser stays same-origin (no CORS in dev).
    proxy: {
      "/api": { target: "http://127.0.0.1:8080", changeOrigin: true },
    },
  },
});
