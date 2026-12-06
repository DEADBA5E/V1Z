@group(0) @binding(0) var t: texture_2d<f32>;
@group(0) @binding(1) var s: sampler;

struct V {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
};

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    var o: V;
    o.pos = vec4f(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2f(p.x, 1.0 - p.y);
    return o;
}

@fragment fn fs(v: V) -> @location(0) vec4f {
    return textureSample(t, s, v.uv);
}

@fragment fn fs_opaque(v: V) -> @location(0) vec4f {
    return vec4f(textureSample(t, s, v.uv).rgb, 1.0);
}
