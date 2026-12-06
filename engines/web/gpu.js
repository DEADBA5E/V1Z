const BLEND = {1: 'zero', 2: 'one', 3: 'src', 4: 'one-minus-src', 5: 'src-alpha', 6: 'one-minus-src-alpha', 7: 'dst-alpha', 8: 'one-minus-dst-alpha',
  9: 'dst', 10: 'one-minus-dst', 11: 'src-alpha-saturated', 14: 'constant', 15: 'one-minus-constant'};
const BLENDOP = {1: 'add', 2: 'subtract', 3: 'reverse-subtract', 4: 'min', 5: 'max'};
const TOPOLOGY = {1: 'point-list', 2: 'line-list', 3: 'line-strip', 4: 'triangle-list', 5: 'triangle-strip'};
const ADDRESS = {1: 'repeat', 2: 'mirror-repeat', 3: 'clamp-to-edge', 4: 'clamp-to-edge', 5: 'mirror-repeat'};
const DECLTYPE = {0: ['float32', 1], 1: ['float32x2', 2], 2: ['float32x3', 3], 3: ['float32x4', 4], 4: ['unorm8x4', 4], 5: ['uint8x4', 4], 8: ['unorm8x4', 4]};

export class NagaTranslator {
  static async load(url) {
    const {instance} = await WebAssembly.instantiateStreaming(fetch(url), {});
    return new NagaTranslator(instance.exports);
  }

  constructor(exports) {
    this.x = exports;
  }

  spirvToWgsl(bytes) {
    const ptr = this.x.naga_alloc(bytes.length);
    new Uint8Array(this.x.memory.buffer, ptr, bytes.length).set(bytes);
    const ok = this.x.naga_spv_to_wgsl(ptr, bytes.length);
    this.x.naga_free(ptr, bytes.length);
    const text = new TextDecoder().decode(new Uint8Array(this.x.memory.buffer, this.x.naga_output_ptr(), this.x.naga_output_len()).slice());
    return {ok: !!ok, text};
  }
}

function format(d3dFormat) {
  switch (d3dFormat) {
    case 113: return ['rgba16float', 8, 2];
    case 116: return ['rgba32float', 16, 3];
    default: return ['bgra8unorm', 4, 1];
  }
}

const FAN = 6;
const RING_SIZE = 16 << 20;
const UNIFORM_SIZE = 80;
const CONSTANTS_SIZE = 224 * 16;
const DRAW_OVERHEAD = 256 + UNIFORM_SIZE + 256 + CONSTANTS_SIZE + 64;

class KeyCache {
  constructor() {
    this.buckets = new Map();
    this.key = new Uint32Array(128);
    this.n = 0;
    this.size = 0;
  }

  begin() {
    this.n = 0;
    return this;
  }

  add(v) {
    this.key[this.n++] = v;
  }

  get() {
    let h = 0x811c9dc5;
    for (let i = 0; i < this.n; i++)
      h = Math.imul(h ^ this.key[i], 0x01000193);
    this.hash = h;
    const bucket = this.buckets.get(h);
    if (bucket)
      next: for (const e of bucket) {
        if (e.key.length !== this.n)
          continue;
        for (let i = 0; i < this.n; i++)
          if (e.key[i] !== this.key[i])
            continue next;
        return e.value;
      }
    return undefined;
  }

  set(value) {
    const entry = {key: this.key.slice(0, this.n), value};
    const bucket = this.buckets.get(this.hash);
    bucket ? bucket.push(entry) : this.buckets.set(this.hash, [entry]);
    this.size++;
    return value;
  }

  clear() {
    this.buckets.clear();
    this.size = 0;
  }
}

