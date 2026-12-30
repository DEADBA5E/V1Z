// native/klein-steiner: Steiner's porism — a ring of twelve pearls rolling
// between two circles, the whole figure seen through a circle inversion so
// the bounding circles sit eccentric, like a bearing of jewels — colored
// through the three accent colors.
//
// In the annulus between concentric circles of radii R and 1, with
// sin(pi/12) = (1-R)/(1+R), twelve equal circles each kiss both walls and
// both neighbours. Steiner's porism says the ring rolls: turn the pearls
// and they stay tangent, which is the motion here, the inner rings
// counter-rolling self-similarly (the same construction nested in the
// inner circle, twice). The picture is drawn through an inversion in a
// circle outside the annulus, so the concentric world appears eccentric —
// the classical porism figure.
//
// The roll rides on a 41-second turn with the beat swaying it; the kick
// lights the pearls' rims; the mids drift the colors round the ring; the
// treble sparkles.

const TAU: f32 = 6.283185307179586;
const NP: f32 = 12.0;
const RIN: f32 = 0.5887907065;  // inner wall: (1-sin(pi/12))/(1+sin(pi/12))
const PR: f32 = 0.2056046468;   // a pearl's radius
const OB: f32 = 0.7943953532;   // the pearls' orbit radius
// the inversion circle: centre on the real axis, radius 1
const IC: vec2<f32> = vec2<f32>(1.38, 0.0);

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

// Distance fields of one concentric level (walls at radii w0*RIN and w0,
// pearls on orbit w0*OB), folded to one sector; also the pearl's index.
fn level(w: vec2<f32>, w0: f32, roll: f32) -> vec4<f32> {
    let rr = length(w);
    let a = atan2(w.y, w.x) - roll;
    let sect = TAU / NP;
    let kidx = floor(a / sect + 0.5);
    let af = (fract(a / sect + 0.5) - 0.5) * sect;
    let wf = vec2<f32>(rr * cos(af), rr * sin(af));
    let dpearl = length(wf - vec2<f32>(w0 * OB, 0.0)) - w0 * PR;
    let din = rr - w0 * RIN;
    let dout = w0 - rr;
    return vec4<f32>(dpearl, din, dout, fract(kidx / NP));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.5, 2.5 / aspect);
    let px = 2.5 / min(u.resolution.x, u.resolution.y);
    // through the inversion: the concentric world w behind the pixel
    let dz = p - IC;
    let w = IC + dz / dot(dz, dz);
    let conf = 1.0 / dot(dz, dz); // |dw/dz|: one pixel is this many w-units
    let wpx = px * conf;

    // the roll: slow, beat-swayed; inner rings counter-roll
    let roll = TAU * u.time / 41.0 + 0.06 * sin(TAU * u.beat / 4.0);
    // three nested levels of the porism
    var rgb = u.accents[0] * 0.06;
    var rimsum = 0.0;
    var w0 = 1.0;
    var sgn = 1.0;
    for (var lev = 0; lev < 3; lev = lev + 1) {
        let lv = level(w, w0, sgn * roll);
        // pearls, alternating accents round the ring
        let body = 1.0 - smoothstep(-wpx, wpx, lv.x);
        let rim = exp(-2.2 * abs(lv.x) / max(wpx, 1e-12));
        let sizefade = clamp(w0 * PR / (2.5 * wpx), 0.0, 1.0);
        let pc = gradient(lv.w * 2.0 + f32(lev) * 0.37 + u.mid * 0.1);
        rgb = mix(rgb, pc * (0.35 + 0.45 * rim), body * sizefade);
        rimsum = rimsum + rim * sizefade;
        // the walls of this level
        let wall = min(abs(lv.y), abs(lv.z));
        let wallglow = exp(-2.0 * wall / max(wpx, 1e-12));
        rgb = rgb + u.accents[2] * (0.28 * wallglow) * clamp(w0 / (3.0 * wpx), 0.0, 1.0);
        w0 = w0 * RIN;
        sgn = -sgn;
    }
    // the heart of the spiral of rings
    let heart = exp(-length(w) * 18.0);
    rgb = rgb + u.accents[1] * (0.4 * heart);
    // the field between: a faint turning shimmer
    let shim = 0.5 + 0.5 * sin(atan2(w.y, w.x) * NP + roll * NP);
    rgb = rgb + u.accents[0] * (0.05 * shim);

    // a kick on the beat lights the rims and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.22 * kick * clamp(rimsum, 0.0, 1.0));
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
