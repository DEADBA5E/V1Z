// native/droste-golden: the golden spiral — the whirling rectangles' arcs as
// one smooth logarithmic spiral, a ribbon that winds into the eye forever.
// A zoom that never ends and never starts over, colored through the three
// accent colors.
//
// The golden spiral is r = phi^(2 theta / pi): each quarter turn out grows by
// phi, exactly the whirling golden rectangle's self-similarity. Drawn on the
// log-polar torus (ln|z| / ln phi, arg z / 2pi) it is the straight line
// v = u/4 + c, and the tile is invariant under z -> L z with
// L = phi e^{i pi/2}: zoom in by phi and turn a quarter and the picture is the
// same. So the zoom period is ln phi e-folds with a quarter turn across it,
// and u.zoom is kept inside that period: at the wrap nothing changes, and the
// rotation is real — the ribbon visibly screws inward as it zooms.
//
// zoom-period: 0.48121182505960347

const PHI: f32 = 1.618033988749895;
const LN_PHI: f32 = 0.48121182505960347;
const THETA: f32 = 1.5707963267948966; // pi/2: the quarter turn
const TAU: f32 = 6.283185307179586;
const PERIOD: f32 = 0.48121182505960347;
const TURN: f32 = 1.5707963267948966;
const WIDTH: f32 = 1.7;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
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

// The tile (uu, vv in [0,1)^2): the golden spiral passes it as the straight
// line vv = uu/4, a glowing ribbon; the square's corners are the four radial
// spokes vv = k/4; a second arm, the golden rectangle's other long edge, runs
// beside it. sig is the pixel's size in vv units, for anti-aliasing.
fn tile(uu: f32, vv: f32, sig: f32, depth: f32) -> vec3<f32> {
    // the main ribbon: vv = uu/4, a soft band with a bright leading edge
    let s = vv - uu * 0.25;
    let w = max(sig * 2.2, 0.011);
    let ribbon = exp(-s * s / (w * w));
    let edge = exp(-uu * 5.0); // the leading (inner) end glows hotter
    // the rectangle's second long edge, a parallel arm a fixed step off
    let s2 = vv - uu * 0.25 - 0.11;
    let arm2 = exp(-s2 * s2 / (w * w));
    // radial spokes at the four corners of each square: vv = 0, 1/4, 1/2, 3/4
    let sp = fract(4.0 * vv);
    let spoke = 1.0 - smoothstep(0.0, max(sig * 2.0, 0.008), min(sp, 1.0 - sp));

    // color: cycles down the ribbon, pulls to the hot accent at the edges
    let rgb = gradient(uu * 1.5 + vv * 2.0);
    var out = rgb * (0.22 + 1.5 * ribbon + 0.55 * arm2);
    out = out + u.accents[1] * (0.5 * ribbon * edge);
    out = out + u.accents[2] * (0.28 * spoke * (0.6 + 0.4 * ribbon));
    return out;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // how far through the period: 0 to 1
    let through = clamp(u.zoom / PERIOD, 0.0, 1.0);
    let turn = TURN * through;
    let scale = WIDTH * exp(-PERIOD * through);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let d = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale;

    let r = max(length(d), 1e-9);
    let uu0 = log(r) / LN_PHI;
    let m = floor(uu0);
    let uu = uu0 - m;
    let vv = fract((atan2(d.y, d.x) - m * THETA) / TAU);

    // physical depth, clean across the wrap: one ring deeper at the end of the
    // period is the same ring
    let phys = uu0 + through;
    // the pixel's size in the tile's vv units
    let pix = scale / u.resolution.x;
    let sig = pix / (r * TAU);

    var rgb = tile(uu, vv, sig, phys);

    // the ribbon finer than a couple of pixels melts into the dark eye, and
    // the whole spiral sinks toward it as the rings shrink
    let melt = smoothstep(-7.0, -4.0, phys);
    rgb = mix(u.accents[0] * 0.05, rgb, melt);
    let shade = clamp(exp(0.16 * min(phys, 1.5)), 0.0, 1.0);
    rgb = rgb * shade;
    // a warm glow where the spiral vanishes
    let glow0 = exp(-0.5 * r * r / (9.0 * pix * pix));
    rgb = rgb + u.accents[1] * (0.22 * glow0);

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.74 + 0.42 * kick) + u.accents[1] * (0.14 * kick);
    // the treble adds a faint sparkle along the ribbon
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
