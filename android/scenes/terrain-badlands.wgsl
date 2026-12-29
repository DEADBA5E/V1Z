// native/terrain-badlands: an eroded badlands of branching drainage valleys.
//
// Water carves a dendritic network: every slope feeds a channel that feeds a
// bigger one, and what is left between the channels are sharp spurs of bare
// rock. The field is built by domain warping — one noise bends the lattice that
// a second noise is read from, which is exactly the feedback that produces
// branching valleys — and then shaded with a high sun so the lit spur crests
// blaze and the steep valley walls fall to near-black. The rock is dry and warm
// throughout. The bass deepens the shadow (more relief), a kick makes the lit
// crests flare, and the treble sharpens the grit at the ridges.

fn hash(p: vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    let q = p3 + dot(p3, p3.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p: vec2<f32>, oct: i32) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    for (var i: i32 = 0; i < oct; i = i + 1) {
        v = v + a * vnoise(q);
        q = q * 2.03 + vec2<f32>(4.7, 2.3);
        a = a * 0.5;
    }
    return v;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let uv = in.uv;
    let p = (uv - 0.5) * vec2<f32>(aspect, 1.0) * 3.0;
    // a slow irrational drift so the badlands never repeat
    let d = vec2<f32>(u.time * 0.011, u.time * 0.031);

    // the drainage warp: one noise field bends the coordinates a second reads
    let wx = fbm((p + d) * 0.8, 3);
    let wy = fbm((p + d) * 0.8 + 37.0, 3);
    let wp = p + d + vec2<f32>(wx - 0.5, wy - 0.5) * 2.2;

    let h = fbm(wp * 1.35, 4);
    let e = 0.045;
    let hx = fbm((wp + vec2<f32>(e, 0.0)) * 1.35, 4);
    let hy = fbm((wp + vec2<f32>(0.0, e)) * 1.35, 4);
    let n = normalize(vec3<f32>((h - hx) / e, (h - hy) / e, 0.6));
    let sun = normalize(vec3<f32>(0.5, 0.7, 0.55));
    let diff = clamp(dot(n, sun), 0.0, 1.0);

    // dry warm rock: the gold accent on the lit crests, red shade
    let lit = mix(u.accents[2], u.accents[0], 0.4) * (0.5 + 0.75 * diff);
    let shade = u.accents[0] * 0.05;
    let col = mix(shade, lit, diff * diff * 0.9 + 0.1);

    // the valley floors gather a little eroded talus, a touch lighter
    let talus = 1.0 - smoothstep(0.12, 0.32, h);
    var rgb = mix(col, u.accents[0] * 0.3, talus * 0.4);

    // the bass deepens the relief: shadows swallow more
    rgb *= 0.75 + 0.45 * (1.0 - u.bass);
    // a kick flares the lit crests
    let kick = exp(-5.5 * fract(u.beat));
    rgb = rgb * (1.0 + 0.2 * kick) + u.accents[2] * (0.1 * kick * diff);
    // the treble sharpens the ridge grit
    rgb += u.accents[1] * (0.04 * u.treb * smoothstep(0.55, 0.9, h));

    let g = pow(max(rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(g * u.fade, u.fade);
}
