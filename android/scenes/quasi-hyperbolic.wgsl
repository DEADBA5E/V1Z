// native/quasi-hyperbolic: the seven-fold quasicrystal that lives in the
// hyperbolic plane, drawn in the Poincare disc. In the disc, straight lines
// are arcs meeting the rim at right angles, and a "wave" from an ideal point
// on the rim is a stack of horocycles — circles tangent to the rim at that
// point, piling up toward it without end.
//
// Seven ideal points sit on the rim at the vertices of a heptagon. From each,
// a Busemann wave cos(k * beta_j) radiates, where beta_j = log((1-|z|^2) /
// |z - b_j|^2) is the horocyclic coordinate: level sets are the horocycles
// themselves. Summed, the seven weave a seven-fold pattern — the {7,3}
// heptagonal tiling's wave front — sparse and open at the centre, crowding
// infinitely toward the rim, which is exactly what hyperbolic space does and
// why it fades there instead of alias.
//
// The mid band kneads the seven phases (the phason of this order); the bass
// scales the wave number (the lattice breathing); the disc turns slowly on an
// irrational period, so it never ends and never starts over.

const TAU5: f32 = 6.283185307179586;
// Waves across the disc.
const K0: f32 = 11.0;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    let t = u.time;
    // the disc turns forever on an irrational period
    let turn = TAU5 * t / 89.0;
    let cr = cos(turn);
    let sr = sin(turn);
    let z = vec2<f32>(cr * p.x - sr * p.y, sr * p.x + cr * p.y);
    let r2 = dot(z, z);
    // outside the disc is darkness
    if (r2 >= 1.0) {
        return vec4<f32>(u.accents[0] * (0.02 * u.fade), u.fade);
    }
    // the wave number breathes with the bass
    let k = K0 * (1.0 + 0.35 * u.bass);
    // the phason rides the mid band
    let pa = 0.55 + 0.45 * u.mid;
    let ps = TAU5 * t / 67.0;
    let om = 1.0 - r2;  // 1 - |z|^2, the disc's conformal factor

    var f = 0.0;
    for (var j = 0; j < 7; j = j + 1) {
        let bj = vec2<f32>(cos(TAU5 * f32(j) / 7.0), sin(TAU5 * f32(j) / 7.0));
        // beta = log((1-|z|^2) / |z - b_j|^2), the horocyclic coordinate
        let beta = log(om / max(dot(z - bj, z - bj), 1e-4));
        let ph = pa * cos(2.0 * TAU5 * f32(j) / 7.0 + ps);
        f = f + cos(k * beta + ph);
    }
    f = f / 7.0;
    let n = clamp(0.5 + 0.5 * f, 0.0, 1.0);
    // fade toward the rim: hyperbolic detail outruns the pixels, so it dims
    let amp = pow(om, 0.5);
    let bright = smoothstep(0.26, 0.86, n);
    let core = smoothstep(0.70, 0.96, n);
    var rgb = gradient(n * 1.1 + t / 151.0) * (0.16 + 0.70 * bright);
    rgb = rgb + u.accents[2] * (0.36 * core);
    rgb = rgb + u.accents[0] * (0.12 * (1.0 - bright));
    rgb = rgb * amp;
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.76 + 0.42 * kick) + u.accents[1] * (0.15 * kick * amp);
    // the treble lights the crests
    rgb = rgb + u.accents[2] * (0.20 * u.treb * pow(core, 4.0) * amp);
    return vec4<f32>(rgb * u.fade, u.fade);
}

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}
