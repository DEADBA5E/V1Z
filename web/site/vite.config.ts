/// <reference types="vitest/config" />
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { defineConfig, type Plugin } from "vite";

const repo = path.resolve(__dirname, "../..");
const viz = process.env.VIZ_OUT ?? path.join(repo, "web/hud/public/viz");
const data = path.join(repo, "crates/milkdrop/root/data");
const textures = path.join(__dirname, "public/milkdrop/textures");
const tags = path.join(repo, "assets/presets.json");

const list = (dir: string) => (fs.existsSync(dir) ? fs.readdirSync(dir).filter((n) => !n.startsWith(".")).sort() : []);
const manifest = () => JSON.stringify({ data: list(data), textures: list(textures) });
const trusted = () => JSON.stringify(fs.existsSync(tags) ? (JSON.parse(fs.readFileSync(tags, "utf8")).trusted ?? []) : []);
const mounts: [string, string][] = [
  ["viz/", viz],
  ["milkdrop/data/", data],
];
const served: [string, string][] = [...mounts, ["presets/", path.join(__dirname, "public/presets")]];
const version = () => {
  const hash = createHash("sha256");
  for (const name of ["web.js", "web_bg.wasm"]) if (fs.existsSync(path.join(viz, name))) hash.update(fs.readFileSync(path.join(viz, name)));
  return hash.digest("hex").slice(0, 12);
};
const types: Record<string, string> = { ".js": "text/javascript", ".wasm": "application/wasm", ".milk": "text/plain; charset=utf-8" };

function renderer(): Plugin {
  return {
    name: "v1z-renderer",
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        const url = decodeURIComponent((req.url ?? "").split("?")[0]).replace(/^\//, "");
        if (url === "milkdrop/manifest.json") {
          res.setHeader("content-type", "application/json");
          return res.end(manifest());
        }
        if (url === "milkdrop/trusted.json") {
          res.setHeader("content-type", "application/json");
          return res.end(trusted());
        }
        for (const [prefix, dir] of served) {
          if (!url.startsWith(prefix)) continue;
          const file = path.join(dir, url.slice(prefix.length));
          if (!file.startsWith(dir) || !fs.existsSync(file)) break;
          res.setHeader("content-type", types[path.extname(file)] ?? "application/octet-stream");
          return res.end(fs.readFileSync(file));
        }
        next();
      });
    },
    transformIndexHtml: {
      order: "post",
      handler(_html, ctx) {
        if (ctx.path !== "/index.html") return [];
        const font = Object.keys(ctx.bundle ?? {}).find((f) => /unbounded-latin-wght-normal.*\.woff2$/.test(f));
        if (!font) return [];
        return [{ tag: "link", attrs: { rel: "preload", as: "font", type: "font/woff2", crossorigin: "", href: `/${font}` }, injectTo: "head-prepend" }];
      },
    },
    generateBundle() {
      if (!fs.existsSync(path.join(viz, "web_bg.wasm"))) this.error(`no renderer in ${viz}: run make viz-web`);
      this.emitFile({ type: "asset", fileName: "milkdrop/manifest.json", source: manifest() });
      this.emitFile({ type: "asset", fileName: "milkdrop/trusted.json", source: trusted() });
      for (const [prefix, dir] of mounts) {
        for (const name of list(dir)) this.emitFile({ type: "asset", fileName: prefix + name, source: fs.readFileSync(path.join(dir, name)) });
      }
    },
  };
}

export default defineConfig({
  plugins: [renderer()],
  define: { "import.meta.env.VITE_VIZ_VERSION": JSON.stringify(version()) },
  resolve: { alias: { "@v1z/ui": path.resolve(__dirname, "../ui/src") } },
  build: {
    target: "es2022",
    assetsInlineLimit: 0,
    rolldownOptions: { input: { main: path.join(__dirname, "index.html"), play: path.join(__dirname, "play/index.html"), remote: path.join(__dirname, "remote/index.html") } },
  },
  test: { environment: "node", include: ["src/**/*.test.ts"] },
  server: {
    proxy: {
      "/library": { target: process.env.V1Z_SERVER ?? "http://127.0.0.1:8000", changeOrigin: true },
      "/relay": { target: process.env.V1Z_SERVER ?? "http://127.0.0.1:8000", ws: true },
    },
  },
});
