// native/ship-quartic: the quartic multibrot — z_{n+1} = z_n⁴ + c — flown around
// its three bulbs. The camera drifts on two irrational wobbles, so the flight
// never repeats and never visibly starts over.
//
// A quartic power gives three large bulbs around a small central body, each
// bulb's neck wrapped in three-fold spirals. Color is smooth escape time walked
// through the palette with a banded (sawtooth) map instead of the soft one, so
// the quartic reads as crisp rings of the accents; the mid thickens the bands,
// the bass lifts the interior, and a kick brightens on the beat.

const WIDTH: f32 = 2.4;
const STEPS: i32 = 150;
const CYCLE: f32 = 30.0;
const C0: vec2<f32> = vec2<f32>(-0.24, 0.0);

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

// Smooth escape time of c under z⁴ + c; STEPS when it stays bounded.
fn escape(c: vec2<f32>) -> f32 {
    var z: vec2<f32> = vec2<f32>(0.0, 0.0);
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let z2 = mul(z, z);
        z = mul(z2, z2) + c;
        let m = dot(z, z);
        if (m > 65536.0) {
            return f32(n) + 1.0 - log2(log2(m));
        }
    }
    return f32(STEPS);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect) * WIDTH;
    let drift = vec2<f32>(
        0.12 * sin(sqrt(2.0) * 0.14 * t + 3.0) + 0.06 * sin(sqrt(3.0) * 0.11 * t + 1.1),
        0.12 * sin(sqrt(5.0) * 0.09 * t + 0.2) + 0.06 * sin(sqrt(7.0) * 0.12 * t + 5.6),
    );
    let c = C0 + drift + p;
    let m = escape(c);
    // a banded map: crisp rings, their width breathing with the mid
    let band = fract(m / CYCLE + 0.5 * u.mid);
    let ring = 0.5 + 0.5 * cos(band * 6.2831853);
    var rgb = gradient(m / CYCLE) * (0.35 + 0.65 * ring);
    if (m >= f32(STEPS)) {
        // the interior, faintly lit and lifted by the bass
        rgb = u.accents[0] * (0.10 + 0.20 * u.bass);
    }
    // the bulb necks glow with the hot accent
    let rim = smoothstep(5.0, 30.0, m) * (1.0 - smoothstep(70.0, 150.0, m));
    rgb = rgb + u.accents[1] * (0.28 * rim);
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
