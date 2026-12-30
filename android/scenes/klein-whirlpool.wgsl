// native/klein-whirlpool: a double spiral of pearls shrinking into a
// loxodromic fixed point — the local picture at the fixed point of any
// Kleinian group — a zoom that never ends and never starts over, colored
// through the three accent colors.
//
// The pearls are the orbit of one circle under the loxodromic Mobius map
// z -> L z with L = rho e^{i theta} (rho = 1.35, theta = 18 degrees), and
// their negatives: two arms of a double spiral accumulating at 0 and at
// infinity, every pearl tangent to its two neighbours in its arm (the
// radius r of the first circle is chosen so: |1 - L| = r (1 + rho)). This
// is the limit-set picture of the cyclic group <z -> L z> joined with the
// inversion in the first pearl: exactly the spiralling circle chains of
// Indra's Pearls at a loxodromic fixed point. The arms themselves glow: in
// the tile below a whole arm lies on one line, the string the pearls hang
// from.
//
// The pattern is drawn on the torus (ln|z|, arg z) tiled by z -> L z, so
// magnify by rho and turn by theta and the picture is the same — exactly,
// in f32, at any depth: the zoom period is ln rho e-folds with the turn
// theta applied across it, and u.zoom is kept inside that period: at the
// wrap nothing changes.
//
// zoom-period: 0.3001045926503382

const RHO: f32 = 1.35;
const LN_RHO: f32 = 0.3001045926503382;
const THETA: f32 = 0.3141592653589793; // 18 degrees
const TAU: f32 = 6.283185307179586;
const PERIOD: f32 = 0.3001045926503382;
const TURN: f32 = 0.3141592653589793;
// The first pearl: centre 1, radius r, tangent to its images under L and 1/L.
const PEARL_R: f32 = 0.214734;
const WIDTH: f32 = 1.2;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// The pattern on the torus tile (uu radial, vv angular, both 0..1): two
// pearls, one for each arm, with glowing rims, over a faint spiral mist.
// Returns (rgb-carrier distance fields packed): dist to pearl curves.
fn tile(w: vec2<f32>, uu: f32) -> vec3<f32> {
    // arm 0 pearl at w = 1, arm 1 pearl at w = -1
    let d0 = length(w - vec2<f32>(1.0, 0.0)) - PEARL_R;
    let d1 = length(w + vec2<f32>(1.0, 0.0)) - PEARL_R;
    return vec3<f32>(d0, d1, min(d0, d1));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let through = clamp(u.zoom / PERIOD, 0.0, 1.0);
    let turn = TURN * through;
    let scale = WIDTH * exp(-PERIOD * through);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let z = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale;
    let px = scale / min(u.resolution.x, u.resolution.y);

    // fold into the tile: z = w * RHO^m * e^{i m THETA}
    let rr = max(length(z), 1e-12);
    let s = log(rr) / LN_RHO;
    let m = floor(s);
    let uu = s - m;
    let vv = fract((atan2(z.y, z.x) - m * THETA) / TAU);
    let w = vec2<f32>(cos(vv * TAU), sin(vv * TAU)) * exp(uu * LN_RHO);
    let ds = tile(w, uu);
    // one tile step multiplies world sizes by RHO^m
    let mag = exp(m * LN_RHO);
    let d0 = ds.x * mag;
    let d1 = ds.y * mag;
    let dmin = ds.z * mag;

    // pearl bodies: arm 0 in the cool accent, arm 1 in the hot one
    let body = 1.0 - smoothstep(-px, px, dmin);
    let which = (1.0 - smoothstep(-px, px, d0)) - (1.0 - smoothstep(-px, px, d1));
    var rgb = mix(u.accents[0], u.accents[1], clamp(0.5 + 0.5 * which, 0.0, 1.0));
    // shade the pearls: a lit body, a bright rim, a darker heart
    let rim = exp(-3.0 * abs(dmin) / max(px, 1e-12));
    let heart = 1.0 - smoothstep(-0.6 * PEARL_R * mag, 0.0, dmin);
    rgb = rgb * (0.6 + 0.6 * rim) * (1.0 - 0.35 * heart) + u.accents[2] * (0.7 * rim);
    // the strings the pearls hang on: the arms' spiral curves (vv = 0, 0.5)
    let a0 = abs(fract(vv + 0.5) - 0.5);
    let a1 = abs(fract(vv) - 0.5);
    let string = exp(-2.0 * min(a0, a1) * TAU * rr / max(px * 3.0, 1e-12));
    // pearls finer than a couple of pixels dissolve into mist
    let sizefade = clamp(PEARL_R * mag / (2.5 * px), 0.0, 1.0);
    // the mist between pearls: a faint spiral glow, denser toward the vortex
    let mist = 0.17 + 0.16 * (1.0 - uu);
    let bg = mix(u.accents[0], u.accents[2], 0.35 + 0.35 * sin(vv * TAU + uu * 4.0)) * mist;
    rgb = mix(bg + u.accents[1] * (0.32 * string), rgb, clamp(body * sizefade + rim * sizefade * 0.6, 0.0, 1.0));
    // the strings show through the mist between the pearls
    rgb = rgb + u.accents[2] * (0.22 * string);

    // a kick on the beat brightens the rims and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick * rim);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
