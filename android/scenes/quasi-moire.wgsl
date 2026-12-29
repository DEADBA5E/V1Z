// native/quasi-moire: two triangular lattices twisted a few degrees apart,
// the moire of two lattices — twisted bilayer graphene, the trick that turns
// two ordinary crystals into a room where electrons go flat.
//
// Each layer is a triangular lattice: three cosine waves whose vectors point
// 120 degrees apart. The second layer is the same three waves turned by
// theta. The two lattices beat against each other: their difference waves
// carry vectors (k - R_theta k), small ones, and their sum is the moire
// superlattice — big soft cells of period a / (2 sin(theta/2)). Near the
// magic angle (1.05 degrees for graphene) that period runs away and the
// electronic bands flatten; here theta is kept where the superlattice is big
// enough to see, and the mid band turns the twist dial, so the cells swell
// and shrink while you watch.
//
// The fine lattice is the two layers' atoms; the big cells are tinted by
// their stacking — AA regions, where the layers sit on one another, glow
// apart from the AB regions where they are staggered. The whole thing drifts
// and turns on irrational periods, so it never ends and never starts over.

const TAU5: f32 = 6.283185307179586;
// Waves of the fine lattice per screen height.
const CELLS: f32 = 30.0;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    let t = u.time;
    // drift forever on irrational periods
    let drift = vec2<f32>(
        0.47 * cos(TAU5 * t / 46.0) + 0.16 * cos(TAU5 * t / 15.3),
        0.47 * sin(TAU5 * t / 58.0) + 0.16 * sin(TAU5 * t / 19.1));
    let turn = TAU5 * t / 127.0;
    let cr = cos(turn);
    let sr = sin(turn);
    let q = vec2<f32>(cr * p.x - sr * p.y, sr * p.x + cr * p.y) + drift;
    // the twist dial: a few degrees, ridden by the mid band
    let theta = 0.085 + 0.115 * u.mid;
    let k = TAU5 * CELLS;

    var fa = 0.0;
    var fb = 0.0;
    var moire = 0.0;
    for (var j = 0; j < 3; j = j + 1) {
        let a = TAU5 * f32(j) / 3.0;
        let ka = vec2<f32>(cos(a), sin(a)) * k;
        let kb = vec2<f32>(cos(a + theta), sin(a + theta)) * k;
        fa = fa + cos(dot(ka, q));
        fb = fb + cos(dot(kb, q));
        // the difference wave: the moire superlattice itself
        moire = moire + cos(dot(ka - kb, q));
    }
    let na = fa / 3.0;
    let nb = fb / 3.0;
    let mc = 0.5 + 0.5 * (moire / 3.0);  // big soft cells, 0..1
    // the fine lattice: bright where either layer has an atom
    let fine = smoothstep(0.35, 0.95, max(na, nb));

    // big cells in the cool accent, their centers glowing in the third (AA)
    var rgb = u.accents[0] * (0.04 + 0.55 * mc * mc);
    rgb = rgb + gradient3(mc, t) * (0.20 * mc);
    let aa = smoothstep(0.68, 0.96, mc);
    rgb = rgb + u.accents[2] * (0.30 * aa);
    // the fine lattice, hot accent
    rgb = rgb + u.accents[1] * (0.42 * fine);
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.74 + 0.42 * kick) + u.accents[1] * (0.16 * kick);
    // the treble lights the fine lattice
    rgb = rgb + u.accents[2] * (0.22 * u.treb * fine);
    return vec4<f32>(rgb * u.fade, u.fade);
}

// A smooth color cycling through the three accents.
fn gradient3(x: f32, t: f32) -> vec3<f32> {
    let v = fract(x * 0.8 + t / 163.0) * 3.0;
    let i = u32(v);
    let f = v - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}
