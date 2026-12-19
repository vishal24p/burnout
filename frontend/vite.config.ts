import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import styles from "./src/styles/routes.json";
import designStates from "./src/design-states.json";

export default defineConfig({
  base: "./",
  build: { outDir: "../desktop/ui-dist", emptyOutDir: true },
  plugins: [
    svelte(),
    {
      name: "burnout-desktop-routes",
      closeBundle() {
        const out = resolve("../desktop/ui-dist");
        const html = readFileSync(resolve(out, "index.html"), "utf8");
        mkdirSync(resolve(out, "screens"), { recursive: true });
        for (const [page, { view }] of Object.entries(designStates)) {
          const sheets = styles[view as keyof typeof styles];
          const css = sheets
            .map((name) => readFileSync(`src/styles/${name}.css`, "utf8"))
            .join("\n");
          const sheet = page + ".css";
          writeFileSync(resolve(out, "screens", sheet), css);
          const links = `<link rel="icon" href="../assets/burnout-logo.svg"><link rel="stylesheet" href="../fonts/geist.css"><link rel="stylesheet" href="./${sheet}">`;
          writeFileSync(
            resolve(out, "screens", page + ".html"),
            html
              .replaceAll('"./assets/', '"../assets/')
              .replace("</head>", links + "\n</head>"),
          );
        }
        cpSync("../ui/assets", resolve(out, "assets"), { recursive: true });
        cpSync("../ui/fonts", resolve(out, "fonts"), { recursive: true });
        const logo = readFileSync("../ui/assets/burnout-logo.svg", "utf8");
        writeFileSync(
          resolve(out, "assets/burnout-logo-light.svg"),
          logo
            .replace(/<metadata>.*?<\/metadata>/gs, "")
            .replace('fill="url(#bg)"', 'fill="#f2e6e1"')
            .replace('fill="url(#glow)"', 'fill="url(#glow)" opacity=".35"'),
        );
      },
    },
  ],
});
