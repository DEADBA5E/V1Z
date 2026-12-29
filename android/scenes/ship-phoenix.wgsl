// native/ship-phoenix: the Phoenix fractal — a two-variable recurrence in the
// (p, q) plane: z_{n+1} = z_n² + p + q·z_{n-1}, the orbit of (0, 0). Flown
// around the set; the camera drifts on two irrational wobbles, so the flight
// never repeats and never visibly starts over.
//
// Unlike the one-variable maps, the Phoenix keeps a memory: each step pulls the
// previous value back through q, so the boundary is a lace of nested feathers
// rather than bulbs. Color is smooth escape time walked through the palette's
// accents; the bass lifts the interior, the mid bends the palette's phase, and
// a kick brightens on the beat.

const WIDTH: f32 = 2.4;
const STEPS: i32 = 120;
const CYCLE: f32 = 28.0;
const C0: vec2<f32> = vec2<f32>(-1.00, 0.0);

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

// Smooth escape time of (p, q) under the phoenix map; STEPS when bounded.
fn escape(p: f32, q: f32) -> f32 {
    var z: vec2<f32> = vec2<f32>(0.0, 0.0);
    var w: vec2<f32> = vec2<f32>(0.0, 0.0);
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let nz = mul(z, z) + vec2<f32>(p + q * w.x, q * w.y);
        w = z;
        z = nz;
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
        0.14 * sin(sqrt(2.0) * 0.10 * t + 0.5) + 0.07 * sin(sqrt(3.0) * 0.13 * t + 3.6),
        0.14 * sin(sqrt(5.0) * 0.12 * t + 2.0) + 0.07 * sin(sqrt(7.0) * 0.08 * t + 5.1),
    );
    let c = C0 + drift + p;
    let m = escape(c.x, c.y);
    var rgb = gradient(m / CYCLE + 0.5 * u.mid);
    if (m >= f32(STEPS)) {
        // the Phoenix's own body, faintly lit and lifted by the bass
        rgb = u.accents[0] * (0.10 + 0.18 * u.bass);
    }
    // the feather lace glows with the hot accent
    let rim = smoothstep(5.0, 26.0, m) * (1.0 - smoothstep(64.0, 120.0, m));
    rgb = rgb + u.accents[1] * (0.34 * rim * (0.3 + 0.7 * u.bass));
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
