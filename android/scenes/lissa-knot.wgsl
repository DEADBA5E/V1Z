// native/lissa-knot: a Lissajous figure as a glowing distance field, drifting
// forever through the small-integer ratios, never repeating.
//
// The figure is x = sin(a*phi + delta), y = sin(b*phi): two plain oscillators,
// one per axis, the picture of their ratio a:b. It steps through
// (1,2) (3,2) (3,4) (5,4) (5,6) (7,6), dissolving one distance field into the
// next between holds so the drift is a tide and not a cut, while the phase
// delta turns on a period incommensurate with everything else: no figure is
// quite seen twice. The curve is sampled as segments, each sample stepped by a
// complex multiply (no trig in the loop); the kick is felt in the tube, not
// flashed: it swells and brightens on the beat.

const TAU: f32 = 6.283185307179586;
// Samples along the figure in a hold, and along each of the two figures while
// one dissolves into the next.
const SEG: i32 = 112;
const SEGF: i32 = 80;
const SCALE: f32 = 0.40;
// The ratio pairs, in the order they are visited.
const RA: array<f32, 6> = array<f32, 6>(1.0, 3.0, 3.0, 5.0, 5.0, 7.0);
const RB: array<f32, 6> = array<f32, 6>(2.0, 2.0, 4.0, 4.0, 6.0, 6.0);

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

// Distance to the figure for one ratio pair, and the phase at the nearest
// point (for its color). The two oscillators are carried as complex
// recurrences: exact in f32 however long it runs, and cheap.
fn field(a: f32, b: f32, delta: f32, p: vec2<f32>, n: i32) -> vec2<f32> {
    let dphi = TAU / f32(n);
    var cx = vec2<f32>(cos(delta), sin(delta));
    let sx = vec2<f32>(cos(a * dphi), sin(a * dphi));
    var cy = vec2<f32>(1.0, 0.0);
    let sy = vec2<f32>(cos(b * dphi), sin(b * dphi));
    var prev = vec2<f32>(SCALE * cx.y, SCALE * cy.y);
    var best = 1e9;
    var bestphi = 0.0;
    var phi = 0.0;
    for (var i = 0; i < n; i = i + 1) {
        cx = mul(cx, sx);
        cy = mul(cy, sy);
        let cur = vec2<f32>(SCALE * cx.y, SCALE * cy.y);
        let dd = segd(p, prev, cur);
        if (dd < best) {
            best = dd;
            bestphi = phi + 0.5 * dphi;
        }
        prev = cur;
        phi = phi + dphi;
    }
    return vec2<f32>(best, bestphi);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // a slow turn of the whole figure
    let rot = TAU * fract(u.time / 83.0);
    p = mul(p, vec2<f32>(cos(-rot), sin(-rot)));
    // which ratio pair, and how far through its hold (dissolve at its end)
    let win = u.time / 11.0;
    let idx = i32(floor(win)) % 6;
    let s = smoothstep(8.5, 11.0, fract(win) * 11.0);
    // the phase between the two oscillators, always drifting
    let delta = TAU * fract(u.time / 37.0);
    var d: f32;
    var phi: f32;
    if (s <= 0.0) {
        let f0 = field(RA[idx], RB[idx], delta, p, SEG);
        d = f0.x;
        phi = f0.y;
    } else if (s >= 1.0) {
        let j = (idx + 1) % 6;
        let f1 = field(RA[j], RB[j], delta, p, SEG);
        d = f1.x;
        phi = f1.y;
    } else {
        let j = (idx + 1) % 6;
        let f0 = field(RA[idx], RB[idx], delta, p, SEGF);
        let f1 = field(RA[j], RB[j], delta, p, SEGF);
        d = mix(f0.x, f1.x, s);
        phi = mix(f0.y, f1.y, s);
    }
    let kick = exp(-6.0 * fract(u.beat));
    // the tube: a bright core that swells on the kick, over a soft halo
    let wd = 0.0028 * (1.0 + 0.6 * kick);
    let core = 1.0 - smoothstep(wd * 0.45, wd, d);
    let halo = exp(-d / 0.018);
    let col = gradient(phi / TAU + u.time / 63.0);
    var rgb = u.accents[0] * 0.06;
    rgb = rgb + col * (core * (0.85 + 0.5 * kick) * 0.9 + halo * 0.30);
    // the treble adds a faint sparkle to the halo
    rgb = rgb + u.accents[2] * (0.06 * u.treb * halo);
    return vec4<f32>(rgb * u.fade, u.fade);
}
