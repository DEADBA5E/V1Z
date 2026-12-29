// native/ship-burning-cubic: the third-order Burning Ship — z_{n+1} =
// (|Re z_n| + i|Im z_n|)³ + c. Flown around its deck; the camera drifts on two
// irrational wobbles, so the flight never repeats and never visibly starts over.
//
// The ship's fold applied to the cube: the real and imaginary parts are folded
// positive before cubing, so the cubic multibrot's two bulbs turn into a
// ship's deck of masted towers. Color is smooth escape time walked through
// the palette's accents; the bass deepens the glow, the mid shifts the palette's
// phase, and a kick brightens on the beat.

const WIDTH: f32 = 2.8;
const STEPS: i32 = 150;
const CYCLE: f32 = 38.0;
const C0: vec2<f32> = vec2<f32>(-0.20, 0.20);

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

// Smooth escape time of c under the folded cubic; STEPS when bounded.
fn escape(c: vec2<f32>) -> f32 {
    var z: vec2<f32> = vec2<f32>(0.0, 0.0);
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let q = vec2<f32>(abs(z.x), abs(z.y));
        z = mul(mul(q, q), q) + c;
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
        0.12 * sin(sqrt(2.0) * 0.13 * t + 3.9) + 0.06 * sin(sqrt(3.0) * 0.08 * t + 1.5),
        0.12 * sin(sqrt(5.0) * 0.11 * t + 5.3) + 0.06 * sin(sqrt(7.0) * 0.09 * t + 2.9),
    );
    let c = C0 + drift + p;
    let m = escape(c);
    var rgb = gradient(m / CYCLE + 0.5 * u.mid);
    if (m >= f32(STEPS)) {
        // the deck, dark, tinted by the cool accent and lifted by the bass
        rgb = u.accents[0] * (0.12 + 0.20 * u.bass);
    }
    // the masted towers' edges glow, fed by the bass
    let rim = smoothstep(6.0, 38.0, m) * (1.0 - smoothstep(90.0, 150.0, m));
    rgb = rgb + u.accents[2] * (0.34 * rim * (0.25 + 0.75 * u.bass));
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
