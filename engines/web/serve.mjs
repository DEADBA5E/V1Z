import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const opts = {
  port: 8794,
  library: path.join(os.homedir(), 'Library/Application Support/DEADCA7/CreamOfTheCrop/Presets'),
  root: path.join(here, '../milkdrop/build/mac/milkdrop225c'),
  build: process.env.WEB_BUILD || path.join(here, '../../../V1Z-deps/web-spike/build'),
  profiles: process.env.WEB_PROFILES || path.join(os.tmpdir(), 'md2-web-profiles'),
};
for (let i = 2; i < process.argv.length; i += 2)
  opts[process.argv[i].replace(/^-+/, '')] = process.argv[i + 1];

function walk(dir, base = dir, out = []) {
  for (const e of fs.readdirSync(dir, {withFileTypes: true})) {
    const p = path.join(dir, e.name);
    if (e.isDirectory())
      walk(p, base, out);
    else if (e.name.endsWith('.milk'))
      out.push(path.relative(base, p));
  }
  return out;
}
const library = walk(opts.library).sort();
const sets = {
  twelve: fs.readFileSync(path.join(here, '../testdata/twelve.txt'), 'utf8').trim().split('\n').map(l => l.slice(3)),
  sample: fs.readFileSync(path.join(here, '../testdata/sample.txt'), 'utf8').trim().split('\n').map(l => l.slice(4)),
};

const types = {'.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.html': 'text/html', '.json': 'application/json'};
function send(res, file) {
  if (!file || !fs.existsSync(file) || !fs.statSync(file).isFile())
    return res.writeHead(404).end();
  res.writeHead(200, {'content-type': types[path.extname(file)] || 'application/octet-stream', 'cache-control': 'no-store'});
  fs.createReadStream(file).pipe(res);
}
function json(res, value) {
  res.writeHead(200, {'content-type': 'application/json'});
  res.end(JSON.stringify(value));
}
function inside(base, rel) {
  const p = path.resolve(base, rel);
  return p.startsWith(path.resolve(base) + path.sep) ? p : null;
}

http.createServer((req, res) => {
  const url = new URL(req.url, 'http://x');
  const p = decodeURIComponent(url.pathname);
  if (p === '/' || p === '/live.html')
    return send(res, path.join(here, 'page/live.html'));
  if (p === '/presets.json')
    return json(res, {library, sets});
  if (p === '/preset')
    return send(res, inside(opts.library, url.searchParams.get('p') || ''));
  if (p === '/manifest.json')
    return json(res, {data: fs.readdirSync(path.join(opts.root, 'data')), textures: fs.readdirSync(path.join(opts.root, 'textures'))});
  if (p === '/profile' && req.method === 'POST') {
    if (req.headers.origin !== `http://127.0.0.1:${opts.port}`)
      return res.writeHead(403).end();
    let body = '';
    req.on('data', c => {
      body += c;
      if (body.length > 1 << 20)
        req.destroy();
    });
    req.on('end', () => {
      fs.mkdirSync(opts.profiles, {recursive: true});
      const file = path.join(opts.profiles, new Date().toISOString().replace(/[:.]/g, '-') + '.json');
      fs.writeFileSync(file, body);
      console.log('profile saved', file);
      json(res, {file});
    });
    return;
  }
  if (p.startsWith('/build/'))
    return send(res, inside(opts.build, p.slice(7)));
  if (p.startsWith('/web/'))
    return send(res, inside(here, p.slice(5)));
  if (p.startsWith('/root/'))
    return send(res, inside(opts.root, p.slice(6)));
  res.writeHead(404).end();
}).listen(+opts.port, '127.0.0.1', () => console.log(`md2 live: http://127.0.0.1:${opts.port}/  (${library.length} presets)`));
