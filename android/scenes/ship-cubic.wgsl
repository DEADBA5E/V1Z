// native/ship-cubic: the cubic multibrot — z_{n+1} = z_n³ + c — flown around
// its two-fold basin of attraction. The camera drifts on two irrational
// wobbles, so the flight never repeats and never visibly starts over.
//
// The cubic power gives two bulbs around a central cardioid, each dressed in
// a web of two-fold spirals; the set is tall, so the view is turned a quarter
// turn to lay its long axis across the frame. Color is smooth escape time walked through the
// palette's accents; the interior is filled with a soft gradient of the cool
// accent, the bass breathes the glow, and a kick brightens on the beat.

const WIDTH: f32 = 2.8;
const STEPS: i32 = 150;
const CYCLE: f32 = 42.0;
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

// Smooth escape time of c under z³ + c; STEPS when it stays bounded.
fn escape(c: vec2<f32>) -> f32 {
    var z: vec2<f32> = vec2<f32>(0.0, 0.0);
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        z = mul(mul(z, z), z) + c;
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
        0.15 * sin(sqrt(2.0) * 0.12 * t + 2.4) + 0.07 * sin(sqrt(3.0) * 0.10 * t + 0.3),
        0.15 * sin(sqrt(5.0) * 0.10 * t + 4.7) + 0.07 * sin(sqrt(7.0) * 0.08 * t + 2.2),
    );
    let c = C0 + vec2<f32>(-p.y, p.x) + drift;
    let m = escape(c);
    var rgb = gradient(m / CYCLE);
    if (m >= f32(STEPS)) {
        // the basin itself, filled with a soft cool-accent gradient that the
        // bass lifts out of the dark
        let shade = 0.05 + 0.10 * (0.5 + 0.5 * sin(3.0 * (c.x + c.y * 0.7) + 1.0));
        rgb = u.accents[0] * (shade + 0.22 * u.bass);
    }
    // the spirals' edges glow, fed by the bass
    let rim = smoothstep(6.0, 44.0, m) * (1.0 - smoothstep(96.0, 150.0, m));
    rgb = rgb + u.accents[2] * (0.32 * rim * (0.25 + 0.75 * u.bass));
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
