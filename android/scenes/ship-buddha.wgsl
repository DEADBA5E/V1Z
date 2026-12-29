// native/ship-buddha: a Buddhabrot-like density of the Mandelbrot — the same
// orbit the escape-time scenes band, here read as a continuous density instead
// of discrete bands. The camera drifts over the field on two irrational wobbles,
// so the flight never repeats and never visibly starts over.
//
// The true Buddhabrot plots, for every escaping c, the points its orbit visits,
// which a single fragment cannot scatter. So each pixel keeps the dwell of its
// own orbit near the set: the smooth escape count, mapped monotonically (never
// cycled). Points whose orbit lingers on the boundary glow brightest, the
// interior glows as one solid body, and the far field falls to dark — the
// Antibuddhabrot's silhouette. The bass lifts the glow, the mid bends its
// color, and a kick on the beat makes it breathe.

const WIDTH: f32 = 3.4;
const STEPS: i32 = 150;
const C0: vec2<f32> = vec2<f32>(0.0, 0.0);

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// Smooth escape time of c under z² + c; STEPS when it stays bounded.
fn escape(c: vec2<f32>) -> f32 {
    var z: vec2<f32> = vec2<f32>(0.0, 0.0);
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        z = mul(z, z) + c;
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
        0.12 * sin(sqrt(2.0) * 0.09 * t + 1.0) + 0.06 * sin(sqrt(3.0) * 0.11 * t + 3.3),
        0.12 * sin(sqrt(5.0) * 0.10 * t + 4.0) + 0.06 * sin(sqrt(7.0) * 0.08 * t + 0.6),
    );
    let c = C0 + drift + p;
    let m = escape(c);
    // the density: near the boundary the orbit lingers, so the glow runs high;
    // far out it escapes at once and fades to dark; the interior is fully lit
    let g = select(smoothstep(-3.0, 30.0, m), 1.0, m >= f32(STEPS));
    // a faint floor so the frame is never an empty hole, tinted by the cool accent
    var rgb = u.accents[0] * (0.04 + 0.05 * u.bass);
    // the glow walks the accents cool -> mid -> hot as the density rises, never cycling
    let tint = mix(u.accents[0], u.accents[1], smoothstep(0.0, 0.55, g));
    rgb = rgb + mix(tint, u.accents[2], smoothstep(0.45, 1.0, g)) * (0.12 + 0.95 * g) * (0.55 + 0.55 * u.bass);
    // the interior body is solid but not flat: the bass breathes through it
    rgb = rgb + u.accents[2] * (0.25 * g * u.bass);
    // a kick on the beat makes the cloud breathe brighter
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.82 + 0.35 * kick) + u.accents[1] * (0.10 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.06 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
