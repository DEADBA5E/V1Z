// native/ship-julia: a Julia set of the Burning Ship — z_{n+1} = (|Re z_n| +
// i|Im z_n|)² + c for a fixed c inside the ship. The whole picture is one orbit
// of the ship's map: the filled ship Julia body, dark, ringed by escape bands.
// The camera drifts over the Julia plane on two irrational wobbles, so the
// flight never repeats and never visibly starts over.
//
// Where the ship-in-the-c-plane shows one point per c, this fixes c and draws
// every starting z: the same fold, seen as a filled, jagged body with the ship's
// square corners. Color is smooth escape time walked through the palette's
// accents; the bass lifts the body, the mid bends the palette's phase, and a
// kick brightens on the beat.

const WIDTH: f32 = 3.2;
const STEPS: i32 = 150;
const CYCLE: f32 = 36.0;
// c inside the ship's hull: its Julia set is one connected, filled body.
const C: vec2<f32> = vec2<f32>(-0.50, -0.50);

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

// Smooth escape time of the starting point z under the ship's map; STEPS when
// it stays bounded (the filled Julia body).
fn escape(z0: vec2<f32>) -> f32 {
    var z: vec2<f32> = z0;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let q = vec2<f32>(abs(z.x), abs(z.y));
        z = mul(q, q) + C;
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
        0.14 * sin(sqrt(2.0) * 0.10 * t + 1.6) + 0.07 * sin(sqrt(3.0) * 0.12 * t + 4.4),
        0.14 * sin(sqrt(5.0) * 0.11 * t + 3.0) + 0.07 * sin(sqrt(7.0) * 0.09 * t + 0.2),
    );
    let z0 = drift + p;
    let m = escape(z0);
    var rgb = gradient(m / CYCLE + 0.5 * u.mid);
    if (m >= f32(STEPS)) {
        // the filled Julia body, dark, tinted by the cool accent and lifted by
        // the bass
        rgb = u.accents[0] * (0.10 + 0.20 * u.bass);
    }
    // the body's jagged rim glows with the hot accent
    let rim = smoothstep(5.0, 32.0, m) * (1.0 - smoothstep(80.0, 150.0, m));
    rgb = rgb + u.accents[1] * (0.32 * rim);
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
