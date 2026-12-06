const header = `#define M_PI 3.14159265359
#define M_PI_2 6.28318530718
#define M_INV_PI_2 0.159154943091895
uniform float4 rand_frame;
uniform float4 rand_preset;
uniform float4 _qa;
uniform float4 _qb;
uniform float4 _qc;
uniform float4 _qd;
uniform float4 _qe;
uniform float4 _qf;
uniform float4 _qg;
uniform float4 _qh;
uniform float time;
uniform float fps;
uniform float frame;
uniform float progress;
uniform float bass;
uniform float mid;
uniform float treb;
uniform float vol;
uniform float bass_att;
uniform float mid_att;
uniform float treb_att;
uniform float vol_att;
uniform float4 aspect;
uniform float4 texsize;
uniform float4 roam_cos;
uniform float4 roam_sin;
uniform float4 slow_roam_cos;
uniform float4 slow_roam_sin;
uniform float4 _mip;
uniform float blur1_min;
uniform float blur1_max;
uniform float blur2_min;
uniform float blur2_max;
uniform float blur3_min;
uniform float blur3_max;
uniform float scale1;
uniform float scale2;
uniform float scale3;
uniform float bias1;
uniform float bias2;
uniform float bias3;
${Array.from({ length: 32 }, (_, i) => `#define q${i + 1} _q${'abcdefgh'[i >> 2]}.${'xyzw'[i & 3]}`).join('\n')}
#define mip_x _mip.x
#define mip_y _mip.y
#define mip_xy _mip.xy
#define mip_avg _mip.z
#define sampler_FC_main sampler_fc_main
#define sampler_PC_main sampler_pc_main
#define sampler_FW_main sampler_fw_main
#define sampler_PW_main sampler_pw_main
#define GetMain(uv) (tex2D(sampler_main,uv).xyz)
#define GetPixel(uv) (tex2D(sampler_main,uv).xyz)
#define GetBlur1(uv) (tex2D(sampler_blur1,uv).xyz*scale1 + bias1)
#define GetBlur2(uv) (tex2D(sampler_blur2,uv).xyz*scale2 + bias2)
#define GetBlur3(uv) (tex2D(sampler_blur3,uv).xyz*scale3 + bias3)
#define lum(x) (dot(x,float3(0.32,0.49,0.29)))
#define tex2d tex2D
#define tex3d tex3D
#define rad _rad_ang.x
#define ang _rad_ang.y
#define uv _uv.xy
`;

const rotations = ['s', 'd', 'f', 'vf', 'uf', 'rand'].flatMap(kind => [1, 2, 3, 4].map(i => `uniform float4x3 rot_${kind}${i};\n`)).join('');

const stageDefines = {
  warp: '#define uv_orig _uv.zw\n',
  comp: '#define uv_orig _uv.zw\n#define hue_shader _vDiffuse.xyz\n'
};

const entry = 'void PS(float4 _vDiffuse : COLOR, float4 _uv : TEXCOORD0, float2 _rad_ang : TEXCOORD1, out float4 _return_value : COLOR0)\n';

export const builtinSamplers = {
  main: 'sampler2D', fw_main: 'sampler2D', fc_main: 'sampler2D', pw_main: 'sampler2D', pc_main: 'sampler2D',
  blur1: 'sampler2D', blur2: 'sampler2D', blur3: 'sampler2D',
  noise_lq: 'sampler2D', noise_lq_lite: 'sampler2D', noise_mq: 'sampler2D', noise_hq: 'sampler2D', pw_noise_lq: 'sampler2D',
  noisevol_lq: 'sampler3D', noisevol_hq: 'sampler3D'
};

const builtinTexsizes = new Set(['noise_lq', 'noise_mq', 'noise_hq', 'noise_lq_lite', 'noisevol_lq', 'noisevol_hq']);

const templateUniforms = new Set([
  ...Object.keys(builtinSamplers).map(name => 'sampler_' + name),
  ...[...builtinTexsizes].map(name => 'texsize_' + name),
  'time', 'aspect', 'texsize', 'bass', 'mid', 'treb', 'vol', 'bass_att', 'mid_att', 'treb_att', 'vol_att', 'frame', 'fps',
  '_qa', '_qb', '_qc', '_qd', '_qe', '_qf', '_qg', '_qh', 'slow_roam_cos', 'roam_cos', 'slow_roam_sin', 'roam_sin',
  'blur1_min', 'blur1_max', 'blur2_min', 'blur2_max', 'blur3_min', 'blur3_max', 'scale1', 'scale2', 'scale3', 'bias1', 'bias2', 'bias3',
  'rand_frame', 'rand_preset'
]);

const templateNames = ['PI', 'lum', 'fragColor', 'vUv', 'vColor', 'gammaAdj', 'echo_zoom', 'echo_alpha', 'echo_orientation', 'invert',
  'brighten', 'darken', 'solarize', 'resolution', 'fShader', 'decay', 'uv', 'uv_orig', 'rad', 'ang', 'hue_shader', 'ret'];

export class ShaderError extends Error {}

export function stripComments(text) {
  return text.replace(/\/\*[\s\S]*?(\*\/|$)|\/\/[^\r\n]*/g, match => match.replace(/[^\r\n]/g, ' '));
}

function removeSamplerStates(text) {
  for (let at = text.indexOf('sampler_state'); at >= 0; at = text.indexOf('sampler_state')) {
    const start = text.lastIndexOf('=', at);
    const brace = text.indexOf('}', at);
    const end = brace < 0 ? -1 : text.indexOf(';', brace);
    if (start < 0 || end < 0) break;
    text = text.slice(0, start) + text.slice(end);
  }
  return text;
}

function eraseMatches(text, prefix, pattern) {
  const sticky = new RegExp(pattern.source, 'y');
  for (let at = text.indexOf(prefix); at >= 0;) {
    sticky.lastIndex = at;
    const match = sticky.exec(text);
    if (match) {
      text = text.slice(0, at) + text.slice(at + match[0].length);
      at = text.indexOf(prefix);
    } else {
      at = text.indexOf(prefix, at + 1);
    }
  }
  return text;
}

export function referencedSamplers(code) {
  const samplers = new Set(['main']);
  const texsizes = new Set();
  for (const [, name] of code.matchAll(/\bsampler_(\w+)/g)) if (name !== 'state') samplers.add(name);
  for (const [, name] of code.matchAll(/\btexsize_(\w+)/g)) texsizes.add(name);
  const blur = /GetBlur3/.test(code) ? 3 : /GetBlur2/.test(code) ? 2 : /GetBlur1/.test(code) ? 1 : 0;
  for (let i = 1; i <= blur; i++) samplers.add('blur' + i);
  for (const name of ['FC_main', 'PC_main', 'FW_main', 'PW_main']) if (samplers.delete(name)) samplers.add(name.toLowerCase());
  return { samplers, texsizes };
}

function wrap(stage, text) {
  let code = removeSamplerStates(stripComments(text)).replace(/\b(sample|linear|centroid|nointerpolation|noperspective)\b/g, '_bc_$1');
  const body = code.indexOf('shader_body');
  if (body < 0) throw new ShaderError(`${stage} shader is missing shader_body`);
  const open = code.indexOf('{', body);
  const close = code.lastIndexOf('}');
  if (open < 0 || close < open) throw new ShaderError(`${stage} shader has unbalanced braces`);
  code = code.slice(0, body) + entry + '{\nfloat3 ret = 0;\n' + code.slice(open + 1, close) + '\n_return_value = float4(ret.xyz, 1.0);\n}\n';
  return code;
}

function declarations(code) {
  const { samplers, texsizes } = referencedSamplers(code);
  const lines = [];
  for (const name of samplers) {
    lines.push(`uniform ${builtinSamplers[name] ?? (/^noisevol/.test(name) ? 'sampler3D' : 'sampler2D')} sampler_${name};`);
    if (!builtinSamplers[name]) texsizes.add(name);
  }
  for (const name of texsizes) lines.push(`uniform float4 texsize_${name};`);
  return lines.join('\n') + '\n';
}

function topLevelEnd(text, from) {
  let depth = 0;
  for (let i = text.indexOf('{', from); i < text.length; i++) {
    if (text[i] === '{') depth++;
    else if (text[i] === '}' && --depth === 0) return i;
  }
  return -1;
}

function splitArguments(text) {
  const parts = [];
  let depth = 0, start = 0;
  for (let i = 0; i < text.length; i++) {
    if (text[i] === '(') depth++;
    else if (text[i] === ')') depth--;
    else if (text[i] === ',' && depth === 0) {
      parts.push(text.slice(start, i).trim());
      start = i + 1;
    }
  }
  parts.push(text.slice(start).trim());
  return parts;
}

function fixArrayInitializers(text) {
  return text.replace(/^(\s*)(\w+)\[(\d+)\] = (float|vec[234])\[\]\((.*)\);$/gm, (line, indent, name, length, type, list) => {
    const values = splitArguments(list);
    const width = type === 'float' ? 1 : +type.slice(3);
    if (values.length !== length * width) return line;
    const items = width === 1 ? values : Array.from({ length: +length }, (_, i) => `${type}(${values.slice(i * width, (i + 1) * width).join(', ')})`);
    return `${indent}${name} = ${type}[${length}](${items.join(', ')});`;
  });
}

function toButterchurn(stage, glsl, uniforms) {
  glsl = fixArrayInitializers(glsl);
  const main = glsl.lastIndexOf('\nvoid main() {');
  if (main < 0) throw new ShaderError(`${stage} shader translation has no entry point`);
  const mainEnd = topLevelEnd(glsl, main);
  const rename = new RegExp(`\\b(${templateNames.join('|')})\\b`, 'g');
  let head = glsl.slice(0, main).replace(rename, '_bc_$1');
  let body = glsl.slice(glsl.indexOf('{', main) + 1, mainEnd).replace(rename, '_bc_$1');
  head = head.split('\n').filter(line => {
    if (/^#version|^precision |^in |^out /.test(line)) return false;
    const uniform = line.match(/^uniform\s+\w+\s+(\w+)\s*;/);
    return !(uniform && templateUniforms.has(uniform[1]));
  }).join('\n');
  head = head.replace(/^(\s+)(\w+) ((?:new)+)(\w+);$/gm, (line, indent, type, prefix, name) => uniforms.has(name) ? `${indent}${type} ${prefix}${name} = ${name};` : line);
  const diffuse = stage === 'comp' ? 'vec4(hue_shader, 1.0)' : 'vec4(1.0)';
  body = body.replace(/\bfrag_COLOR\b/g, diffuse)
    .replace(/\bfrag_TEXCOORD0\b/g, 'vec4(uv, uv_orig)')
    .replace(/\bfrag_TEXCOORD1\b/g, 'vec2(rad, ang)')
    .replace(/rast_FragData\[0\] = (\w+);/, 'ret = $1.rgb;');
  return `${head}\nshader_body {\n${body}\n}\n`;
}

export function convertShader(translator, stage, text) {
  if (!text || !text.trim()) return '';
  const wrapped = header + (/\brot_/.test(text) ? rotations : '') + stageDefines[stage] + wrap(stage, text);
  let code = translator.preprocess(wrapped);
  code = eraseMatches(code, 'sampler', /sampler(?:2D|3D|)(?:\s+|\().*/);
  code = eraseMatches(code, 'float4', /float4\s+texsize_.*/);
  code = declarations(code) + code;
  const uniforms = new Set([...code.matchAll(/^\s*uniform\s+\w+\s+(\w+)\s*;/gm)].map(match => match[1]));
  return toButterchurn(stage, translator.generate(code, 'PS'), uniforms);
}
