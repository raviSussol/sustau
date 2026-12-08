import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

// Tauri loads the built UI from ./dist (src-tauri/tauri.conf.json → frontendDist).
export default defineConfig({
  plugins: [solid()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**"] } },
  build: { target: "safari17" },
});
