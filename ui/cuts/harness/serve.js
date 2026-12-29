#!/usr/bin/env node
// A tiny static server for the harness: it serves this directory at `/` and
// V1Z's cuts tree at `/cuts` (the kit and every cut, including the dead-* cuts
// copied there by the build), so the page loads each cut through V1Z's own kit.
// No dependencies beyond node's stdlib.
const http = require("http");
const fs = require("fs");
const path = require("path");

const here = __dirname;
const cutsRoot = process.env.CUTS_ROOT || path.resolve(here, "..");
// PORT=0 takes any free port; the line printed below says which.
const port = Number(process.env.PORT ?? 8791);

const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".jpg": "image/jpeg",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
  ".ttf": "font/ttf",
};

function send(res, code, body, type) {
  res.writeHead(code, { "content-type": type || "application/octet-stream", "cache-control": "no-store" });
  res.end(body);
}

const server = http.createServer((req, res) => {
  const url = new URL(req.url, "http://x");
  let file;
  if (url.pathname.startsWith("/cuts/")) {
    file = path.join(cutsRoot, url.pathname.slice("/cuts/".length));
  } else {
    const rel = url.pathname === "/" ? "index.html" : url.pathname.slice(1);
    file = path.join(here, rel);
  }
  if (!file.startsWith(cutsRoot) && !file.startsWith(here)) { send(res, 403, "forbidden"); return; }
  fs.readFile(file, (err, data) => {
    if (err) { send(res, 404, "not found: " + url.pathname); return; }
    send(res, 200, data, types[path.extname(file).toLowerCase()]);
  });
});

server.listen(port, "127.0.0.1", () => console.log(`harness on http://127.0.0.1:${server.address().port}/`));
