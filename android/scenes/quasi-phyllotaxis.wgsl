// native/quasi-phyllotaxis: the sunflower — phyllotaxis, aperiodic order in
// a flower. Seeds on a Fermat spiral r_n = c sqrt(n), each one turned by the
// golden angle 2 pi / phi^2 (~137.5 degrees) from the last. Because the
// angle is the most irrational there is, the seeds never line up into a
// lattice: they fall into two families of spiral arms whose numbers are
// consecutive Fibonacci numbers, exactly the order you see in a sunflower's
// head.
//
// Each pixel searches the seeds around its radius (the spiral is ordered by
// radius, so only a window of indices can be nearest) and lights the closest:
// crisp seeds, real parastichy arms. The mid band nudges the divergence
// angle off the golden one — past a threshold the arm count jumps, the
// phyllotaxis transition — and the bass swells the seed size. The whole head
// turns on an irrational period, so it never ends and never starts over.

const TAU5: f32 = 6.283185307179586;
const PHI: f32 = 1.6180339887498949;
// The golden angle, 2 pi / phi^2.
const GOLDEN: f32 = 2.399963229728653;
// Seed growth scale, in units of the screen height.
const C: f32 = 0.06;
// The head's radius, in units of the screen height.
const RMAX: f32 = 1.0;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    let t = u.time;
    // the head turns forever on an irrational period
    let rot = TAU5 * t / 71.0;
    let cr = cos(rot);
    let sr = sin(rot);
    let q = vec2<f32>(cr * p.x - sr * p.y, sr * p.x + cr * p.y);
    let r = length(q);
    let th = atan2(q.y, q.x);
    // the divergence angle, nudged off the golden one by the mid band
    let delta = GOLDEN + 0.006 * (u.mid - 0.5);
    // the seed radius in world units, breathing with the bass
    let sig = (6.0 / u.resolution.y) * (1.0 + 0.30 * u.bass);

    // the window of seed indices that can be nearest to this radius (the
    // spiral is ordered by radius, so a strip of ~one seed spacing suffices)
    let s = r / C;
    let n0 = s * s;
    let kw = i32(clamp(4.4 * s + 6.0, 6.0, 140.0));
    var mind2 = 1e9;
    for (var m = -kw; m <= kw; m = m + 1) {
        let n = i32(floor(n0)) + m;
        if (n < 0) {
            continue;
        }
        let sn = sqrt(f32(n));
        let rn = C * sn;
        let dth = th - f32(n) * delta;
        let dthw = dth - TAU5 * round(dth / TAU5);  // wrap to [-pi, pi]
        let d2 = (r - rn) * (r - rn) + (rn * dthw) * (rn * dthw);
        mind2 = min(mind2, d2);
    }
    let seed = exp(-mind2 / (2.0 * sig * sig));
    // the head fades at its rim so the edge is soft, not a hard disc
    let rim = smoothstep(RMAX, RMAX * 0.82, r);

    // the seeds are warm and bright, the bed between them a dim tint
    var rgb = u.accents[0] * (0.015 + 0.06 * rim);
    rgb = rgb + u.accents[1] * (0.85 * seed * rim);
    // a slow color drift across the head
    rgb = rgb + gradient3(r / RMAX, t) * (0.10 * rim * (1.0 - seed));
    // a kick on the beat brightens the seeds
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.80 + 0.38 * kick) + u.accents[1] * (0.14 * kick * seed);
    // the treble makes the seed tips glitter
    rgb = rgb + u.accents[2] * (0.30 * u.treb * seed * rim);
    return vec4<f32>(rgb * u.fade, u.fade);
}

// A smooth color cycling through the three accents.
fn gradient3(x: f32, t: f32) -> vec3<f32> {
    let v = fract(x * 1.4 + t / 173.0) * 3.0;
    let i = u32(v);
    let f = v - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}
