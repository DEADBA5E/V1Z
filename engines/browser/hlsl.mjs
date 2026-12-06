import { readFileSync } from 'node:fs';
import { ShaderError } from './shader.mjs';

const module = new WebAssembly.Module(readFileSync(new URL('./hlsl/hlslparser.wasm', import.meta.url)));
const encoder = new TextEncoder();
const decoder = new TextDecoder();
let instance;
let calls = 0;

function wasi() {
  const view = () => new DataView(instance.exports.memory.buffer);
  return {
    environ_get: () => 0,
    environ_sizes_get: (count, size) => { view().setUint32(count, 0, true); view().setUint32(size, 0, true); return 0; },
    clock_time_get: (id, precision, out) => { view().setBigUint64(out, 0n, true); return 0; },
    fd_close: () => 0,
    fd_prestat_get: () => 8,
    fd_prestat_dir_name: () => 8,
    fd_seek: () => 8,
    fd_write: (fd, iovs, count, written) => {
      let total = 0;
      for (let i = 0; i < count; i++) total += view().getUint32(iovs + i * 8 + 4, true);
      view().setUint32(written, total, true);
      return 0;
    },
    proc_exit: code => { throw new Error('hlslparser exited with ' + code); }
  };
}

function exports() {
  if (!instance || ++calls > 500) {
    instance = new WebAssembly.Instance(module, { wasi_snapshot_preview1: wasi() });
    instance.exports._initialize();
    calls = 0;
  }
  return instance.exports;
}

function string(memory, pointer) {
  const bytes = new Uint8Array(memory.buffer, pointer);
  return decoder.decode(bytes.subarray(0, bytes.indexOf(0)));
}

function call(name, ...args) {
  const api = exports();
  const pointers = args.map(arg => {
    const bytes = encoder.encode(arg + '\0');
    const pointer = api.hlsl_alloc(bytes.length);
    new Uint8Array(api.memory.buffer, pointer, bytes.length).set(bytes);
    return pointer;
  });
  try {
    const result = api[name](...pointers);
    if (!result) throw new ShaderError(string(api.memory, api.hlsl_errors()) || name.replace('hlsl_', '') + ' failed');
    return string(api.memory, result);
  } catch (error) {
    if (error instanceof ShaderError) throw error;
    instance = undefined;
    throw new ShaderError('hlslparser crashed: ' + error.message);
  } finally {
    if (instance) for (const pointer of pointers) api.hlsl_free(pointer);
  }
}

export const hlslparser = {
  preprocess: source => call('hlsl_preprocess', source),
  generate: (source, entry) => call('hlsl_generate', source, entry)
};
