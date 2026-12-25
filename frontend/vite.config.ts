import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { cpSync } from "node:fs";
import { resolve } from "node:path";

export default defineConfig({
  base: "./",
  build: { outDir: "../desktop/ui-dist", emptyOutDir: true },
  plugins: [
    svelte(),
    {
      name: "burnout-desktop-assets",
      closeBundle() {
        const out = resolve("../desktop/ui-dist");
        cpSync("../ui/assets", resolve(out, "assets"), { recursive: true });
        cpSync("../ui/fonts", resolve(out, "fonts"), { recursive: true });
      },
    },
  ],
});