export class D3D9Gpu {
  constructor(device, naga, module, log = console.log) {
    this.device = device;
    this.naga = naga;
    this.module = module;
    this.log = log;
    this.textures = new Map();
    this.shaders = new Map();
    this.pipelines = new KeyCache();
    this.groups = new KeyCache();
    this.groupLayouts = new Map();
    this.samplers = new Map();
    this.stats = {draws: 0, passes: 0, pipelines: 0, shaders: 0, shaderFailures: 0, skipped: 0};
    this.ring = device.createBuffer({size: RING_SIZE, usage: GPUBufferUsage.VERTEX | GPUBufferUsage.INDEX | GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST});
    this.staging = new Uint8Array(RING_SIZE);
    this.stagingU32 = new Uint32Array(this.staging.buffer);
    this.stagingF32 = new Float32Array(this.staging.buffer);
    this.ringOffset = 0;
    this.zeros = device.createBuffer({size: 4096, usage: GPUBufferUsage.UNIFORM});
    this.serial = 0;
    this.dummies = {white: this.makeDummy('2d', [255, 255, 255, 255]), black3d: this.makeDummy('3d', [0, 0, 0, 0]), black2d: this.makeDummy('2d', [0, 0, 0, 0])};
    this.uniformLayout = device.createBindGroupLayout({entries: [{binding: 0, visibility: GPUShaderStage.VERTEX, buffer: {type: 'uniform', hasDynamicOffset: true}}]});
    this.uniformGroup = device.createBindGroup({layout: this.uniformLayout, entries: [{binding: 0, resource: {buffer: this.ring, size: UNIFORM_SIZE}}]});
    this.fanIndices = null;
    this.fanCapacity = 0;
    this.dynamicOffset = new Uint32Array(1);
    this.lastMatrix = new Float32Array(16);
    this.lastClip = [NaN, NaN];
    this.lastUniform = -1;
    this.encoder = device.createCommandEncoder();
    this.pass = null;
    this.passTarget = 0;
    this.mipPipeline = null;
    this.halfPixel = 1;
  }

  makeDummy(dimension, rgba) {
    const tex = this.device.createTexture({size: [1, 1, 1], dimension, format: 'rgba8unorm', usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST});
    this.device.queue.writeTexture({texture: tex}, new Uint8Array(rgba), {bytesPerRow: 4}, [1, 1, 1]);
    return {view: tex.createView({dimension}), serial: ++this.serial};
  }

  get u8() { return this.module.HEAPU8; }
  get u32() { return this.module.HEAPU32; }
  get f32() { return this.module.HEAPF32; }

  texture(id, width, height, depth, levels, d3dFormat, renderTarget, autoMips) {
    const [fmt, bpp, formatId] = format(d3dFormat);
    const dimension = depth > 1 ? '3d' : '2d';
    let usage = GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST | GPUTextureUsage.COPY_SRC;
    if (dimension === '2d')
      usage |= GPUTextureUsage.RENDER_ATTACHMENT;
    const tex = this.device.createTexture({size: [width, height, depth], dimension, format: fmt, mipLevelCount: levels, usage});
    const entry = {tex, width, height, depth, levels, fmt, bpp, formatId, dimension, autoMips, opaque: d3dFormat === 22, view: tex.createView({dimension}),
      target: dimension === '2d' ? tex.createView({baseMipLevel: 0, mipLevelCount: 1}) : null, serial: ++this.serial};
    this.textures.set(id, entry);
    this.groups.clear();
    if (renderTarget)
      this.clear(id, 0xFF000000);
  }

  flush() {
    if (this.pass) {
      this.pass.end();
      this.pass = null;
      this.passTarget = 0;
    }
    if (this.ringOffset)
      this.device.queue.writeBuffer(this.ring, 0, this.staging, 0, Math.ceil(this.ringOffset / 4) * 4);
    this.device.queue.submit([this.encoder.finish()]);
    this.encoder = this.device.createCommandEncoder();
    this.ringOffset = 0;
    this.lastUniform = -1;
  }

  upload(id, level, ptr, bytesPerRow, width, height, depth) {
    const t = this.textures.get(id);
    this.flush();
    const size = bytesPerRow * height * depth;
    this.device.queue.writeTexture({texture: t.tex, mipLevel: level}, this.u8.subarray(ptr, ptr + size), {bytesPerRow, rowsPerImage: height}, [width, height, depth]);
    if (t.autoMips && level === 0 && t.levels > 1)
      this.generateMips(t);
  }

