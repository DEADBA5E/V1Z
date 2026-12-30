// native/phase-lyapunov: the Lyapunov fractal of the logistic map under the
// pattern abaab, colored through the three accent colors.
//
// The logistic map x' = r x (1 - x) is driven by two growth rates a and b,
// alternated in the repeating word abaab. Each point (a, b) of the square
// [2, 4]^2 is a dynamical system; its Lyapunov exponent — the mean rate two
// near starts pull apart — is negative where the word is stable and positive
// where it is chaotic. Coloring the square by that exponent gives Mario
// Markus's "swallow": stable tongues in one accent, chaos in another, and on
// their boundary the shape of a bird in flight, endlessly repeated.
//
// The camera drifts through the square on irrational ratios, forever, and the
// kick heats the chaotic sea; the pattern's own period (5) is the pulse the
// bands count by.

const STEPS: i32 = 36;
const WARM: i32 = 6;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The Lyapunov exponent of the logistic map under abaab at (a, b), after a
// short warm-up; the word's five steps take r from a and b in turn.
fn lyapunov(a: f32, b: f32) -> f32 {
    var x = 0.5;
    let ab = array<f32, 5>(a, b, a, a, b);
    for (var n = 0; n < WARM; n = n + 1) {
        let r = ab[n % 5];
        x = r * x * (1.0 - x);
    }
    var lam = 0.0;
    for (var n = 0; n < STEPS; n = n + 1) {
        let r = ab[n % 5];
        x = r * x * (1.0 - x);
        let d = abs(r * (1.0 - 2.0 * x));
        lam = lam + log(max(d, 1e-9));
    }
    return lam / f32(STEPS);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // the (a, b) square [2, 4]^2, drifted and slowly zoomed forever
    let z = 1.0 + 0.4 / (1.0 + 0.03 * u.time);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    p = p * (2.1 * z);
    p = p + vec2<f32>(3.0 + 0.35 * sin(0.011 * u.time), 3.0 + 0.3 * sin(0.008 * u.time + 2.0));

    let lam = lyapunov(p.x, p.y);

    // stable (negative exponent) one way, chaotic the other, the boundary the
    // hottest: the swallow lives on the zero level
    var rgb: vec3<f32>;
    if (lam < 0.0) {
        rgb = u.accents[0] * (0.25 + 0.55 * (1.0 - exp(2.6 * lam)));
        rgb = mix(rgb, u.accents[2], 0.35 * (1.0 - exp(8.0 * lam)));
    } else {
        rgb = u.accents[1] * (0.3 + 0.7 * (1.0 - exp(-1.8 * lam)));
        rgb = mix(rgb, u.accents[2], 0.3 * (1.0 - exp(-6.0 * lam)));
    }
    // the zero level: the swallows' rims, bright
    let rim = exp(-14.0 * abs(lam));
    rgb = rgb + u.accents[2] * (0.4 * rim);

    // a kick on the beat heats the chaotic sea
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.68 + 0.52 * kick) + u.accents[1] * (0.12 * kick);
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.05 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
