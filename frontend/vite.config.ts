import { readFileSync } from "node:fs";
import path from "node:path";

import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { type Plugin, defineConfig } from "vite";

/** Writes `version.txt` beside `index.html`: the version of the Curvyo cloud this build belongs
 * to. `curvyo-sync-server` serves the web app only when it names the server's own version
 * (ADR 1zr0 decision 3); the desktop app ignores the file. */
function cloudVersion(): Plugin {
  return {
    name: "curvyo-cloud-version",
    apply: "build",
    generateBundle() {
      const manifest = readFileSync(path.resolve(import.meta.dirname, "../curvyo-sync-server/Cargo.toml"), "utf8");
      const version = /^version\s*=\s*"([^"]+)"/m.exec(manifest)?.[1];
      if (version === undefined) {
        throw new Error("curvyo-sync-server/Cargo.toml names no version");
      }
      this.emitFile({ type: "asset", fileName: "version.txt", source: `${version}\n` });
    },
  };
}

// https://vite.dev/config/
export default defineConfig({
  // Relative asset URLs: the same build works from the root of
  // demo.curvyo.org and from a sub-path (curvyo.github.io/curvyo/), and
  // inside the Tauri webview (docs/deploy-demo.md).
  base: "./",
  plugins: [react(), tailwindcss(), cloudVersion()],
  resolve: {
    alias: {
      "@": path.resolve(import.meta.dirname, "./src"),
    },
  },
  // Tauri's own `devUrl` (curvyo-app/tauri.conf.json) is hardcoded to
  // http://localhost:1420 — this must match exactly, and `strictPort`
  // makes a port conflict a loud startup failure instead of Vite
  // silently drifting to a different port the webview never loads.
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
});