  generateMips(t) {
    if (!this.mipPipeline) {
      const module = this.device.createShaderModule({code: `
        @group(0) @binding(0) var src: texture_2d<f32>;
        @group(0) @binding(1) var smp: sampler;
        struct O { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
        @vertex fn vs(@builtin(vertex_index) i: u32) -> O {
          let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
          return O(vec4f(p * vec2f(2, -2) + vec2f(-1, 1), 0, 1), p);
        }
        @fragment fn fs(o: O) -> @location(0) vec4f { return textureSampleLevel(src, smp, o.uv, 0); }`});
      this.mipPipeline = this.device.createRenderPipeline({layout: 'auto', vertex: {module, entryPoint: 'vs'},
        fragment: {module, entryPoint: 'fs', targets: [{format: 'bgra8unorm'}]}, primitive: {topology: 'triangle-list'}});
      this.mipSampler = this.device.createSampler({minFilter: 'linear', magFilter: 'linear'});
    }
    const encoder = this.device.createCommandEncoder();
    for (let level = 1; level < t.levels; level++) {
      const bind = this.device.createBindGroup({layout: this.mipPipeline.getBindGroupLayout(0), entries: [
        {binding: 0, resource: t.tex.createView({baseMipLevel: level - 1, mipLevelCount: 1})}, {binding: 1, resource: this.mipSampler}]});
      const pass = encoder.beginRenderPass({colorAttachments: [{view: t.tex.createView({baseMipLevel: level, mipLevelCount: 1}), loadOp: 'clear', storeOp: 'store'}]});
      pass.setPipeline(this.mipPipeline);
      pass.setBindGroup(0, bind);
      pass.draw(3);
      pass.end();
    }
    this.device.queue.submit([encoder.finish()]);
  }

  shader(id, ptr, size) {
    const spirv = this.u8.slice(ptr, ptr + size);
    const {ok, text} = this.naga.spirvToWgsl(spirv);
    if (!ok) {
      this.stats.shaderFailures++;
      this.log(`naga: ${text}`);
      return 0;
    }
    const bindings = [];
    for (const m of text.matchAll(/@group\(0\) @binding\((\d+)\)\s*var(?:<uniform>)? \w+: ([\w<>, ]+);/g))
      bindings.push({binding: +m[1], type: m[2]});
    const inputs = {};
    const entry = text.match(/@fragment\s*fn main\((.*)\)\s*->/);
    for (const m of (entry ? entry[1] : '').matchAll(/@location\((\d+)\) \w+: ([\w<>]+)/g))
      inputs[+m[1]] = m[2];
    this.shaders.set(id, {module: this.device.createShaderModule({code: text}), bindings, inputs, wgsl: text});
    this.stats.shaders++;
    return 1;
  }

  beginPass(target, clearColor) {
    if (this.pass && this.passTarget === target && clearColor === undefined)
      return;
    if (this.pass)
      this.pass.end();
    const t = this.textures.get(target);
    const attachment = {view: t.target, loadOp: 'load', storeOp: 'store'};
    if (clearColor !== undefined) {
      attachment.loadOp = 'clear';
      attachment.clearValue = {r: ((clearColor >>> 16) & 255) / 255, g: ((clearColor >>> 8) & 255) / 255, b: (clearColor & 255) / 255, a: (clearColor >>> 24) / 255};
    }
    this.pass = this.encoder.beginRenderPass({colorAttachments: [attachment]});
    this.passTarget = target;
    this.bound = {pipeline: null, group: null, uniform: -1, viewport: null, index: null, vertex: false};
    this.stats.passes++;
  }

  clear(id, color) {
    this.beginPass(id, color);
  }

  present() {
    this.flush();
  }

  reserve(bytes) {
    if (this.ringOffset + bytes <= RING_SIZE)
      return;
    const target = this.passTarget;
    this.flush();
    if (target)
      this.beginPass(target);
  }

  alloc(bytes, align) {
    const offset = Math.ceil(this.ringOffset / align) * align;
    this.ringOffset = offset + bytes;
    return offset;
  }

