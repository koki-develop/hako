import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  build: {
    // The WebKit of the oldest macOS in `src-tauri/tauri.conf.json`.
    target: "safari16.1",
    // Writes the licenses of the packages in the page to dist/.vite/license.md.
    license: true,
    // Each window has a page of its own.
    rolldownOptions: {
      input: [
        "launcher.html",
        "over.html",
        "settings.html",
        "permissions.html",
        "steps.html",
        "switcher.html",
        "toast.html",
        "welcome.html",
        "install.html",
        "ai.html",
        "quit.html",
        "bots.html",
        "translation.html",
        "translation-card.html",
      ],
    },
  },
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  test: {
    environment: "jsdom",
    setupFiles: ["./vitest.setup.ts"],
    include: ["src/**/*.spec.{ts,tsx}", "src-tauri/casks/*.spec.ts"],
    // Vitest leaves style sheets empty otherwise, and a test reads one.
    css: true,
    // What a test spies on is put back before the next one.
    restoreMocks: true,
  },
});
