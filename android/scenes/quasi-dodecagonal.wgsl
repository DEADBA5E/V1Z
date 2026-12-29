// native/quasi-dodecagonal: the dodecagonal quasicrystal as six plane waves
// in interference, drawn the way a scanning-tunnelling microscope sees it: a
// field of discrete atoms sitting in a dim sea of electron density.
//
// Six waves whose vectors point every 30 degrees sum to a quasiperiodic
// field with twelve-fold symmetry, locally isomorphic to the square-triangle
// tiling of squares and equilateral triangles — the dodecagonal quasicrystal
// of Stampfli and Gaahler (1986). Its inflation is 2+sqrt3 with a 15-degree
// turn, so a faint second shell of waves at 2+sqrt3 times the wavenumber,
// turned 15 degrees, is mixed in: the same structure one generation deeper.
//
// The atoms sit at the field's maxima. The distance to the nearest maximum is
// read off the gradient: near a peak the field falls quadratically, so its
// distance is |grad| / (half the trace of the Hessian), carried in closed
// form from the same six waves. That keeps the atoms as crisp dots, never
// merged blobs, at any resolution.
//
// The phasons (the m=2 mode of the six phases) are driven by the mid band;
// the bass breathes the atoms' radius; the whole field drifts and turns on
// irrational periods, so it never ends and never starts over.

const TAU5: f32 = 6.283185307179586;
const DODEC: f32 = 3.732050807568877;  // 2 + sqrt3, the inflation
// Waves per screen height at the unit shell.
const CELLS: f32 = 11.0;
// Atoms per unit of the field: the distance to the nearest maximum is
// read off the gradient. Near a peak of the primary shell the field falls
// quadratically with mean curvature 3 k^2 (six waves: sum(k_j k_j^T) =
// 3 k^2 I), so the distance is |grad| / (3 k^2).
const W2: f32 = 0.08;  // second-shell weight, a faint hint of the hierarchy

// The field and its gradient at q, turned by `turn`, with phason amplitude pa.
fn field(q: vec2<f32>, k: f32, turn: f32, pa: f32, ps: f32) -> vec3<f32> {
    var f = 0.0;
    var g = vec2<f32>(0.0);
    for (var j = 0; j < 6; j = j + 1) {
        let a = TAU5 * f32(j) / 6.0 + turn;
        let dir = vec2<f32>(cos(a), sin(a));
        let ph = pa * cos(2.0 * TAU5 * f32(j) / 6.0 + ps);
        let s1 = k * dot(dir, q) + ph;
        f = f + cos(s1);
        g = g - dir * (k * sin(s1));
        // the second shell, turned a further 15 degrees
        let a2 = a + TAU5 / 24.0;
        let dir2 = vec2<f32>(cos(a2), sin(a2));
        let s2 = DODEC * k * dot(dir2, q) - ph;
        f = f + W2 * cos(s2);
        g = g - dir2 * (W2 * DODEC * k * sin(s2));
    }
    return vec3<f32>(f, g.x, g.y);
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

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    let t = u.time;
    // drift forever on irrational periods, never repeating
    let drift = vec2<f32>(
        0.61 * cos(TAU5 * t / 44.0) + 0.20 * cos(TAU5 * t / 14.1),
        0.61 * sin(TAU5 * t / 57.0) + 0.20 * sin(TAU5 * t / 17.9));
    let turn = TAU5 * t / 109.0;
    // the phason rides the mid band, strongly
    let pa = 0.4 + 0.8 * u.mid;
    let ps = TAU5 * t / 59.0;
    let k = TAU5 * CELLS;
    let cr = cos(turn);
    let sr = sin(turn);
    let q = vec2<f32>(cr * p.x - sr * p.y, sr * p.x + cr * p.y) + drift;
    let fg = field(q, k, turn, pa, ps);
    let f = fg.x;
    // distance to the nearest maximum, in world units
    let dmax = length(vec2<f32>(fg.y, fg.z)) / max(3.0 * k * k, 1e-4);
    // a normalised field, roughly -1..1
    let fval = clamp(f / 7.0, -1.0, 1.0);
    // atom radius in world units: a couple of pixels, breathing on the bass
    let kick = exp(-6.0 * fract(u.beat));
    let d0 = (2.5 / u.resolution.y) * (1.0 + 0.35 * u.bass + 0.2 * kick);
    // an atom is a crisp dot at a maximum, sitting in a dim sea
    let atom = exp(-(dmax / d0) * (dmax / d0)) * smoothstep(0.42, 0.88, 0.5 + 0.5 * fval);
    let sea = smoothstep(-0.25, 0.55, fval);
    // color: the sea tinted by the cool accent and a slow gradient, the atoms hot
    var rgb = u.accents[0] * (0.04 + 0.16 * sea);
    rgb = rgb + gradient(fval * 0.8 + t / 149.0) * (0.30 * sea);
    rgb = rgb + u.accents[1] * (0.75 * atom);
    // a kick brightens and pushes toward the hot accent
    rgb = rgb * (0.78 + 0.40 * kick) + u.accents[1] * (0.16 * kick);
    // the treble glitters the sea and the atoms
    rgb = rgb + u.accents[2] * (0.22 * u.treb * (sea + atom));
    return vec4<f32>(rgb * u.fade, u.fade);
}