  sampler(u, at) {
    let key = 0;
    for (let i = 0; i < 6; i++)
      key |= (u[at + i] & 15) << (4 * i);
    let sampler = this.samplers.get(key);
    if (!sampler) {
      const s = Array.from(u.subarray(at, at + 6));
      const filter = f => (f >= 2 ? 'linear' : 'nearest');
      sampler = this.device.createSampler({addressModeU: ADDRESS[s[0]] || 'repeat', addressModeV: ADDRESS[s[1]] || 'repeat', addressModeW: ADDRESS[s[2]] || 'repeat',
        magFilter: filter(s[3]), minFilter: filter(s[4]), mipmapFilter: s[5] === 2 ? 'linear' : 'nearest', lodMaxClamp: s[5] === 0 ? 0 : 32});
      sampler.serial = ++this.serial;
      this.samplers.set(key, sampler);
    }
    return sampler;
  }

  readDraw(ptr) {
    const u = this.u32, f = this.f32, b = ptr >> 2;
    const d = {target: u[b], width: u[b + 1], height: u[b + 2], opaque: u[b + 3], viewport: Array.from(f.subarray(b + 4, b + 8)),
      topology: u[b + 8], fvf: u[b + 9], stride: u[b + 10], vertexCount: u[b + 11], vertices: u[b + 12], indices: u[b + 13], indexCount: u[b + 14],
      shader: u[b + 15], blendEnable: u[b + 16], srcBlend: u[b + 17], dstBlend: u[b + 18], blendOp: u[b + 19], colorWrite: u[b + 20], tfactor: u[b + 21],
      inputs: Array.from(u.subarray(b + 22, b + 26)), stages: [], decl: u[b + 147], declCount: u[b + 148]};
    for (let i = 0; i < 8; i++) {
      const s = b + 43 + i * 13;
      d.stages.push({texture: u[s], colorOp: u[s + 7], colorArg1: u[s + 8], colorArg2: u[s + 9], alphaOp: u[s + 10], alphaArg1: u[s + 11], alphaArg2: u[s + 12]});
    }
    return d;
  }

  vertexLayout(d) {
    const attrs = [];
    if (d.decl) {
      const u8 = this.u8, base = d.decl;
      for (let i = 0; i < d.declCount; i++) {
        const e = base + i * 8;
        const offset = u8[e + 2] | (u8[e + 3] << 8), type = u8[e + 4], usage = u8[e + 6], index = u8[e + 7];
        const [fmt, n] = DECLTYPE[type] || ['float32x4', 4];
        const loc = usage === 0 ? 0 : usage === 10 ? 1 : usage === 5 ? 2 + index : -1;
        if (loc >= 0)
          attrs.push({shaderLocation: loc, offset, format: fmt, n, color: type === 4});
      }
    } else {
      let offset = 0;
      const pos = d.fvf & 0xE;
      attrs.push({shaderLocation: 0, offset: 0, format: 'float32x3', n: 3});
      offset = pos === 4 ? 16 : 12;
      if (d.fvf & 0x10) offset += 12;
      if (d.fvf & 0x40) { attrs.push({shaderLocation: 1, offset, format: 'unorm8x4', n: 4, color: true}); offset += 4; }
      if (d.fvf & 0x80) offset += 4;
      const count = (d.fvf >> 8) & 0xF;
      for (let i = 0; i < count; i++) {
        const bits = (d.fvf >> (16 + i * 2)) & 3;
        const n = bits === 3 ? 1 : bits === 1 ? 3 : bits === 2 ? 4 : 2;
        attrs.push({shaderLocation: 2 + i, offset, format: n === 1 ? 'float32' : `float32x${n}`, n});
        offset += n * 4;
      }
    }
    return attrs;
  }

