// native/ship-tricorn: the Tricorn (the Mandelbar) — z_{n+1} = conj(z_n)² + c —
// flown around its three arms. The camera drifts on two irrational wobbles, so
// the flight never repeats and never visibly starts over.
//
// Conjugating before the square flips the imaginary axis of z² each step, which
// turns the Mandelbrot's cardioid into three arms spaced 120 degrees. Color is
// smooth escape time walked through the palette's accents; the mid shifts the
// palette's phase, the bass lifts the interior, and a kick brightens on the beat.

const WIDTH: f32 = 3.4;
const STEPS: i32 = 150;
const CYCLE: f32 = 36.0;
const C0: vec2<f32> = vec2<f32>(0.0, 0.0);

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

// Smooth escape time of c under the tricorn map; STEPS when it stays bounded.
fn escape(c: vec2<f32>) -> f32 {
    var z: vec2<f32> = vec2<f32>(0.0, 0.0);
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let q = vec2<f32>(z.x, -z.y);
        z = mul(q, q) + c;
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
        0.16 * sin(sqrt(2.0) * 0.11 * t + 0.7) + 0.08 * sin(sqrt(3.0) * 0.08 * t + 5.2),
        0.16 * sin(sqrt(5.0) * 0.13 * t + 3.1) + 0.08 * sin(sqrt(7.0) * 0.09 * t + 1.9),
    );
    let c = C0 + drift + p;
    let m = escape(c);
    // the mid shifts the palette's phase, walking the colors with the music
    var rgb = gradient(m / CYCLE + 0.6 * u.mid);
    if (m >= f32(STEPS)) {
        // the interior, faintly lit by the cool accent and lifted by the bass
        rgb = u.accents[0] * (0.10 + 0.16 * u.bass);
    }
    // the three arms' boundaries glow with the hot accent
    let rim = smoothstep(5.0, 34.0, m) * (1.0 - smoothstep(80.0, 150.0, m));
    rgb = rgb + u.accents[1] * (0.30 * rim);
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
