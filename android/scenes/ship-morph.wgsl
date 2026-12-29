// native/ship-morph: the fractional multibrot — z_{n+1} = z_n^d + c, where the
// power d rides a quasi-periodic path between 2 and 5 that never repeats. The
// camera also drifts on two irrational wobbles, so the whole flight never
// repeats and never visibly starts over.
//
// The complex power is the principal branch: z^d = |z|^d (cos dθ, sin dθ). As d
// sweeps through the non-integers the set folds continuously from the
// Mandelbrot's cardioid, through the cubic and quartic multibrots, and on — a
// real morph of the boundary, not a camera move. Color is smooth escape time
// walked through the palette's accents; the bass thickens the escape bands, the
// mid shifts their phase, and a kick brightens on the beat.

const WIDTH: f32 = 3.4;
const STEPS: i32 = 40;
const CYCLE: f32 = 16.0;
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

// The principal-branch complex power z^d, kept off the origin.
fn cpow(z: vec2<f32>, d: f32) -> vec2<f32> {
    let r2 = max(dot(z, z), 1e-16);
    let r = sqrt(r2);
    let th = atan2(z.y, z.x);
    let rp = pow(r, d);
    return rp * vec2<f32>(cos(d * th), sin(d * th));
}

// Smooth escape time of c under z^d + c; STEPS when it stays bounded.
fn escape(c: vec2<f32>, d: f32) -> f32 {
    // start at c, the first step from zero: atan2(0, 0) is not a number on
    // some GPUs (Metal), and it blanks the frame
    var z: vec2<f32> = c;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        if (n > 0) {
            z = cpow(z, d) + c;
        }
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
    // the power itself: the product of two incommensurate sines rides [2, 5]
    // without ever coming back to the same value
    let d = 3.5 + 1.5 * sin(sqrt(2.0) * 0.053 * t) * sin(sqrt(3.0) * 0.041 * t);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect) * WIDTH;
    let drift = vec2<f32>(
        0.13 * sin(sqrt(5.0) * 0.09 * t + 1.9) + 0.06 * sin(sqrt(7.0) * 0.12 * t + 0.8),
        0.13 * sin(sqrt(2.0) * 0.11 * t + 4.3) + 0.06 * sin(sqrt(3.0) * 0.07 * t + 2.7),
    );
    let c = C0 + drift + p;
    let m = escape(c, d);
    var rgb = gradient(m / CYCLE + 0.5 * u.mid);
    if (m >= f32(STEPS)) {
        // the basin of the critical point, dark and lifted by the bass
        rgb = u.accents[0] * (0.08 + 0.20 * u.bass);
    }
    // the escape bands thicken with the bass
    let band = 0.5 + 0.5 * cos(fract(m / CYCLE) * 6.2831853);
    rgb = mix(rgb, rgb * (0.6 + 0.8 * band), 0.5 * u.bass);
    // the boundary glows with the hot accent
    let rim = smoothstep(4.0, 20.0, m) * (1.0 - smoothstep(26.0, 40.0, m));
    rgb = rgb + u.accents[1] * (0.32 * rim);
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
