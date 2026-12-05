import { createInterface } from 'node:readline';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { once } from 'node:events';
import puppeteer from 'puppeteer';
import { WebSocketServer } from 'ws';
import { randomUUID } from 'node:crypto';

const require = createRequire(import.meta.url);
const converter = require('milkdrop-preset-converter');
const utils = require('milkdrop-preset-utils');
let browser;
let frameServer;
let frameSocket;
let stopped = false;
let init;
let audio = Buffer.alloc(0);
const input = createInterface({ input: process.stdin, crlfDelay: Infinity });
const commands = input[Symbol.asyncIterator]();

async function emit(event, pixels) {
  const header = Buffer.from(JSON.stringify({ ...event, protocol: 1, request: init?.request ?? 0, bytes: pixels?.length ?? 0 }) + '\n');
  if (!process.stdout.write(pixels ? Buffer.concat([header, pixels]) : header)) await once(process.stdout, 'drain');
}

async function convert(text) {
  const parts = utils.splitPreset(text);
  const preset = {
    baseVals: parts.baseVals,
    ...converter.convertPresetEquations(parts.presetVersion, parts.presetInit, parts.perFrame, parts.perVertex),
    warp: await converter.convertShader(parts.warp),
    comp: await converter.convertShader(parts.comp),
    shapes: parts.shapes.map(s => ({ ...s, ...converter.convertShapeEquations(parts.presetVersion, s.init_eqs_str ?? '', s.frame_eqs_str ?? '') })),
    waves: parts.waves.map(w => ({ ...w, ...converter.convertWaveEquations(parts.presetVersion, w.init_eqs_str ?? '', w.frame_eqs_str ?? '', w.point_eqs_str ?? '') }))
  };
  return preset;
}

