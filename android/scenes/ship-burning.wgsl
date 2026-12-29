// native/ship-burning: the Burning Ship — z_{n+1} = (|Re z_n| + i|Im z_n|)² + c —
// flown along its mast-laced boundary. The camera drifts on two irrational
// wobbles, so the flight never repeats and never visibly starts over.
//
// The ship's map folds the real and imaginary parts positive before the square,
// so the Mandelbrot's cardioid and bulbs turn into the ship's deck and the tall
// masts along the negative real axis. Color is smooth escape time walked through
// the palette's three accents; the bass widens the glow and a kick on the beat
// brightens the hull.

const WIDTH: f32 = 2.7;
const STEPS: i32 = 150;
const CYCLE: f32 = 40.0;
const C0: vec2<f32> = vec2<f32>(-0.90, -0.30);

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

// Smooth escape time of c under the ship's map; STEPS when it stays bounded.
fn escape(c: vec2<f32>) -> f32 {
    var z: vec2<f32> = vec2<f32>(0.0, 0.0);
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let q = vec2<f32>(abs(z.x), abs(z.y));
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
        0.14 * sin(sqrt(2.0) * 0.13 * t + 1.3) + 0.07 * sin(sqrt(3.0) * 0.09 * t + 4.1),
        0.11 * sin(sqrt(5.0) * 0.11 * t + 2.6) + 0.06 * sin(sqrt(7.0) * 0.07 * t + 0.4),
    );
    let c = C0 + drift + p;
    let m = escape(c);
    var rgb = gradient(m / CYCLE);
    if (m >= f32(STEPS)) {
        // the ship's interior, dark, tinted by the cool accent
        rgb = u.accents[0] * 0.14;
    }
    // the rim of the set glows more as the bass rises
    let rim = smoothstep(6.0, 40.0, m) * (1.0 - smoothstep(90.0, 150.0, m));
    rgb = rgb + u.accents[1] * (0.35 * rim * (0.3 + 0.7 * u.bass));
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
