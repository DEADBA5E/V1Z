/// <reference types="vitest/config" />
import path from "node:path";
import { defineConfig } from "vite";

const target = process.env.V1Z_HOST ?? "http://nuc:8790";

export default defineConfig({
  resolve: { alias: { "@v1z/ui": path.resolve(__dirname, "../ui/src") } },
  build: { target: "es2022", assetsInlineLimit: 0 },
  test: { environment: "node", include: ["src/**/*.test.ts", "../ui/src/**/*.test.ts"] },
  server: {
    proxy: {
      "/api": target,
      "/library": target,
      "/art": target,
      "/ws": { target: target.replace(/^http/, "ws"), ws: true },
    },
  },
});