  vertexShader(attrs, outputs, fixed) {
    const vec = n => (n === 1 ? 'f32' : `vec${n}f`);
    const widen = (name, n) => (n === 4 ? name : n === 1 ? `vec4f(${name}, 0, 0, 0)` : n === 2 ? `vec4f(${name}, 0, 0)` : `vec4f(${name}, 0)`);
    const ins = attrs.map(a => `@location(${a.shaderLocation}) a${a.shaderLocation}: ${vec(a.n)}`).join(', ');
    const have = Object.fromEntries(attrs.map(a => [a.shaderLocation, a]));
    const width = t => (t === 'f32' ? 1 : +(t.match(/vec(\d)/) || [0, 4])[1]);
    const narrow = (v, n) => (n === 4 ? v : `(${v}).${'xyz'.slice(0, n)}`);
    const fields = outputs.map(([loc, src, type]) => `@location(${loc}) o${loc}: ${type}`).join(', ');
    const values = outputs.map(([loc, src, type]) => {
      const a = have[src];
      const v = !a ? (src === 1 ? 'vec4f(1)' : 'vec4f(0)') : a.color ? `a${src}.zyxw` : widen(`a${src}`, a.n);
      return narrow(v, width(type));
    });
    const position = fixed ? 'u.m * vec4f(a0, 1)' : 'vec4f(a0.xy, 0, 1)';
    return `
      struct U { m: mat4x4f, offset: vec4f };
      @group(1) @binding(0) var<uniform> u: U;
      struct O { @builtin(position) pos: vec4f${fields ? ', ' + fields : ''} };
      @vertex fn vs(${ins}) -> O {
        var p = ${position};
        p = vec4f(p.x + u.offset.x * p.w, p.y - u.offset.y * p.w, p.z, p.w);
        return O(p${values.length ? ', ' + values.join(', ') : ''});
      }`;
  }

  fixedShader(d) {
    const arg = (a, stage, tex) => {
      const sel = a & 7;
      let v = sel === 0 ? 'diffuse' : sel === 1 ? 'cur' : sel === 2 ? tex : sel === 3 ? 'tf' : 'diffuse';
      if (a & 0x10) v = `(vec4f(1) - ${v})`;
      if (a & 0x20) v = `${v}.aaaa`;
      return v;
    };
    const op = (o, a, b) => {
      switch (o) {
        case 2: return a;
        case 3: return b;
        case 4: return `${a} * ${b}`;
        case 5: return `${a} * ${b} * 2`;
        case 6: return `${a} * ${b} * 4`;
        case 7: return `${a} + ${b}`;
        case 8: return `${a} + ${b} - 0.5`;
        case 10: return `${a} - ${b}`;
        default: return `${a} * ${b}`;
      }
    };
    const decls = [], body = [], used = [];
    for (let i = 0; i < 2; i++) {
      const s = d.stages[i];
      if (s.colorOp === 1)
        break;
      const usesTex = [s.colorArg1, s.colorArg2, s.alphaArg1, s.alphaArg2].some(a => (a & 7) === 2);
      let tex = 'vec4f(1)';
      if (usesTex && s.texture && this.textures.get(s.texture)?.dimension === '2d') {
        decls.push(`@group(0) @binding(${2 * i}) var t${i}: texture_2d<f32>;`, `@group(0) @binding(${2 * i + 1}) var s${i}: sampler;`);
        body.push(`let x${i} = textureSample(t${i}, s${i}, uv${i}.xy);`);
        tex = `x${i}`;
        used.push(i);
      }
      const rgb = op(s.colorOp, `${arg(s.colorArg1, i, tex)}.rgb`, `${arg(s.colorArg2, i, tex)}.rgb`);
      const alpha = s.alphaOp === 1 ? 'cur.a' : op(s.alphaOp, `${arg(s.alphaArg1, i, tex)}.a`, `${arg(s.alphaArg2, i, tex)}.a`);
      body.push(`cur = vec4f(${rgb}, ${alpha});`);
    }
    const tf = d.tfactor;
    const code = `${decls.join('\n')}
      @fragment fn main(@location(0) diffuse: vec4f, @location(1) uv0: vec4f, @location(2) uv1: vec4f) -> @location(0) vec4f {
        let tf = vec4f(${((tf >>> 16) & 255) / 255}, ${((tf >>> 8) & 255) / 255}, ${(tf & 255) / 255}, ${(tf >>> 24) / 255});
        var cur = diffuse;
        ${body.join('\n        ')}
        return saturate(cur);
      }`;
    return {code, used};
  }

  groupLayout(bindings) {
    const key = bindings.map(b => `${b.binding}:${b.type}`).join(',');
    let entry = this.groupLayouts.get(key);
    if (!entry) {
      const visibility = GPUShaderStage.FRAGMENT;
      const layout = this.device.createBindGroupLayout({entries: bindings.map(({binding, type}) =>
        binding >= 32 ? {binding, visibility, buffer: {type: 'uniform', hasDynamicOffset: binding === 32}}
        : binding & 1 ? {binding, visibility, sampler: {type: 'filtering'}}
        : {binding, visibility, texture: {sampleType: 'float', viewDimension: type.includes('3d') ? '3d' : '2d'}})});
      entry = {id: this.groupLayouts.size + 1, layout, pipelineLayout: this.device.createPipelineLayout({bindGroupLayouts: [layout, this.uniformLayout]})};
      this.groupLayouts.set(key, entry);
    }
    return entry;
  }

