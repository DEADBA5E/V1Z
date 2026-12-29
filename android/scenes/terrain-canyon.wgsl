// native/terrain-canyon: a terraced canyon in banded strata, a river through it.
//
// Sedimentary rock is laid down in horizontal layers, and a river cutting down
// through them exposes the layers as contour bands — the Grand Canyon's walls.
// The terrain is smooth fractal noise, terraced into the discrete strata, and
// coloured band-by-band by elevation (a warm rock ramp through the accents);
// the layer boundaries themselves catch the light as thin lines. A meandering
// river — two incommensurable sine bends, so it never comes back on itself —
// carves a dark channel through the middle. The bass carves the channel deeper,
// a kick brightens the sunlit terraces, and the treble sharpens the layer lines.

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

fn fbm(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    for (var i: i32 = 0; i < 4; i = i + 1) {
        v = v + a * vnoise(q);
        q = q * 2.04 + vec2<f32>(3.9, 6.1);
        a = a * 0.5;
    }
    return v;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let uv = in.uv;
    let p = (uv - 0.5) * vec2<f32>(aspect, 1.0) * 2.7;
    let drift = vec2<f32>(u.time * 0.009, u.time * 0.027);

    let h = fbm(p * 1.15 + drift);
    // terrace into the strata
    let bands = 6.0;
    let terr = floor(h * bands) / bands;

    // slope for the sun
    let e = 0.05;
    let hx = fbm((p + vec2<f32>(e, 0.0)) * 1.15 + drift);
    let hy = fbm((p + vec2<f32>(0.0, e)) * 1.15 + drift);
    let n = normalize(vec3<f32>((h - hx) / e, (h - hy) / e, 0.75));
    let sun = normalize(vec3<f32>(0.4, 0.75, 0.55));
    let diff = clamp(dot(n, sun), 0.0, 1.0);

    // the strata: warm rock ramp by elevation
    let bandcol = mix(u.accents[0], u.accents[2], smoothstep(0.05, 0.95, terr));
    var rock = mix(u.accents[0] * 0.09, bandcol * 0.95, diff * 0.85 + 0.15);

    // thin bright layer lines at the stratum boundaries
    let layer = 1.0 - smoothstep(0.0, 0.05, abs(fract(h * bands + 0.5) - 0.5));
    rock = rock + bandcol * layer * 0.5;

    // the river: a meander of two incommensurable bends, carved dark
    let mx = 0.45 * sin(p.y * 1.7 + u.time * 0.06) + 0.2 * sin(p.y * 3.4 - u.time * 0.04);
    let river = 1.0 - smoothstep(0.02, 0.4, abs(p.x - mx));
    let water = u.accents[1] * 0.14 + u.accents[0] * 0.04;
    let depth = river * (0.6 + 0.8 * u.bass);
    var rgb = mix(rock, water, depth);

    // a kick brightens the sunlit terraces
    let kick = exp(-5.0 * fract(u.beat));
    rgb = rgb * (1.0 + 0.16 * kick) + u.accents[2] * (0.08 * kick * diff);
    // the treble sharpens the layer lines
    rgb += bandcol * (0.1 * u.treb * layer);

    let g = pow(max(rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(g * u.fade, u.fade);
}
