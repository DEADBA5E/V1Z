// native/lissa-fourier: the Fourier series of a square wave, drawn as a
// distance field to its partial sums — the Gibbs phenomenon played by the
// treble.
//
// S_N(x) = (4/pi) sum sin((2k+1)x)/(2k+1): the square wave rebuilt from odd
// harmonics. With one term it is a pure sine; each added harmonic squares the
// edges and grows the ringing horns the Gibbs phenomenon leaves at a jump.
// Here the treble sets N — the hats sharpen the edge — and the kick pushes in
// extra harmonics the way a struck string is rich at its attack. The curve is
// drawn as the distance field |y - S_N(x)| / sqrt(1 + S_N'(x)^2): the
// derivative comes free from the same recurrence (its real part), so the steep
// fronts read as clean verticals and the ringing is resolved, not aliased.
// One complex step per harmonic: no trig in the loop. The wave scrolls on a
// slow tide; two faint echoes at lower N trail it, the way a sound's body
// trails its attack.

const TAU: f32 = 6.283185307179586;
// The most harmonics the treble can ask for.
const NMAX: i32 = 24;
const AMP: f32 = 0.20;
// Harmonics across the width: one and a half periods of the fundamental.
const XW: f32 = 1.5;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

fn wrap(x: f32) -> f32 {
    let q = x * (1.0 / TAU);
    return TAU * (q - floor(q));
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

// The partial sum S_N(x) and its derivative, by recurrence: the pair
// (cos,sin)((2k+1)x) steps by e^{2ix}. Returns (S, S').
fn square(x: f32, n: i32) -> vec2<f32> {
    var c = vec2<f32>(cos(x), sin(x));
    let s = vec2<f32>(cos(2.0 * x), sin(2.0 * x));
    var sum = 0.0;
    var dsum = 0.0;
    for (var k = 0; k < NMAX; k = k + 1) {
        if (k >= n) {
            break;
        }
        let h = f32(2 * k + 1);
        sum = sum + c.y / h;
        dsum = dsum + c.x;
        c = mul(c, s);
    }
    return vec2<f32>(1.2732395447351628 * sum, 1.2732395447351628 * dsum);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let kick = exp(-6.0 * fract(u.beat));
    // the wave scrolls on a slow tide; wrapped so the trig holds at any hour
    let x = wrap(TAU * (p.x * XW - u.time / 23.0));
    // the treble sets the harmonic count; the kick adds a transient richness
    let nt = clamp(u.treb * 18.0 + 3.0 * (0.5 + 0.5 * sin(TAU * u.time / 47.0)) + 6.0 * kick, 1.0, f32(NMAX));
    let sd = square(x, i32(nt + 0.5));
    let g = AMP * sd.x;
    // first-order distance to the graph y = g(x)
    let slope = AMP * sd.y * TAU * XW;
    let dist = abs(p.y - g) / sqrt(1.0 + slope * slope);
    // two faint echoes at a third and a ninth of the harmonics
    let e1 = square(x, max(i32(nt / 3.0), 1));
    let e2 = square(x, max(i32(nt / 9.0), 1));
    let d1 = abs(p.y - AMP * e1.x) / sqrt(1.0 + (AMP * e1.y * TAU * XW) * (AMP * e1.y * TAU * XW));
    let d2 = abs(p.y - AMP * e2.x) / sqrt(1.0 + (AMP * e2.y * TAU * XW) * (AMP * e2.y * TAU * XW));
    let col = gradient(p.x * 0.5 + u.time / 59.0);
    let wd = 0.0018 * (1.0 + 0.4 * kick);
    let core = 1.0 - smoothstep(wd * 0.5, wd, dist);
    let halo = exp(-dist / 0.018);
    let halo1 = exp(-d1 / 0.012);
    let halo2 = exp(-d2 / 0.010);
    var rgb = u.accents[0] * 0.05;
    rgb = rgb + col * (core * (0.9 + 0.3 * kick) + halo * 0.35);
    rgb = rgb + u.accents[1] * (halo1 * 0.10) + u.accents[0] * (halo2 * 0.08);
    // the treble adds a faint sparkle to the ringing
    rgb = rgb + u.accents[2] * (0.06 * u.treb * halo);
    return vec4<f32>(rgb * u.fade, u.fade);
}