  pipelineKey(u, b, shader) {
    const k = this.pipelines.begin();
    const decl = u[b + 147] >> 2, declCount = u[b + 148];
    k.add(shader);
    k.add(u[b + 8]);
    k.add(u[b + 9]);
    k.add(u[b + 10]);
    k.add(u[b + 13] ? 1 : 0);
    k.add(u[b + 16] ? u[b + 17] | u[b + 18] << 8 | u[b + 19] << 16 : 0);
    k.add(u[b + 20] & (u[b + 3] ? 7 : 15));
    k.add(this.textures.get(u[b]).formatId);
    k.add(declCount);
    for (let i = 0; i < declCount * 2; i++)
      k.add(u[decl + i]);
    if (shader) {
      for (let i = 0; i < 4; i++)
        k.add(u[b + 22 + i]);
    } else {
      k.add(u[b + 21]);
      for (let i = 0; i < 2; i++) {
        const s = b + 43 + i * 13;
        for (let j = 7; j < 13; j++)
          k.add(u[s + j]);
        const t = u[s] && this.textures.get(u[s]);
        k.add(t ? (t.dimension === '2d' ? 1 : 2) : 0);
      }
    }
    return k;
  }

  createPipeline(d, sh) {
    const device = this.device;
    const attrs = this.vertexLayout(d);
    let fs, fsKey, outputs, bindings;
    if (sh) {
      fs = sh.module;
      fsKey = `ps${d.shader}`;
      outputs = [[d.inputs[0], 1], [d.inputs[1], 2], [d.inputs[2], 3], [d.inputs[3], 4]].filter(([loc]) => sh.inputs[loc]).map(([loc, src]) => [loc, src, sh.inputs[loc]]);
      bindings = sh.bindings;
      const missing = Object.keys(sh.inputs).filter(l => !outputs.some(([loc]) => loc === +l));
      if (missing.length && !sh.warned) {
        sh.warned = true;
        this.log(`unmapped PS inputs ${missing} inputs=${JSON.stringify(sh.inputs)} map=${d.inputs.map(x => x | 0)}\n${sh.wgsl.slice(-400)}`);
      }
    } else {
      const fixed = this.fixedShader(d);
      fsKey = fixed.code;
      fs = this.shaders.get(fsKey)?.module;
      if (!fs) {
        fs = device.createShaderModule({code: fixed.code});
        this.shaders.set(fsKey, {module: fs});
      }
      outputs = [[0, 1, 'vec4f'], [1, 2, 'vec4f'], [2, 3, 'vec4f']];
      bindings = fixed.used.flatMap(i => [{binding: 2 * i, type: 'texture_2d<f32>'}, {binding: 2 * i + 1, type: 'sampler'}]);
    }
    const vsCode = this.vertexShader(attrs, outputs, !sh);
    let vs = this.shaders.get(vsCode)?.module;
    if (!vs) {
      vs = device.createShaderModule({code: vsCode});
      this.shaders.set(vsCode, {module: vs});
    }
    const blend = d.blendEnable ? {color: {srcFactor: BLEND[d.srcBlend], dstFactor: BLEND[d.dstBlend], operation: BLENDOP[d.blendOp]},
      alpha: {srcFactor: BLEND[d.srcBlend], dstFactor: BLEND[d.dstBlend], operation: BLENDOP[d.blendOp]}} : undefined;
    const writeMask = d.colorWrite & (d.opaque ? 7 : 15);
    const topology = d.topology === FAN ? 'triangle-list' : TOPOLOGY[d.topology];
    const group = this.groupLayout(bindings);
    device.pushErrorScope('validation');
    const pipeline = device.createRenderPipeline({layout: group.pipelineLayout,
      vertex: {module: vs, entryPoint: 'vs', buffers: [{arrayStride: d.stride, attributes: attrs.map(({shaderLocation, offset, format}) => ({shaderLocation, offset, format}))}]},
      fragment: {module: fs, entryPoint: 'main', targets: [{format: this.textures.get(d.target).fmt, blend, writeMask}]},
      primitive: {topology, stripIndexFormat: d.indices && topology.endsWith('strip') ? 'uint32' : undefined}});
    device.popErrorScope().then(e => e && this.log(`pipeline error: ${e.message}\nVS:${vsCode}\nFS:${sh ? sh.wgsl.slice(-300) : fsKey}`));
    this.stats.pipelines++;
    const slots = bindings.map(({binding, type}) => ({binding, want3d: type.includes('3d')}));
    return {pipeline, group, slots, constants: bindings.some(b => b.binding === 32)};
  }

