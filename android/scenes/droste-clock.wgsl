// native/droste-clock: the spiral clock — dial within dial, winding in toward
// the centre forever, one set of hands serving them all. A zoom that never
// ends and never starts over, colored through the three accent colors.
//
// Each annulus of the log-polar plane is one clock face; the hour marks are
// sheared by one hour per ring inward, so the dial turns with the spiral.
// Magnify by 2 and the picture is the same, so the picture repeats every ln 2
// e-folds with no turn, and u.zoom is kept inside that period: at the wrap
// nothing changes. The hands are radial, so they belong to every dial at
// once: the second hand sweeps one turn per twelve beats.
//
// zoom-period: 0.6931471805599453

const LN2: f32 = 0.6931471805599453;
const PERIOD: f32 = 0.6931471805599453;
const TURN: f32 = 0.0;
const WIDTH: f32 = 1.8;
const TAU: f32 = 6.283185307179586;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// a radial hand at angle ang: glow by distance to the ray, self-similar in r
fn hand(d: vec2<f32>, ang: f32, taper: f32) -> f32 {
    let hd = mul(d, vec2<f32>(cos(-ang), sin(-ang)));
    let r = length(d);
    if (hd.x < 0.0) {
        return 0.0;
    }
    let wdt = r * taper * (1.05 - 0.65 * clamp(hd.x / (1.4 * r + 1e-9), 0.0, 1.0));
    return exp(-hd.y * hd.y / (wdt * wdt + 1e-12));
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
    let th = atan2(d.y, d.x);
    let uu0 = log(r) / LN2;
    let k = floor(uu0);
    let t = uu0 - k;
    let vv = th / TAU;
    // the sheared hour coordinate: one hour per ring inward, continuous
    let h = vv * 12.0 - uu0;

    // the face: alternating tones ring by ring (smooth in the wrap-clean
    // depth k + through)
    let kr = k + through;
    let tone = 0.5 + 0.5 * sin(3.14159265 * kr);
    var face = u.accents[0] * (0.17 + 0.20 * tone);
    // the dial plate: a lighter outer band, a darker heart
    face = face + u.accents[0] * (0.16 * smoothstep(0.45, 0.6, t));
    face = face * (0.75 + 0.5 * smoothstep(0.9, 0.55, t));

    // hour ticks on the outer band, minute ticks finer
    let ht = abs(fract(h + 0.5) - 0.5);
    let hour_tick = (1.0 - smoothstep(0.025, 0.05, ht)) * smoothstep(0.52, 0.58, t) * (1.0 - smoothstep(0.88, 0.94, t));
    let mt = abs(fract(h * 5.0 + 0.5) - 0.5);
    let min_tick = (1.0 - smoothstep(0.008, 0.02, mt)) * smoothstep(0.80, 0.84, t) * (1.0 - smoothstep(0.94, 0.98, t));
    // the twelfth mark is doubled
    let twelve = (1.0 - smoothstep(0.06, 0.09, ht)) * (1.0 - smoothstep(0.02, 0.04, ht));
    face = face + u.accents[2] * (0.72 * hour_tick * (1.0 + twelve));
    face = face + u.accents[2] * (0.30 * min_tick);

    // bezel line at the ring's edge
    let bez = exp(-(1.0 - t) * 24.0) + exp(-t * 30.0);
    face = face + u.accents[2] * (0.22 * bez);

    // the hands: minute, hour, second, all wound by the beat
    let kick = exp(-6.0 * fract(u.beat));
    let ang_m = -TAU * fract(u.beat / 60.0);
    let ang_h = -TAU * fract(u.beat / 720.0);
    let ang_s = -TAU * fract(u.beat / 12.0);
    let hm = hand(d, ang_m, 0.016);
    let hh = hand(d, ang_h, 0.022);
    let hs = hand(d, ang_s, 0.006);
    var rgb = face;
    rgb = rgb + u.accents[1] * (0.65 * hm);
    rgb = rgb + u.accents[1] * (0.85 * hh);
    rgb = rgb + u.accents[2] * (0.45 * hs);
    // the pin at the centre
    let pin = exp(-r * r / (0.0006 * scale * scale + 1e-12));
    rgb = rgb + u.accents[1] * (0.6 * pin);

    // depth: the dials sink, ticks thinner than a few pixels melt away, and
    // the spiral ends in a warm dark
    let phys = uu0 + through;
    let shade = clamp(exp(0.18 * min(phys, 1.5)), 0.0, 1.0);
    let melt = smoothstep(-9.5, -7.0, phys);
    rgb = mix(u.accents[0] * 0.08, rgb * shade, melt);
    let glow0 = exp(-0.5 * r * r / (9.0 * (scale / u.resolution.x) * (scale / u.resolution.x)));
    rgb = rgb + u.accents[1] * (0.22 * glow0);

    rgb = rgb * (0.82 + 0.26 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
