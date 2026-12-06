import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import {createRequire} from 'node:module';
import {fileURLToPath} from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const require = createRequire(path.join(here, '../../browser/package.json'));
const puppeteer = require('puppeteer');

const [dir, suffix = '.a.wgsl', outFile] = process.argv.slice(2);
const files = fs.readdirSync(dir).filter(f => f.endsWith(suffix)).sort();

const server = http.createServer((req, res) => res.writeHead(200, {'content-type': 'text/html'}).end('<!doctype html><title>wgsl</title>'));
await new Promise(r => server.listen(0, '127.0.0.1', r));
let browser, page;
async function launch() {
  if (browser) await browser.close().catch(() => {});
  browser = await puppeteer.launch({headless: 'new', args: ['--enable-unsafe-webgpu', '--enable-features=Vulkan,WebGPU']});
page = await browser.newPage();
await page.goto(`http://127.0.0.1:${server.address().port}/`);
await page.evaluate(async () => {
  const adapter = await navigator.gpu.requestAdapter();
  window.device = await adapter.requestDevice();
  window.check = async sources => {
    const results = [];
    for (const code of sources) {
      const r = {module: null, pipeline: null};
      device.pushErrorScope('validation');
      const module = device.createShaderModule({code});
      const info = await module.getCompilationInfo();
      const errs = info.messages.filter(m => m.type === 'error').map(m => m.message);
      const scope = await device.popErrorScope();
      if (errs.length || scope) {
        r.module = errs[0] || scope.message;
        results.push(r);
        continue;
      }
      const entry = code.match(/@fragment\s*fn (\w+)\((.*)\)\s*->/);
      const outs = [...(entry ? entry[2] : '').matchAll(/@location\((\d+)\) \w+: ([\w<>]+)/g)].map(m => `@location(${m[1]}) o${m[1]}: ${m[2]}`);
      const vs = device.createShaderModule({code: `struct O { @builtin(position) p: vec4f${outs.map(o => ', ' + o).join('')} };
        @vertex fn vs() -> O { var o: O; return o; }`});
      device.pushErrorScope('validation');
      device.createRenderPipeline({layout: 'auto', vertex: {module: vs, entryPoint: 'vs'},
        fragment: {module, entryPoint: entry ? entry[1] : 'main', targets: [{format: 'bgra8unorm'}]}});
      const perr = await device.popErrorScope();
      if (perr)
        r.pipeline = perr.message;
      results.push(r);
    }
    return results;
  };
});
}
await launch();

const results = {};
const read = f => fs.readFileSync(path.join(dir, f), 'utf8');
for (let i = 0; i < files.length; i += 50) {
  const batch = files.slice(i, i + 50);
  try {
    const out = await page.evaluate(s => window.check(s), batch.map(read));
    batch.forEach((f, k) => (results[f] = out[k]));
  } catch {
    await launch();
    for (const f of batch) {
      try {
        results[f] = (await page.evaluate(s => window.check(s), [read(f)]))[0];
      } catch {
        results[f] = {module: 'browser crashed', pipeline: null};
        await launch();
      }
    }
  }
}
await browser.close();
server.close();

const norm = s => s.split('\n')[0].replace(/\d+/g, 'N').replace(/'[^']*'/g, "'X'").slice(0, 140);
const counts = {};
let moduleFail = 0, pipelineFail = 0;
for (const r of Object.values(results)) {
  if (r.module) { moduleFail++; counts['module: ' + norm(r.module)] = (counts['module: ' + norm(r.module)] || 0) + 1; }
  else if (r.pipeline) { pipelineFail++; counts['pipeline: ' + norm(r.pipeline)] = (counts['pipeline: ' + norm(r.pipeline)] || 0) + 1; }
}
console.log(`wgsl files ${files.length}: module ok ${files.length - moduleFail}, pipeline ok ${files.length - moduleFail - pipelineFail}`);
for (const [k, v] of Object.entries(counts).sort((a, b) => b[1] - a[1]).slice(0, 15))
  console.log(`  ${v}  ${k}`);
if (outFile)
  fs.writeFileSync(outFile, JSON.stringify(results, null, 1));
