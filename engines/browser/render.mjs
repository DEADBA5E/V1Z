import { createHash } from 'node:crypto';
import { readFileSync, statSync, writeFileSync } from 'node:fs';
import { AudioError, openAudio } from './audio.mjs';
import { convertPreset, launch, openPage, presetTextures, renderFrames } from './page.mjs';
import { encodePng } from './png.mjs';

const engine = 'bc-render';

const usage = `usage: ${engine} -preset FILE.milk [-out frame.png] [-frames 120] [-size 640x360] [-fps 60]
                 [-seed 1] [-audio silence|sine|pulse|FILE.s16] [-root DIR] [-lenient] [-print-state]
                 [-swiftshader] [-converter hlslparser|legacy]

Renders FILE.milk with Butterchurn in headless Chrome at a fixed timestep and writes the last frame as PNG.
-root is the textures directory used for user and random samplers.
-audio FILE reads raw signed 16-bit little-endian stereo PCM at 48 kHz.
-lenient renders even when the preset reports errors, falling back to Butterchurn's default shader.
-print-state prints the final q1..q32, audio levels and time, for comparing runs across machines.
-swiftshader renders on the CPU with SwiftShader instead of the GPU.
V1Z_BROWSER_ARGS (a JSON array) adds Chrome flags, e.g. ["--no-sandbox"] where user namespaces are restricted.
-converter legacy uses milkdrop-preset-converter's shader translation instead of hlslparser.
`;

class Exit extends Error {
  constructor(code, message) {
    super(message);
    this.code = code;
  }
}

function parse(argv) {
  const o = { out: 'frame.png', audio: 'pulse', root: '', frames: 120, width: 640, height: 360, fps: 60, seed: 1, lenient: false, printState: false, swiftshader: false, converter: 'hlslparser' };
  const flags = { '-lenient': 'lenient', '-print-state': 'printState', '-swiftshader': 'swiftshader' };
  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    if (flags[flag]) {
      o[flags[flag]] = true;
      continue;
    }
    if (i + 1 >= argv.length) return null;
    const value = argv[++i];
    if (flag === '-preset') o.preset = value;
    else if (flag === '-out') o.out = value;
    else if (flag === '-audio') o.audio = value;
    else if (flag === '-root') o.root = value;
    else if (flag === '-frames') o.frames = parseInt(value, 10) || 0;
    else if (flag === '-fps') o.fps = parseFloat(value) || 0;
    else if (flag === '-seed') o.seed = (parseInt(value, 10) || 0) >>> 0;
    else if (flag === '-converter' && ['hlslparser', 'legacy'].includes(value)) o.converter = value;
    else if (flag === '-size') {
      const size = value.match(/^(\d+)x(\d+)/);
      if (!size) return null;
      o.width = +size[1];
      o.height = +size[2];
    } else return null;
  }
  return o.preset && o.frames > 0 && o.width >= 16 && o.height >= 16 && o.fps > 0 ? o : null;
}

function formatG(x, precision) {
  if (x === 0) return Object.is(x, -0) ? '-0' : '0';
  if (!Number.isFinite(x)) return Number.isNaN(x) ? 'nan' : x > 0 ? 'inf' : '-inf';
  const [mantissa, exponentText] = x.toExponential(precision - 1).split('e');
  const exponent = +exponentText;
  const trim = s => s.includes('.') ? s.replace(/\.?0+$/, '') : s;
  if (exponent < -4 || exponent >= precision) return `${trim(mantissa)}e${exponent < 0 ? '-' : '+'}${String(Math.abs(exponent)).padStart(2, '0')}`;
  return trim(x.toFixed(precision - 1 - exponent));
}

function rgb(width, height, rgba) {
  const out = Buffer.alloc(width * height * 3);
  for (let y = 0, o = 0; y < height; y++) {
    for (let i = (height - 1 - y) * width * 4, end = i + width * 4; i < end; i += 4, o += 3) {
      out[o] = rgba[i];
      out[o + 1] = rgba[i + 1];
      out[o + 2] = rgba[i + 2];
    }
  }
  return out;
}