async function main() {
  const first = await commands.next();
  if (first.done) return;
  init = JSON.parse(first.value);
  if (init.type !== 'init' || init.protocol !== 1 || !Number.isInteger(init.width) || !Number.isInteger(init.height) || init.width < 16 || init.width > 3840 || init.height < 16 || init.height > 2160 || init.fps < 1 || init.fps > 120) throw new Error('invalid initialization');
  const reader = (async () => {
    for await (const line of { [Symbol.asyncIterator]: () => commands }) {
      const c = JSON.parse(line);
      if (c.type === 'stop') break;
      if (c.type !== 'audio') continue;
      const bytes = Buffer.from(c.pcm ?? '', 'base64');
      if (c.sampleRate !== 48000 || bytes.length % 8 !== 0 || bytes.length > 384000) throw new Error('invalid PCM');
      audio = Buffer.concat([audio, bytes]).subarray(-8192);
    }
    stopped = true;
  })();
  reader.catch(() => { stopped = true; });
  const preset = await convert(await readFile(init.preset, 'utf8'));
  const extraArgs = JSON.parse(process.env.V1Z_BROWSER_ARGS || '[]');
  if (!Array.isArray(extraArgs) || !extraArgs.every(arg => typeof arg === 'string')) throw new Error('invalid browser arguments');
  browser = await puppeteer.launch({ executablePath: process.env.CHROME_PATH || undefined, headless: true, args: ['--autoplay-policy=no-user-gesture-required', ...extraArgs] });
  const token = '/' + randomUUID();
  frameServer = new WebSocketServer({ host: '127.0.0.1', port: 0, maxPayload: init.width * init.height * 4, verifyClient: info => info.req.url === token && !frameSocket });
  await once(frameServer, 'listening');
  const connection = once(frameServer, 'connection');
  const page = await browser.newPage();
  page.on('console', msg => process.stderr.write(msg.text() + '\n'));
  await page.setViewport({ width: init.width, height: init.height, deviceScaleFactor: 1 });
  await page.setContent('<canvas id="output"></canvas>');
  await page.addScriptTag({ path: require.resolve('butterchurn/lib/butterchurn.min.js') });
  await page.evaluate(url => new Promise((resolve, reject) => {
    const socket = new WebSocket(url);
    socket.onopen = () => { window.frameSocket = socket; resolve(); };
    socket.onerror = () => reject(new Error('frame transport connection failed'));
  }), 'ws://127.0.0.1:' + frameServer.address().port + token);
  [frameSocket] = await connection;
  await page.evaluate(({ config, preset }) => {
    const canvas = document.getElementById('output');
    canvas.width = config.width;
    canvas.height = config.height;
    const context = new AudioContext({ sampleRate: 48000 });
    const api = window.butterchurn.default ?? window.butterchurn;
    const visualizer = api.createVisualizer(context, canvas, { width: config.width, height: config.height, pixelRatio: 1 });
    visualizer.loadPreset(preset, 0);
    window.renderFrame = ({ levels, elapsed }) => {
      const began = performance.now();
      visualizer.render({ elapsedTime: elapsed, audioLevels: { timeByteArray: Uint8Array.from(levels[0]), timeByteArrayL: Uint8Array.from(levels[1]), timeByteArrayR: Uint8Array.from(levels[2]) } });
      const rendered = performance.now();
      const gl = canvas.getContext('webgl2');
      const pixels = new Uint8Array(config.width * config.height * 4);
      gl.readPixels(0, 0, config.width, config.height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      const read = performance.now();
      const top = new Uint8Array(pixels.length);
      const stride = config.width * 4;
      for (let y = 0; y < config.height; y++) top.set(pixels.subarray(y * stride, (y + 1) * stride), (config.height - y - 1) * stride);
      window.frameSocket.send(top);
      const renderer = visualizer.renderer;
      const width = 32, height = 24;
      const uv = [];
      for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
        const gx = (x + 0.5) / width * renderer.mesh_width;
        const gy = (1 - (y + 0.5) / height) * renderer.mesh_height;
        const ix = Math.floor(gx), iy = Math.floor(gy);
        const dx = gx - ix, dy = gy - iy;
        const point = [0, 0];
        for (let j = 0; j < 2; j++) for (let i = 0; i < 2; i++) {
          const weight = (i ? dx : 1 - dx) * (j ? dy : 1 - dy);
          const offset = ((iy + j) * (renderer.mesh_width + 1) + ix + i) * 2;
          point[0] += renderer.warpUVs[offset] * weight;
          point[1] += renderer.warpUVs[offset + 1] * weight;
        }
        uv.push(point);
      }
      const warp = uv.every(point => point.every(Number.isFinite)) ? {
        addressMode: renderer.presetEquationRunner.mdVSFrame.wrap ? 'repeat' : 'clamp',
        coordinates: 'normalized-top-left', mapping: 'destination-to-source',
        sampling: 'cell-centers', source: 'engine', stage: 'feedback-mesh', width, height, uv
      } : null;
      return { warp, timings: { renderMS: rendered - began, readMS: read - rendered, copyMS: performance.now() - read } };
    };
  }, { config: init, preset });
  const rendererInfo = await page.evaluate(() => {
    const gl = document.getElementById('output').getContext('webgl2');
    const extension = gl.getExtension('WEBGL_debug_renderer_info');
    return extension ? gl.getParameter(extension.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER);
  });
  const version = 'butterchurn/2.6.7; ' + rendererInfo;
  await emit({ type: 'loaded', version });
  let sequence = 0;
  let seconds = 0;
  let previousRender;
  while (!stopped) {
    const started = performance.now();
    const elapsed = previousRender === undefined ? 1 / init.fps : (started - previousRender) / 1000;
    previousRender = started;
    seconds += elapsed;
    const levels = Array.from({ length: 3 }, () => Array(1024).fill(128));
    for (let i = 0; i < audio.length / 8; i++) {
      const left = audio.readFloatLE(i * 8);
      const right = audio.readFloatLE(i * 8 + 4);
      const toByte = n => Math.round((Math.max(-1, Math.min(1, Number.isFinite(n) ? n : 0)) + 1) * 127.5);
      const at = 1024 - audio.length / 8 + i;
      levels[0][at] = toByte((left + right) / 2);
      levels[1][at] = toByte(left);
      levels[2][at] = toByte(right);
    }
    audio = Buffer.alloc(0);
    const pendingPixels = new Promise((resolve, reject) => {
      const clean = () => { frameSocket.off('message', message); frameSocket.off('close', closed); frameSocket.off('error', failed); };
      const message = (data, binary) => { clean(); binary && data.length === init.width * init.height * 4 ? resolve(data) : reject(new Error('invalid binary frame')); };
      const closed = () => { clean(); reject(new Error('frame transport closed')); };
      const failed = error => { clean(); reject(error); };
      frameSocket.once('message', message); frameSocket.once('close', closed); frameSocket.once('error', failed);
    });
    const [frame, pixels] = await Promise.all([page.evaluate(input => window.renderFrame(input), { levels, elapsed }), pendingPixels]);
    sequence++;
    if (process.env.V1Z_BROWSER_PROFILE === '1') process.stderr.write(JSON.stringify({ ...frame.timings, frameMS: performance.now() - started }) + '\n');
    const warp = frame.warp ? { ...frame.warp, request: init.request, sequence, seconds } : undefined;
    await emit({ type: 'frame', version, width: init.width, height: init.height, sequence, seconds, warp }, pixels);
    await new Promise(resolve => setTimeout(resolve, Math.max(0, 1000 / init.fps - (performance.now() - started))));
  }
  await reader;
}

for (const signal of ['SIGTERM', 'SIGINT']) process.on(signal, () => { stopped = true; browser?.close().finally(() => process.exit(0)); });
try { await main(); } catch (error) { await emit({ type: 'error', message: error.message }); process.exitCode = 1; }
finally { input.close(); frameSocket?.terminate(); frameServer?.close(); await browser?.close(); }
