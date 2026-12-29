// native/astro-galaxy: a spiral galaxy's density wave seen face-on, colored
// through the three accent colors.
//
// The spiral arms of a galaxy are not material arms — they would wind up
// tight in a few rotations. They are a density wave (Lin & Shu, 1964): the
// arm pattern turns rigidly at its own rate Omega_p while the gas and stars
// orbit at Omega(r) = sqrt(M(r))/r, faster than the pattern inside the
// corotation radius and slower outside it. Gas overtaking the wave is
// compressed at its inner edge; the compression triggers the young bright
// stars that light the arm. Here the disc is drawn with the pattern a
// two-armed logarithmic spiral, theta = 2 ln r / tan(i) (i the pitch angle),
// the gas streaming through it at Omega(r) - Omega_p, brightened where it is
// compressed on entry, and the young-star light laid on the compressed edge.
// The pattern turns slowly; the bass drives the gas's flow through the wave,
// and the kick lights the young-star edge. It drifts and never repeats.

const TAU: f32 = 6.283185307179586;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(234.34, 435.345));
    let q2 = q + dot(q, q + 34.23);
    return fract(q2.x * q2.y);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let kick = exp(-6.0 * fract(u.beat));
    // the disc face-on, a little tilted for depth
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.0;
    p.y = p.y / 0.88;
    let r = length(p) + 1e-4;
    let th = atan2(p.y, p.x);
    let t = u.time;

    // background sky: a faint far field of other galaxies
    let bg = vnoise(p * 3.0 + vec2<f32>(t * 0.01, 0.0));
    var col = u.accents[0] * (0.03 * bg);

    // the two-armed pattern: phase of arm 0 is chi = 2 ln(r)/tan(i) - th
    let tani = 0.30; // pitch angle ~ 17 degrees
    let op = 0.16;   // pattern speed (rigid)
    let chi = 2.0 * log(r) / tani - th - op * t;
    // gas angular speed, a flat rotation curve: Omega = v/r, v ~ const
    let ogas = 0.55 / max(r, 0.15);
    // gas's phase relative to the wave: it streams through at ogas - op
    let stream = (ogas - op) * t;

    // arm profile: two arms, cos(2 * (chi/2)) = cos(chi); sharpen the crest
    let armraw = cos(chi);
    let arm = pow(max(armraw, 0.0), 2.0);
    // the compression edge: brightest just inside the crest (where gas enters)
    let edge = pow(max(cos(chi - 0.5), 0.0), 6.0);

    // disc light: an exponential disc, Sigma ~ exp(-r/rd)
    let disc = exp(-r / 0.75);
    // gas clumps advected with the streaming phase
    let advect = vnoise(vec2<f32>(chi * 3.0 + stream * 2.0, r * 8.0));
    let clumps = 0.4 + 0.6 * advect;

    // old disc stars: warm and smooth
    col = col + gradient(0.05) * (disc * 0.30 * clumps);
    // the arms: denser gas, brighter, tinted along the accents
    col = col + gradient(0.45 + 0.3 * arm) * (arm * disc * (0.5 + 0.4 * u.mid));
    // the young-star edge: hot, thin, on the compression side; the kick lights it
    col = col + u.accents[2] * (edge * disc * (0.35 + 0.85 * kick));

    // the bulge: a bright core, de Vaucouleurs-like exp(-r^(1/4))
    let bulge = exp(-pow(r * 6.0, 0.25));
    col = col + gradient(0.9) * (bulge * 0.55);

    // corotation ring: where ogas = op the gas and wave move together; a
    // faint ring marks it
    let rcoro = 0.55 / op;
    let coro = exp(-pow((r - rcoro / 6.0) * 6.0, 2.0));
    col = col + u.accents[1] * (coro * 0.05 * (0.5 + 0.5 * u.bass));

    // beyond the disc the light falls; vignette
    col = col * (1.0 - 0.5 * smoothstep(1.1, 1.9, r));
    // treble: faint star-forming knots flicker along the arms
    let knots = vnoise(vec2<f32>(chi * 8.0, r * 22.0 + t * 0.3));
    col = col + u.accents[1] * (pow(knots, 3.0) * arm * u.treb * 0.5);
    return vec4<f32>(col * u.fade, u.fade);
}
