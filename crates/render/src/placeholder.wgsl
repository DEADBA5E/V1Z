struct U {
    time: f32,
    width: f32,
    height: f32,
    level: f32,
};
@group(0) @binding(0) var<uniform> u: U;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

fn palette(t: f32) -> vec3f {
    return 0.5 + 0.5 * cos(6.28318 * (vec3f(t) + vec3f(0.0, 0.33, 0.67)));
}

@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let aspect = u.width / u.height;
    let uv = (pos.xy / vec2f(u.width, u.height) - 0.5) * vec2f(aspect, 1.0);
    let t = u.time;
    let r = length(uv);
    let a = atan2(uv.y, uv.x);
    var v = sin(r * 18.0 - t * 2.2 + sin(a * 3.0 + t * 0.7) * (1.0 + u.level * 2.0));
    v += sin(uv.x * 9.0 + t * 1.3) + sin(uv.y * 7.0 - t * 0.9);
    v += sin(length(uv - vec2f(sin(t * 0.37), cos(t * 0.29)) * 0.4) * 22.0 - t * 3.0);
    let c = palette(v * 0.18 + t * 0.05) * (0.35 + 0.65 * smoothstep(1.2, 0.0, r));
    return vec4f(c, 1.0);
}