  textureFor(u, b, slot, shader) {
    const t = this.textures.get(u[b + 43 + (slot.binding >> 1) * 13]);
    if (t && (t.dimension === '3d') === slot.want3d)
      return t;
    return slot.want3d ? this.dummies.black3d : shader ? this.dummies.black2d : this.dummies.white;
  }

  bindGroup(p, u, b, shader) {
    const k = this.groups.begin();
    k.add(p.group.id);
    for (const slot of p.slots) {
      if (slot.binding < 32)
        k.add(slot.binding & 1 ? this.sampler(u, b + 43 + (slot.binding >> 1) * 13 + 1).serial : this.textureFor(u, b, slot, shader).serial);
    }
    let group = k.get();
    if (!group) {
      if (this.groups.size > 4096)
        this.groups.clear();
      const entries = p.slots.map(slot => {
        const {binding} = slot;
        if (binding >= 32)
          return binding === 32 ? {binding, resource: {buffer: this.ring, size: CONSTANTS_SIZE}} : {binding, resource: {buffer: this.zeros}};
        if (binding & 1)
          return {binding, resource: this.sampler(u, b + 43 + (binding >> 1) * 13 + 1)};
        return {binding, resource: this.textureFor(u, b, slot, shader).view};
      });
      group = k.set(this.device.createBindGroup({layout: p.group.layout, entries}));
    }
    return group;
  }

  uniform(f, b) {
    const half = this.halfPixel === 1 ? 1 : 0;
    const cx = Math.fround(half / f[b + 6]), cy = Math.fround(half / f[b + 7]);
    let same = this.lastUniform >= 0 && cx === this.lastClip[0] && cy === this.lastClip[1];
    for (let i = 0; same && i < 16; i++)
      same = f[b + 26 + i] === this.lastMatrix[i];
    if (same)
      return this.lastUniform;
    const offset = this.alloc(UNIFORM_SIZE, 256), at = offset >> 2;
    this.lastMatrix.set(f.subarray(b + 26, b + 42));
    this.stagingF32.set(this.lastMatrix, at);
    this.stagingF32[at + 16] = cx;
    this.stagingF32[at + 17] = cy;
    this.lastClip[0] = cx;
    this.lastClip[1] = cy;
    return this.lastUniform = offset;
  }

  fanBuffer(vertexCount) {
    if (vertexCount > this.fanCapacity) {
      this.fanCapacity = Math.max(1024, 2 ** Math.ceil(Math.log2(vertexCount)));
      const n = (this.fanCapacity - 2) * 3;
      this.fanIndices = this.device.createBuffer({size: n * 4, usage: GPUBufferUsage.INDEX, mappedAtCreation: true});
      const idx = new Uint32Array(this.fanIndices.getMappedRange());
      for (let i = 0; i < this.fanCapacity - 2; i++)
        idx.set([0, i + 1, i + 2], i * 3);
      this.fanIndices.unmap();
    }
    return this.fanIndices;
  }

