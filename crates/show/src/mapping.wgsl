struct Globals {
    meters: vec4f,
    colors: array<vec4f, 3>,
}
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var picture: texture_2d<f32>;
@group(0) @binding(3) var cover: texture_2d<f32>;
@group(0) @binding(4) var effects: texture_2d<f32>;
@group(0) @binding(5) var words: texture_2d<f32>;

struct Out {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) look: vec4f,
}

@vertex
fn vs(@location(0) pos: vec4f, @location(1) uv: vec2f, @location(2) look: vec4f) -> Out {
    return Out(pos, uv, look);
}

@vertex
fn vs_effect(@location(0) pos: vec4f, @location(1) uv: vec2f, @location(2) look: vec4f) -> Out {
    return Out(select(vec4f(0.0), pos, look.x > 3.5), uv, look);
}

fn filled(uv: vec2f, section: f32, source: f32) -> vec2f {
    let r = section / source;
    return (uv - 0.5) * vec2f(min(r, 1.0), min(1.0 / r, 1.0)) + 0.5;
}

fn pulse(uv: vec2f, aspect: f32, band: u32) -> vec3f {
    let p = (uv - 0.5) * vec2f(aspect, 1.0) * 2.0;
    let hit = g.meters[band];
    let r = length(p) / max(min(aspect, 1.0), 0.01);
    let core = exp(-r * r * mix(6.0, 1.2, hit));
    let ring = smoothstep(0.25, 0.0, abs(r - 0.3 - hit)) * hit;
    return g.colors[band].rgb * (0.15 + core * (0.6 + hit)) + g.colors[(band + 1u) % 3u].rgb * ring;
}

fn tint(t: f32) -> vec3f {
    let x = fract(t) * 3.0;
    let i = u32(x);
    return mix(g.colors[i % 3u].rgb, g.colors[(i + 1u) % 3u].rgb, smoothstep(0.0, 1.0, fract(x)));
}

fn plasma(p: vec2f, t: f32) -> vec3f {
    let v = sin(p.x * 5.0 + t) + sin(p.y * 6.0 - t * 1.3) + sin(length(p + vec2f(sin(t), cos(t)) * 0.4) * 10.0 - t * 2.0);
    return tint(v * 0.16 + t * 0.05) * (0.25 + 0.45 * (1.0 + sin(v * 2.5)) * (0.7 + g.meters.y));
}

fn tunnel(p: vec2f, t: f32) -> vec3f {
    let r = length(p) + 0.001;
    let turn = atan2(p.y, p.x) / 6.2832;
    let d = 0.25 / r + t * 0.6;
    let rings = smoothstep(0.35, 0.65, abs(fract(d * 2.0) - 0.5) * 2.0);
    return tint(d * 0.15) * rings * (0.55 + 0.45 * cos(turn * 50.2655 + d * 2.0)) * smoothstep(0.0, 0.35, r) * (1.0 + g.meters.x);
}

fn cells(p: vec2f, t: f32) -> vec3f {
    let q = p * 4.0;
    let home = floor(q);
    var near = 9.0;
    var which = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = home + vec2f(f32(x), f32(y));
            let h = fract(sin(vec2f(dot(c, vec2f(127.1, 311.7)), dot(c, vec2f(269.5, 183.3)))) * 437.585);
            let d = length(c + 0.5 + 0.4 * sin(t + 6.2832 * h) - q);
            if (d < near) { near = d; which = h.x; }
        }
    }
    return tint(which + t * 0.05) * (exp(-near * near * mix(7.0, 2.0, g.meters.z)) * 1.3 + 0.12);
}

fn beams(p: vec2f, t: f32) -> vec3f {
    var c = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        let f = f32(i);
        let a = t * (0.2 + 0.07 * f) + f * 1.57;
        c += tint(f * 0.25 + t * 0.03) * (0.7 + 0.5 * g.meters.z) * exp(-abs(dot(p, vec2f(cos(a), sin(a)))) * mix(45.0, 18.0, g.meters.z));
    }
    return min(c, vec3f(1.0));
}

@fragment
fn fs_effect(in: Out) -> @location(0) vec4f {
    let p = (in.uv - 0.5) * vec2f(in.look.y, 1.0);
    let t = g.colors[2].w;
    var c = vec3f(0.0);
    switch u32(in.look.x) {
        case 4u, 5u, 6u: { c = pulse(in.uv, in.look.y, u32(in.look.x) - 4u); }
        case 7u: { c = plasma(p, t); }
        case 8u, 11u: { c = tunnel(p, t); }
        case 9u: { c = cells(p, t); }
        default: { c = beams(p, t); }
    }
    return vec4f(c, 1.0);
}

@fragment
fn fs(in: Out) -> @location(0) vec4f {
    let kind = u32(in.look.x);
    let aspect = in.look.y;
    let size = vec2f(textureDimensions(picture));
    let fitted = filled(in.uv, aspect, size.x / size.y);
    let spanned = in.pos.xy / vec2f(g.meters.w, g.colors[0].w);
    let art_size = vec2f(textureDimensions(cover));
    let art = textureSample(cover, samp, filled(in.uv, aspect, art_size.x / art_size.y)).rgb;
    var c = vec3f(0.0);
    switch kind {
        case 1u: { c = textureSampleLevel(picture, samp, fitted, 0.0).rgb; }
        case 2u: { c = textureSampleLevel(picture, samp, spanned, 0.0).rgb; }
        case 3u: { c = select(textureSampleLevel(picture, samp, fitted, 0.0).rgb, art, g.colors[1].w > 0.5); }
        case 0u: {}
        case 11u: {
            let said = textureSampleLevel(words, samp, in.uv, 0.0);
            let dim = select(1.0, 0.12, textureDimensions(words).x > 1u);
            c = textureSampleLevel(effects, samp, spanned, 0.0).rgb * dim * (1.0 - said.a) + said.rgb;
        }
        default: { c = textureSampleLevel(effects, samp, spanned, 0.0).rgb; }
    }
    let edge = min(in.uv, 1.0 - in.uv) * vec2f(aspect, 1.0);
    let soft = smoothstep(vec2f(0.0), vec2f(max(in.look.w * 0.5, 0.0001)), edge);
    let mask = soft.x * soft.y;
    return vec4f(c * in.look.z * mask, mask);
}
