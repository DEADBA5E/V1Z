// native/terrain-ridges: an aerial flyover of ridged multifractal mountains.
//
// The height field is ridged value noise: each octave is 1 - |2n - 1|, squared,
// so the crests are sharp spines — Musgrave's "ridged multifractal", the shape
// of glacier-carved arêtes — instead of rounded hills. The camera flies forward
// and drifts sideways on two rates with an irrational ratio, so the flight never
// comes back to where it began. Each pixel shades by the slope of the height
// field against a fixed sun, valleys fill with fog that the bass deepens, the
// highest crests catch snow, a kick warms the sun, and the treble makes the snow
// glint.

fn hash(p: vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    let q = p3 + dot(p3, p3.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// quintic-smoothed value noise, 0..1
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

// ridged multifractal: sharp crests, 0..1
fn ridged(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var a = 0.6;
    var q = p;
    for (var i: i32 = 0; i < 4; i = i + 1) {
        let n = 1.0 - abs(2.0 * vnoise(q) - 1.0);
        v = v + a * n * n;
        q = q * 2.17 + vec2<f32>(3.7, 7.9);
        a = a * 0.5;
    }
    return v;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let uv = in.uv;
    // slight foreshortening: the near edge (bottom) is wider and closer
    let persp = mix(0.72, 1.32, uv.y);
    let q = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5) * persp;
    // fly forward; the sideways drift runs on a different, incommensurable rate
    let p = vec2<f32>(q.x * 1.4 + u.time * 0.016, q.y * 1.4 + u.time * 0.049) * 2.5;

    let h = ridged(p);
    let e = 0.04;
    let hx = ridged(p + vec2<f32>(e, 0.0));
    let hy = ridged(p + vec2<f32>(0.0, e));
    let n = normalize(vec3<f32>((h - hx) / e, (h - hy) / e, 0.55));
    let sun = normalize(vec3<f32>(0.5, 0.35, 0.8));
    let diff = clamp(dot(n, sun), 0.0, 1.0);

    // alpenglow rock: the warm accents, catching the sun's last light
    let rock = mix(u.accents[2], u.accents[0], 0.35) * 0.7;
    // snow on the highest crests, lit gold by the sun
    let snowline = smoothstep(0.78, 0.94, h);
    let snow = mix(vec3<f32>(0.85), u.accents[2], 0.45);
    let surface = mix(rock, snow, snowline);

    // sun-lit slopes are warm, shadowed slopes fall to the cool accent, dark
    let lit = surface * (0.3 + 0.95 * diff);
    let shadow = u.accents[1] * 0.14;
    let col = mix(shadow, lit, diff);

    // fog pools in the valleys and hazes the far (top) edge: a pale rosy haze
    let valley = 1.0 - smoothstep(0.06, 0.3, h);
    let far = smoothstep(0.35, 0.95, uv.y);
    let fog = mix(u.accents[0], vec3<f32>(1.0), 0.6) * 0.4;
    let fogamt = clamp(valley * (0.55 + 0.9 * u.bass) + far * 0.65, 0.0, 0.92);
    var rgb = mix(col, fog, fogamt);

    // a kick warms the whole scene toward the sun accent
    let kick = exp(-5.0 * fract(u.beat));
    rgb = rgb * (1.0 + 0.22 * kick) + u.accents[2] * (0.1 * kick);
    // the treble brightens the snow's glint
    rgb = rgb + snow * (0.14 * u.treb * snowline);

    let g = pow(max(rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(g * u.fade, u.fade);
}
