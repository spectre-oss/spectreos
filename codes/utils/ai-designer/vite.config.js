import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

export default defineConfig({
  plugins: [svelte()],
  build: {
    outDir: "web/generated",
    emptyOutDir: true,
    lib: {
      entry: "frontend/main.js",
      name: "Designer",
      formats: ["iife"],
      fileName: () => "designer.js",
      cssFileName: "designer",
    },
  },
});
