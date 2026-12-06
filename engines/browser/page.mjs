import { createRequire } from 'node:module';
import { readdirSync, readFileSync } from 'node:fs';
import { extname, join } from 'node:path';
import puppeteer from 'puppeteer';
import { butterchurnWindow, sampleRate } from './audio.mjs';
import { hlslparser } from './hlsl.mjs';
import { builtinSamplers, convertShader, referencedSamplers, stripComments } from './shader.mjs';

const require = createRequire(import.meta.url);
const converter = require('milkdrop-preset-converter');
const utils = require('milkdrop-preset-utils');

export const butterchurnVersion = require('butterchurn/package.json').version;

export async function convertPreset(text, { shaders = 'hlslparser' } = {}) {
  const parts = utils.splitPreset(text);
  const errors = [];
  const shader = async stage => {
    try {
      return shaders === 'legacy' ? await converter.convertShader(parts[stage]) : convertShader(hlslparser, stage, parts[stage]);
    } catch (error) {
      errors.push(`${stage} shader failed to convert: ${error.message}`);
      return '';
    }
  };
  const preset = {
    baseVals: parts.baseVals,
    ...converter.convertPresetEquations(parts.presetVersion, parts.presetInit, parts.perFrame, parts.perVertex),
    warp: await shader('warp'),
    comp: await shader('comp'),
    shapes: parts.shapes.map(s => ({ ...s, ...converter.convertShapeEquations(parts.presetVersion, s.init_eqs_str ?? '', s.frame_eqs_str ?? '') })),
    waves: parts.waves.map(w => ({ ...w, ...converter.convertWaveEquations(parts.presetVersion, w.init_eqs_str ?? '', w.frame_eqs_str ?? '', w.point_eqs_str ?? '') }))
  };
  return { preset, errors };
}

export function seededRandom(seed) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const imageTypes = { '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.png': 'image/png', '.bmp': 'image/bmp', '.gif': 'image/gif' };

export function presetTextures(preset, root, seed) {
  const files = root ? readdirSync(root).filter(name => imageTypes[extname(name).toLowerCase()]).sort() : [];
  const pick = seededRandom(seed ^ 0x5bd1e995);
  const textures = {};
  const missing = [];
  for (const name of referencedSamplers(stripComments(preset.warp + '\n' + preset.comp)).samplers) {
    if (builtinSamplers[name]) continue;
    const base = name.length > 3 && name[2] === '_' ? name.slice(3) : name;
    let file = files.find(f => f.slice(0, -extname(f).length).toLowerCase() === base.toLowerCase());
    const random = base.match(/^rand\d\d(?:_(.+))?$/i);
    if (!file && random) {
      const pool = files.filter(f => !random[1] || f.toLowerCase().startsWith(random[1].toLowerCase()));
      if (pool.length) file = pool[Math.floor(pick() * pool.length)];
    }
    if (file) textures[name] = { file, data: `data:${imageTypes[extname(file).toLowerCase()]};base64,${readFileSync(join(root, file)).toString('base64')}` };
    else missing.push(name);
  }
  return { textures, missing };
}

export function chromeArgs({ swiftshader = false, extra = [] } = {}) {
  const gpu = process.platform === 'linux' ? ['--ignore-gpu-blocklist', '--use-angle=vulkan', '--enable-features=Vulkan'] : ['--ignore-gpu-blocklist'];
  const gl = swiftshader ? ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] : gpu;
  return ['--autoplay-policy=no-user-gesture-required', ...gl, ...extra];
}

export function browserArgs() {
  const args = JSON.parse(process.env.V1Z_BROWSER_ARGS || '[]');
  if (!Array.isArray(args) || !args.every(arg => typeof arg === 'string')) throw new Error('invalid browser arguments in V1Z_BROWSER_ARGS');
  return args;
}

export function launch(options = {}) {
  options = { ...options, extra: [...browserArgs(), ...(options.extra ?? [])] };
  return puppeteer.launch({ executablePath: process.env.CHROME_PATH || undefined, headless: true, timeout: 120000, protocolTimeout: 0, args: chromeArgs(options) });
}

