// native/droste: a Droste log-spiral that never ends and never starts over,
// colored through the three accent colors.
//
// A pattern is drawn on the torus (ln|z|, arg z) and tiled by the similarity
// z -> L z, L = rho e^{i theta} (rho = 2, theta the golden angle). Because the
// tile is defined in log-polar coordinates, f(L z) = f(z) exactly: zoom in by
// rho and turn by theta and the picture is the same. So the zoom period is
// ln 2 e-folds with the full turn theta applied across it, and u.zoom is kept
// inside that period: at the wrap nothing changes, and the rotation is real —
// the whole picture visibly spirals as it zooms.
//
// zoom-period: 0.6931471805599453
//
// The pattern is a spiral of glowing "comets", one per tile: the comet sits at
// the same place in every tile, so as the tiles shrink and turn they line up
// along a logarithmic spiral, exactly the Droste effect.

const RHO: f32 = 2.0;
const LN_RHO: f32 = 0.6931471805599453;
const THETA: f32 = 2.399963229728653; // the golden angle
const TAU: f32 = 6.283185307179586;
const PERIOD: f32 = 0.6931471805599453;
const TURN: f32 = 2.399963229728653;
const WIDTH: f32 = 1.0;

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

// The pattern on the torus tile (uu, vv in [0,1)^2): a glowing comet whose
// head sits in one corner and whose tail sweeps across the tile, so the tiled
// comets line up into a log-spiral.
fn tile(uu: f32, vv: f32) -> vec3<f32> {
    // comet head at (0.3, 0.5), tail trailing toward -uu (radially inward)
    let h = vec2<f32>(uu - 0.3, vv - 0.5);
    let head = exp(-55.0 * dot(h, h));
    // a tail that fades toward the far edge and bends with the spiral
    let tail = exp(-1.8 * max(uu - 0.3, 0.0) * 12.0) * exp(-40.0 * (vv - 0.5) * (vv - 0.5));
    let body = 0.3 + 1.6 * head + 0.7 * tail;
    // color cycles with the ring, and the comet pulls toward the hot accent
    let rgb = gradient(uu * 2.0 + vv * 0.5);
    let hot = u.accents[1];
    return rgb * body + hot * (0.9 * head + 0.25 * tail);
}

// f(z): the pattern, exactly invariant under z -> L z.
fn droste(z: vec2<f32>) -> vec3<f32> {
    let r = max(length(z), 1e-12);
    let u = log(r) / LN_RHO;
    let v = atan2(z.y, z.x);
    let m = floor(u);
    let uu = u - m;
    let vv = fract((v - m * THETA) / TAU);
    return tile(uu, vv);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let through = clamp(u.zoom / PERIOD, 0.0, 1.0);
    let turn = TURN * through;
    let scale = WIDTH * exp(-PERIOD * through);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let d = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale;
    var rgb = droste(d);
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
