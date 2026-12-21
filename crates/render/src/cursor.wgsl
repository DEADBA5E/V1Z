struct U {
    alpha: f32,
    size: f32,
};
@group(0) @binding(0) var<uniform> u: U;

struct V {
    @builtin(position) pos: vec4f,
    @location(0) p: vec2f,
};

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    var o: V;
    o.pos = vec4f(p * 2.0 - 1.0, 0.0, 1.0);
    o.p = vec2f(p.x, 1.0 - p.y);
    return o;
}

fn arrow(p: vec2f) -> f32 {
    let q = p * 24.0;
    let inside = q.x >= 0.0 && q.y >= 0.0 && q.y <= 20.0 && q.x <= q.y * 0.62 && (q.y < 15.0 || q.x < (20.0 - q.y) * 0.9 + 1.5);
    return select(0.0, 1.0, inside);
}

@fragment fn fs(v: V) -> @location(0) vec4f {
    let px = 1.0 / u.size;
    let body = arrow(v.p);
    var edge = 0.0;
    for (var dx = -1; dx <= 1; dx++) {
        for (var dy = -1; dy <= 1; dy++) {
            edge = max(edge, arrow(v.p + vec2f(f32(dx), f32(dy)) * px * 1.5));
        }
    }
    let c = mix(vec3f(0.0), vec3f(1.0), body);
    let a = max(body, edge) * u.alpha;
    return vec4f(c * a, a);
}
