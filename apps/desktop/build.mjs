// Builds the interface into dist. With --serve, serves it and builds on each request.
import { cp, mkdir, readFile, rm } from "node:fs/promises";
import { build, context } from "esbuild";

/** `import icons from "solar:"` gives the icons listed here and nothing else. */
const NAMES = [
  "widget-5",
  "tuning-2",
  "rocket-2",
  "gamepad",
  "history",
  "settings",
  "trash-bin-minimalistic",
];
const solar = {
  name: "solar",
  setup({ onResolve, onLoad }) {
    onResolve({ filter: /^solar:$/ }, () => ({ path: "solar", namespace: "solar" }));
    onLoad({ filter: /.*/, namespace: "solar" }, async () => {
      const file = new URL("node_modules/@iconify-json/solar/icons.json", import.meta.url);
      const { icons } = JSON.parse(await readFile(file, "utf8"));
      const chosen = {};
      for (const name of NAMES) {
        chosen[name] = [icons[`${name}-linear`].body, icons[`${name}-bold`].body];
      }
      return { contents: JSON.stringify(chosen), loader: "json" };
    });
  },
};

const serve = process.argv.includes("--serve");
await rm("dist", { recursive: true, force: true });
await mkdir("dist");
await cp("ui/index.html", "dist/index.html");
const options = {
  entryPoints: { main: "ui/src/main.ts", style: "ui/style.css" },
  outdir: "dist",
  bundle: true,
  format: "esm",
  target: ["chrome120", "safari17"],
  minify: !serve,
  loader: { ".woff2": "file" },
  assetNames: "[name]",
  plugins: [solar],
  logLevel: "warning",
};
if (serve) {
  const { port } = await (await context(options)).serve({
    servedir: "dist",
    host: "127.0.0.1",
    port: 1420,
  });
  console.log(`http://127.0.0.1:${port}`);
} else {
  await build(options);
}