function report(lenient, errors) {
  for (const error of errors) process.stderr.write(`${engine}: ${lenient ? 'warning' : 'error'}: ${error}\n`);
  return lenient ? 0 : errors.length;
}

async function convert(o) {
  let converted;
  try {
    converted = await convertPreset(readFileSync(o.preset, 'latin1'), { shaders: o.converter });
  } catch (error) {
    throw new Exit(65, `preset failed to convert: ${error.message.split('\n')[0]}`);
  }
  if (report(o.lenient, converted.errors)) throw new Exit(65, `preset failed to load: ${o.preset}`);
  return converted.preset;
}

async function render(o) {
  let source;
  try {
    source = openAudio(o.audio);
  } catch (error) {
    if (error instanceof AudioError) throw new Exit(66, error.message);
    throw error;
  }
  try {
    statSync(o.preset);
  } catch {
    throw new Exit(66, `preset not found: ${o.preset}`);
  }
  if (o.root) {
    let directory = false;
    try {
      directory = statSync(o.root).isDirectory();
    } catch {}
    if (!directory) throw new Exit(66, `texture directory ${o.root} not found`);
  }

  const preset = await convert(o);
  const { textures, missing } = presetTextures(preset, o.root, o.seed);
  const textureErrors = missing.map(name => `texture not found for sampler_${name}`);
  if (o.root) {
    if (report(o.lenient, textureErrors)) throw new Exit(65, `preset failed to load: ${o.preset}`);
  } else {
    report(true, textureErrors);
  }

  let browser;
  try {
    browser = await launch({ swiftshader: o.swiftshader });
  } catch (error) {
    throw new Exit(70, `could not start Chrome: ${error.message.split('\n').filter(Boolean).slice(0, 3).join(' ')}`);
  }
  try {
    let opened;
    try {
      opened = await openPage(browser, { width: o.width, height: o.height, preset, textures, seed: o.seed, lenient: o.lenient, onConsole: text => /GL Driver Message|AudioContext encountered an error/.test(text) || process.stderr.write(`${engine}: page: ${text}\n`) });
    } catch (error) {
      throw new Exit(70, `could not create the Butterchurn renderer: ${error.message}`);
    }
    const { page, errors, deviceName } = opened;
    if (o.printState) process.stderr.write(`${engine}: device: ${deviceName}\n`);
    if (!o.swiftshader && /SwiftShader/i.test(deviceName)) process.stderr.write(`${engine}: warning: Chrome fell back to SwiftShader; GPU rendering is unavailable in this session\n`);
    if (report(o.lenient, errors)) throw new Exit(65, `preset failed to load: ${o.preset}`);

    let result;
    try {
      result = await renderFrames(page, { source, frames: o.frames, fps: o.fps, width: o.width, height: o.height });
    } catch (error) {
      throw new Exit(70, `render failed: ${error.message}`);
    }
    if (o.printState) {
      const lines = result.q.map((value, i) => `q${i + 1}=${formatG(value, 17)}`);
      for (let i = 0; i < 3; i++) lines.push(`imm${i}=${formatG(Math.fround(result.imm[i]), 9)} avg${i}=${formatG(Math.fround(result.avg[i]), 9)}`);
      lines.push(`rand_frame=${result.randFrame.map(v => formatG(Math.fround(v), 9)).join(',')} time=${formatG(result.time, 9)}`);
      lines.push(`fps=${formatG(result.fps, 9)} frame=${result.frame}`);
      lines.push(`pixels_sha256=${createHash('sha256').update(rgb(o.width, o.height, result.pixels)).digest('hex')}`);
      process.stdout.write(lines.join('\n') + '\n');
    }
    try {
      writeFileSync(o.out, encodePng(o.width, o.height, result.pixels));
    } catch {
      throw new Exit(73, `could not write ${o.out}`);
    }
  } finally {
    await browser.close().catch(() => {});
  }
}

const options = parse(process.argv.slice(2));
if (!options) {
  process.stderr.write(usage);
  process.exitCode = 64;
} else {
  try {
    await render(options);
  } catch (error) {
    process.stderr.write(`${engine}: ${error.message}\n`);
    process.exitCode = error instanceof Exit ? error.code : 70;
  }
}

