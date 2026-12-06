import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import zlib from 'node:zlib';
import {createRequire} from 'node:module';
import {fileURLToPath} from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const require = createRequire(path.join(here, '../browser/package.json'));
const puppeteer = require('puppeteer');

const opts = {preset: '', out: 'frame.png', frames: 120, size: '640x360', seed: 1, audio: 'pulse',
  root: path.join(here, '../milkdrop/build/mac/milkdrop225c'), build: '/Users/noah/src/V1Z-deps/web-spike/build', chrome: '', halfpixel: 1};
for (let i = 2; i < process.argv.length; i += 2)
  opts[process.argv[i].replace(/^-+/, '')] = process.argv[i + 1];
if (!opts.preset) {
  console.error('usage: node run.mjs -preset X.milk [-out frame.png] [-frames 120] [-size 640x360] [-seed 1] [-audio pulse]');
  process.exit(64);
}

const types = {'.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.html': 'text/html', '.json': 'application/json'};
function send(res, file) {
  if (!fs.existsSync(file) || !fs.statSync(file).isFile()) {
    res.writeHead(404).end();
    return;
  }
  res.writeHead(200, {'content-type': types[path.extname(file)] || 'application/octet-stream'});
  fs.createReadStream(file).pipe(res);
}
const server = http.createServer((req, res) => {
  const url = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  if (url === '/' || url === '/index.html') return send(res, path.join(here, 'page/index.html'));
  if (url === '/preset.milk') return send(res, opts.preset);
  if (url === '/manifest.json') {
    res.writeHead(200, {'content-type': 'application/json'});
    return res.end(JSON.stringify({data: fs.readdirSync(path.join(opts.root, 'data')), textures: fs.readdirSync(path.join(opts.root, 'textures'))}));
  }
  if (url.startsWith('/build/')) return send(res, path.join(opts.build, url.slice(7)));
  if (url.startsWith('/web/')) return send(res, path.join(here, url.slice(5)));
  if (url.startsWith('/root/')) return send(res, path.join(opts.root, url.slice(6)));
  res.writeHead(404).end();
});
await new Promise(r => server.listen(0, '127.0.0.1', r));
const port = server.address().port;

function png(width, height, rgb) {
  const raw = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++)
    rgb.copy(raw, y * (width * 3 + 1) + 1, y * width * 3, (y + 1) * width * 3);
  const crcTable = Array.from({length: 256}, (_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1; return c >>> 0; });
  const crc = b => { let c = 0xFFFFFFFF; for (const x of b) c = crcTable[(c ^ x) & 255] ^ (c >>> 8); return (c ^ 0xFFFFFFFF) >>> 0; };
  const chunk = (type, data) => {
    const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
    const td = Buffer.concat([Buffer.from(type), data]);
    const c = Buffer.alloc(4); c.writeUInt32BE(crc(td));
    return Buffer.concat([len, td, c]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0); ihdr.writeUInt32BE(height, 4); ihdr[8] = 8; ihdr[9] = 2;
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr), chunk('IDAT', zlib.deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]);
}

const browser = await puppeteer.launch({headless: 'new', executablePath: opts.chrome || undefined,
  args: ['--enable-unsafe-webgpu', '--enable-features=Vulkan,WebGPU', '--ignore-gpu-blocklist']});
let status = 1;
try {
  const page = await browser.newPage();
  page.on('console', m => m.type() === 'error' && console.error('[page]', m.text()));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction('window.ready === true');
  const r = await page.evaluate(o => window.runPreset(o), {frames: +opts.frames, size: opts.size, seed: +opts.seed, audio: opts.audio, halfPixel: +opts.halfpixel});
  for (const line of r.out) console.log(line);
  console.error(JSON.stringify({status: r.status, ms: Math.round(r.ms), stats: r.stats, gpuErrors: r.errorCount, adapter: r.adapter}));
  for (const e of r.errors) console.error('[gpu]', e);
  fs.writeFileSync(opts.out, png(r.width, r.height, Buffer.from(r.rgb, 'base64')));
  status = r.status;
} finally {
  await browser.close();
  server.close();
}
process.exit(status);