  draw(ptr) {
    const u = this.u32, f = this.f32, b = ptr >> 2;
    const shader = u[b + 15];
    const sh = shader ? this.shaders.get(shader) : null;
    if (shader && !sh) {
      this.stats.skipped++;
      return;
    }
    const target = u[b], topology = u[b + 8], stride = u[b + 10], vertexCount = u[b + 11], vertices = u[b + 12], indices = u[b + 13], indexCount = u[b + 14];
    if (!vertexCount || !stride)
      return;
    const key = this.pipelineKey(u, b, shader);
    const p = key.get() ?? key.set(this.createPipeline(this.readDraw(ptr), sh));
    const group = this.bindGroup(p, u, b, shader);

    const vbytes = stride * vertexCount;
    this.reserve(vbytes + stride + indexCount * 4 + DRAW_OVERHEAD);
    if (!this.pass || this.passTarget !== target)
      this.beginPass(target);
    const voffset = this.alloc(vbytes, stride);
    this.staging.set(this.u8.subarray(vertices, vertices + vbytes), voffset);
    let ioffset = 0;
    if (indices) {
      ioffset = this.alloc(indexCount * 4, 4);
      this.stagingU32.set(u.subarray(indices >> 2, (indices >> 2) + indexCount), ioffset >> 2);
    }
    const uoffset = this.uniform(f, b);
    let coffset = -1;
    if (p.constants) {
      coffset = this.alloc(CONSTANTS_SIZE, 256);
      const c = u[b + 42] >> 2;
      this.stagingF32.set(f.subarray(c, c + CONSTANTS_SIZE / 4), coffset >> 2);
    }

    const pass = this.pass, bound = this.bound;
    if (bound.pipeline !== p.pipeline) {
      pass.setPipeline(p.pipeline);
      bound.pipeline = p.pipeline;
    }
    if (coffset >= 0) {
      this.dynamicOffset[0] = coffset;
      pass.setBindGroup(0, group, this.dynamicOffset);
      bound.group = null;
    } else if (bound.group !== group) {
      pass.setBindGroup(0, group);
      bound.group = group;
    }
    if (bound.uniform !== uoffset) {
      this.dynamicOffset[0] = uoffset;
      pass.setBindGroup(1, this.uniformGroup, this.dynamicOffset);
      bound.uniform = uoffset;
    }
    const vp = this.halfPixel === 2 ? 0.5 : 0;
    const x = f[b + 4] + vp, y = f[b + 5] + vp, w = f[b + 6], h = f[b + 7];
    const v = bound.viewport;
    if (!v || v[0] !== x || v[1] !== y || v[2] !== w || v[3] !== h) {
      pass.setViewport(x, y, w, h, 0, 1);
      bound.viewport = [x, y, w, h];
    }
    if (!bound.vertex) {
      pass.setVertexBuffer(0, this.ring);
      bound.vertex = true;
    }
    const first = voffset / stride;
    if (indices) {
      if (bound.index !== this.ring) {
        pass.setIndexBuffer(this.ring, 'uint32');
        bound.index = this.ring;
      }
      pass.drawIndexed(indexCount, 1, ioffset >> 2, first);
    } else if (topology === FAN) {
      if (vertexCount >= 3) {
        const fan = this.fanBuffer(vertexCount);
        if (bound.index !== fan) {
          pass.setIndexBuffer(fan, 'uint32');
          bound.index = fan;
        }
        pass.drawIndexed((vertexCount - 2) * 3, 1, 0, first);
      }
    } else {
      pass.draw(vertexCount, 1, first);
    }
    this.stats.draws++;
  }

  finish(id) {
    this.flush();
    this.finished = id;
  }

  async readback(id = this.finished) {
    const t = this.textures.get(id);
    const bytesPerRow = Math.ceil(t.width * 4 / 256) * 256;
    const buffer = this.device.createBuffer({size: bytesPerRow * t.height, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ});
    const encoder = this.device.createCommandEncoder();
    encoder.copyTextureToBuffer({texture: t.tex}, {buffer, bytesPerRow}, [t.width, t.height, 1]);
    this.device.queue.submit([encoder.finish()]);
    await buffer.mapAsync(GPUMapMode.READ);
    const src = new Uint8Array(buffer.getMappedRange());
    const rgb = new Uint8Array(t.width * t.height * 3);
    for (let y = 0; y < t.height; y++)
      for (let x = 0; x < t.width; x++) {
        const s = y * bytesPerRow + x * 4, o = (y * t.width + x) * 3;
        rgb[o] = src[s + 2];
        rgb[o + 1] = src[s + 1];
        rgb[o + 2] = src[s];
      }
    buffer.unmap();
    return {width: t.width, height: t.height, rgb};
  }
}
