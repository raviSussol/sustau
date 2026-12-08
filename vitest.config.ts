import { defineConfig, mergeConfig } from "vitest/config";
import viteConfig from "./vite.config.ts";

// UI component tests (specs/design/testing.md): SolidJS in jsdom with a fake Tauri (src/test/tauri.ts).
export default mergeConfig(viteConfig, defineConfig({
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.{ts,tsx}"],
    setupFiles: ["src/test/setup.ts"],
    // the contrast check reads the real stylesheets (`?raw`); other CSS imports stay empty
    css: { include: [/src\/design\/(tokens|components)\.css/, /src\/surfaces\/(toast|panel|overlay|cursor)\.css/] },
  },
}));
