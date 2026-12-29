// native/droste-gallery: the gallery that hangs in itself — a gilded frame on
// a dark wall, and inside the painting a small gilt frame with the painting
// again: ridge over ridge of mountains, one low sun, mist on the water. A
// zoom that never ends and never starts over, colored through the three
// accent colors.
//
// One square of the log-Chebyshev plane is one painting with its wall;
// magnify by 3 and the picture is the same, so the picture repeats every ln 3
// e-folds with no turn, and u.zoom is kept inside that period: at the wrap
// nothing changes. The landscape is the same at every depth — three ridges,
// the sun, its shimmer — only the frames pile up toward the vanishing point.
//
// zoom-period: 1.0986122886681098

const LN3: f32 = 1.0986122886681098;
const PERIOD: f32 = 1.0986122886681098;
const TURN: f32 = 0.0;
const WIDTH: f32 = 2.4;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// the landscape inside one canvas, in canvas coords c in [-1,1]^2
fn paint(c: vec2<f32>, kick: f32) -> vec3<f32> {
    // sky: a band from the warm accent high to the cool at the horizon
    let sky_t = smoothstep(-0.35, 1.0, c.y);
    var rgb = mix(u.accents[0] * 0.35, u.accents[2] * 0.55, sky_t);
    // the sun, low, swelling with the kick
    let sun_d = length(c - vec2<f32>(0.42, 0.28));
    let sun = exp(-sun_d * sun_d * 30.0);
    rgb = rgb + u.accents[1] * (sun * (0.7 + 0.5 * kick));
    rgb = rgb + u.accents[1] * (0.10 * exp(-sun_d * 2.5));
    // three ridges, each darker and nearer
    let r1 = 0.10 * sin(c.x * 2.3 + 0.7) + 0.05 * sin(c.x * 5.1 + 2.0) - 0.05;
    let r2 = 0.08 * sin(c.x * 3.1 + 4.0) + 0.06 * sin(c.x * 6.7 + 1.0) - 0.28;
    let r3 = 0.10 * sin(c.x * 2.6 + 2.9) + 0.07 * sin(c.x * 4.3 + 5.0) - 0.52;
    rgb = mix(u.accents[0] * 0.30, rgb, smoothstep(0.0, 0.02, c.y - r1));
    rgb = mix(u.accents[0] * 0.22, rgb, smoothstep(0.0, 0.02, c.y - r2));
    rgb = mix(u.accents[0] * 0.14, rgb, smoothstep(0.0, 0.02, c.y - r3));
    // water: the sun's shimmer below the shore line
    if (c.y < r3) {
        let shim = exp(-abs(c.x - 0.42) * 6.0) * (0.5 + 0.5 * sin(c.y * 90.0 + c.x * 8.0));
        rgb = rgb + u.accents[1] * (0.10 * shim * (0.6 + 0.6 * kick));
    }
    return rgb;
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

    // square polar: R the Chebyshev radius; one annulus [1,3) is a canvas
    let r = max(abs(d.x), abs(d.y));
    let uu0 = log(max(r, 1e-9)) / LN3;
    let t = uu0 - floor(uu0); // 0 at the inner frame, 1 at the outer
    let rr = max(r, 1e-9);
    // canvas coordinate: unfold the square ring to (-1,1)^2
    let sq = vec2<f32>(d.x / rr, d.y / rr); // on the unit square
    let canvas = sq * (2.0 * t - 1.0);

    let kick = exp(-6.0 * fract(u.beat));
    var rgb = paint(canvas, kick);

    // the gilt frame at each opening, and its shadow
    let gilt = exp(-t * 30.0) + exp(-(1.0 - t) * 18.0);
    rgb = rgb * (0.65 + 0.35 * smoothstep(0.0, 0.06, t)) + u.accents[2] * (0.30 * gilt);
    // the wall between frames: a breath of the cool accent
    let wall = smoothstep(0.88, 0.99, t) + (1.0 - smoothstep(0.01, 0.10, t));
    rgb = mix(rgb, u.accents[0] * 0.16, wall * 0.55);

    // depth: the frames sink, and paintings smaller than a few pixels melt
    let phys = uu0 + through;
    let shade = clamp(exp(0.24 * min(phys, 1.5)), 0.0, 1.0);
    let melt = smoothstep(-9.0, -6.5, phys);
    rgb = mix(u.accents[0] * 0.09, rgb * shade, melt);
    let pix = scale / u.resolution.x;
    let glow0 = exp(-0.5 * r * r / (9.0 * pix * pix));
    rgb = rgb + u.accents[1] * (0.20 * glow0);

    rgb = rgb * (0.82 + 0.26 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
