import fs from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { pathToFileURL } from "node:url";

const source = process.argv[2];
if (!source) throw new Error("usage: npm run cuts -- <sync-the-cuts>/public");

const NOT_CUTS = new Set(["12-landscape", "clip", "example", "image"]);
const FACE = /new URL\('StencilGothic\.ttf', import\.meta\.url\)\.href/g;
const HOME = /new URL\('[./]+', import\.meta\.url\)/g;
const KIT = "virtual:kit";

const require = createRequire(import.meta.url);
const { rolldown } = await import(pathToFileURL(createRequire(require.resolve("vite")).resolve("rolldown")).href);
const font = fs.readFileSync(require.resolve("@fontsource/saira-stencil-one/files/saira-stencil-one-latin-400-normal.woff2"));
const out = path.resolve(import.meta.dirname, "../../ui/cuts");

const plugin = {
  name: "cuts",
  resolveId: (id) => (id === KIT ? id : null),
  load: (id) => (id === KIT ? `export { choiceSet, laneSet, paint } from ${JSON.stringify(path.resolve(source, "kit/chassis.js"))};` : null),
  transform: (code) => code.replace(HOME, '"https://cuts.invalid/"').replace(FACE, () => JSON.stringify(`data:font/woff2;base64,${font.toString("base64")}`)),
};

async function bundle(input, file) {
  const built = await rolldown({ input, logLevel: "warn", plugins: [plugin], treeshake: { moduleSideEffects: (id) => !id.includes("/kit/") || id.includes("/vendor/") } });
  const { output } = await built.generate({ codeSplitting: false, format: "esm", minify: true });
  if (output.length !== 1) throw new Error(`${file} needs ${output.length} files`);
  if (output[0].code.includes("import.meta")) throw new Error(`${file} loads another file`);
  fs.writeFileSync(path.join(out, file), output[0].code);
}

fs.mkdirSync(path.join(out, "kit"), { recursive: true });
for (const old of fs.readdirSync(out).filter((f) => f.endsWith(".js"))) fs.rmSync(path.join(out, old));
const names = fs.readdirSync(path.join(source, "viz")).filter((f) => f.endsWith(".js") && !NOT_CUTS.has(path.basename(f, ".js")));
await Promise.all([bundle(KIT, "kit/kit.js"), ...names.map((f) => bundle(path.resolve(source, "viz", f), f))]);
console.log(`${names.length} cuts in ${out}`);