export async function openPage(browser, { width, height, preset, textures = {}, seed, lenient = false, onConsole }) {
  const page = await browser.newPage();
  if (onConsole) page.on('console', msg => onConsole(msg.text()));
  await page.setViewport({ width, height, deviceScaleFactor: 1 });
  await page.setContent('<canvas id="output"></canvas>');
  if (seed !== undefined) await page.evaluate(`Math.random = (${seededRandom.toString()})(${seed >>> 0});`);
  await page.addScriptTag({ path: require.resolve('butterchurn/lib/butterchurn.min.js') });
  const status = await page.evaluate(async ({ width, height, preset, textures, lenient }) => {
    const canvas = document.getElementById('output');
    canvas.width = width;
    canvas.height = height;
    const context = new AudioContext({ sampleRate: 48000 });
    const api = window.butterchurn.default ?? window.butterchurn;
    const visualizer = api.createVisualizer(context, canvas, { width, height, pixelRatio: 1, textureRatio: 1 });
    const images = {};
    await Promise.all(Object.entries(textures).map(([name, { data }]) => new Promise(resolve => {
      const image = new Image();
      image.onload = () => { images[name] = { data, width: image.width, height: image.height }; resolve(); };
      image.onerror = resolve;
      image.src = data;
    })));
    const sized = text => text.replace(/uniform vec4 texsize_(\w+);/g, (line, name) => {
      const image = images[name];
      return image ? `const vec4 texsize_${name} = vec4(${image.width}.0, ${image.height}.0, ${1 / image.width}, ${1 / image.height});` : line;
    });
    preset = { ...preset, warp: sized(preset.warp), comp: sized(preset.comp) };
    visualizer.loadExtraImages(images);
    const renderer = visualizer.renderer;
    const gl = renderer.gl;
    const pending = ['clouds2', 'empty', ...Object.keys(images)];
    while (pending.some(name => !renderer.image.samplers[name])) await new Promise(resolve => setTimeout(resolve, 1));
    visualizer.loadPreset(preset, 0);
    const errors = [];
    for (const stage of ['warp', 'comp']) {
      const shader = renderer[stage + 'Shader'];
      if (preset[stage] && !gl.getProgramParameter(shader.shaderProgram, gl.LINK_STATUS)) {
        const log = gl.getShaderInfoLog(gl.getAttachedShaders(shader.shaderProgram).find(s => gl.getShaderParameter(s, gl.SHADER_TYPE) === gl.FRAGMENT_SHADER));
        errors.push(`${stage} shader failed to compile: ${(log || '').trim().split('\n')[0]}`);
        if (lenient) shader.updateShader('');
      }
    }
    const extension = gl.getExtension('WEBGL_debug_renderer_info');
    const deviceName = extension ? gl.getParameter(extension.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER);
    window.v1z = { visualizer, renderer, gl, canvas, images };
    return { errors, deviceName, textures: Object.keys(images) };
  }, { width, height, preset, textures, lenient });
  return { page, ...status };
}

export function windowByte(sample) {
  const scaled = 128 * (sample + 1);
  return scaled <= 0 ? 0 : scaled >= 255 ? 255 : Math.floor(scaled);
}

export async function renderFrames(page, { source, frames, fps, width, height, batch = 30 }) {
  let result;
  for (let first = 0; first < frames; first += batch) {
    const levels = [];
    for (let frame = first; frame < Math.min(frames, first + batch); frame++) {
      levels.push(butterchurnWindow(source, Math.round((frame + 1) / fps * sampleRate)).map(bytes => Buffer.from(bytes).toString('base64')));
    }
    const last = first + levels.length === frames;
    result = await page.evaluate(({ levels, elapsed, last, width, height }) => {
      const { visualizer, renderer, gl } = window.v1z;
      if (!window.v1z.randFrame) {
        window.v1z.randFrame = [0, 0, 0, 0];
        const uniform4fv = gl.uniform4fv.bind(gl);
        gl.uniform4fv = (location, value, ...rest) => {
          if (location && location === renderer.compShader.randFrameLoc) window.v1z.randFrame = Array.from(value);
          return uniform4fv(location, value, ...rest);
        };
      }
      const decode = text => Uint8Array.from(atob(text), c => c.charCodeAt(0));
      for (const [mono, left, right] of levels) {
        visualizer.render({ elapsedTime: elapsed, audioLevels: { timeByteArray: decode(mono), timeByteArrayL: decode(left), timeByteArrayR: decode(right) } });
      }
      if (!last) return null;
      const pixels = new Uint8Array(width * height * 4);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      const q = renderer.presetEquationRunner.mdVSQAfterFrame ?? {};
      let binary = '';
      for (let i = 0; i < pixels.length; i += 0x8000) binary += String.fromCharCode(...pixels.subarray(i, i + 0x8000));
      return {
        pixels: btoa(binary),
        q: Array.from({ length: 32 }, (_, i) => q['q' + (i + 1)] ?? 0),
        imm: Array.from(renderer.audioLevels.imm), avg: Array.from(renderer.audioLevels.avg),
        randFrame: window.v1z.randFrame, time: renderer.time, fps: renderer.fps, frame: renderer.frameNum
      };
    }, { levels, elapsed: 1 / fps, last, width, height });
  }
  return { ...result, pixels: Buffer.from(result.pixels, 'base64') };
}
