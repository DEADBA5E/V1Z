// native/lissa-spiro: a hypotrochoid — the spirograph's wheel rolling inside
// its ring — as a crisp pen line of light.
//
// A wheel of radius r rolling inside a ring of radius R = m*r carries a pen at
// distance q*r from its hub; the trace is
//     z(theta) = (m-1) e^{i theta} + q e^{-i (m-1) theta}
// (a two-term Fourier series, frequencies 1 and -(m-1)). At q = 1 the pen sits
// on the wheel's rim and the curve closes in cusps: m = 3 the deltoid, m = 4
// the astroid; q inside and out are the curtate and prolate trochoids of the
// toy. m steps through 3 4 5 6 7 9, dissolving one distance field into the
// next between holds; the pen depth q breathes with the mids and shoves
// outward on the kick, so the cusps bloom with the music. Both phasors are
// stepped by complex multiplies: no trig in the loop, exact in f32 however
// long it runs.

const TAU: f32 = 6.283185307179586;
const SEG: i32 = 128;
const SEGF: i32 = 80;
// The lobe counts, in the order they are visited.
const RM: array<f32, 6> = array<f32, 6>(3.0, 4.0, 5.0, 6.0, 7.0, 9.0);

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

// Distance from p to the segment ab.
fn segd(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-9), 0.0, 1.0);
    return length(p - a - ab * t);
}

// Distance to the trochoid for one lobe count m and pen depth q, and the
// wheel angle at the nearest point (for its color).
fn field(m: f32, q: f32, p: vec2<f32>, n: i32) -> vec2<f32> {
    let dth = TAU / f32(n);
    // normalized so the curve's outer radius is 0.40 whatever m and q
    let k = 0.40 / (m - 1.0 + q);
    var c1 = vec2<f32>(k * (m - 1.0), 0.0);
    let s1 = vec2<f32>(cos(dth), sin(dth));
    var c2 = vec2<f32>(k * q, 0.0);
    let s2 = vec2<f32>(cos((m - 1.0) * dth), -sin((m - 1.0) * dth));
    var prev = c1 + c2;
    var best = 1e9;
    var bestth = 0.0;
    var th = 0.0;
    for (var i = 0; i < n; i = i + 1) {
        c1 = mul(c1, s1);
        c2 = mul(c2, s2);
        let cur = c1 + c2;
        let dd = segd(p, prev, cur);
        if (dd < best) {
            best = dd;
            bestth = th + 0.5 * dth;
        }
        prev = cur;
        th = th + dth;
    }
    return vec2<f32>(best, bestth);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // a slow turn of the whole figure
    let rot = TAU * fract(u.time / 83.0);
    p = mul(p, vec2<f32>(cos(-rot), sin(-rot)));
    let kick = exp(-6.0 * fract(u.beat));
    // the pen depth: breathing on a slow tide, riding the mids, shoved out on
    // the kick
    let q = clamp(
        1.0 + 0.4 * sin(TAU * u.time / 41.0) + 0.30 * (u.mid - 0.9) + 0.25 * kick,
        0.25,
        1.8,
    );
    // which lobe count, and how far through its hold (dissolve at its end)
    let win = u.time / 13.0;
    let idx = i32(floor(win)) % 6;
    let s = smoothstep(10.0, 13.0, fract(win) * 13.0);
    var d: f32;
    var th: f32;
    if (s <= 0.0) {
        let f0 = field(RM[idx], q, p, SEG);
        d = f0.x;
        th = f0.y;
    } else if (s >= 1.0) {
        let j = (idx + 1) % 6;
        let f1 = field(RM[j], q, p, SEG);
        d = f1.x;
        th = f1.y;
    } else {
        let j = (idx + 1) % 6;
        let f0 = field(RM[idx], q, p, SEGF);
        let f1 = field(RM[j], q, p, SEGF);
        d = mix(f0.x, f1.x, s);
        th = mix(f0.y, f1.y, s);
    }
    // the pen line: a thin hot core that swells on the kick, over a tight halo
    let wd = 0.0016 * (1.0 + 0.5 * kick);
    let core = 1.0 - smoothstep(wd * 0.5, wd, d);
    let halo = exp(-d / 0.008);
    var rgb = u.accents[0] * 0.05;
    rgb = rgb + u.accents[2] * (core * (0.9 + 0.4 * kick));
    rgb = rgb + gradient(th / TAU + u.time / 47.0) * (halo * 0.45);
    // the treble adds a faint sparkle to the halo
    rgb = rgb + u.accents[2] * (0.05 * u.treb * halo);
    return vec4<f32>(rgb * u.fade, u.fade);
}
