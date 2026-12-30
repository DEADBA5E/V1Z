// native/phase-henon: the Henon strange attractor and its basin, colored
// through the three accent colors.
//
// x' = 1 - a x^2 + y, y' = b x, with a = 1.4, b = 0.3: the simplest strange
// attractor, two folded bands of fractal width, and around it the basin of
// the points that fall onto it against those that escape to infinity. The
// picture is the plane colored by the escape: fast escape one accent, slow
// escape another, the never-escaping the attractor's dark body, and inside it
// the folds burn through as bands. The camera sits on the attractor and rocks
// with the song; the kick tightens the fold, the treble lifts the glow.
//
// The attractor is a folded curve: run a pixel's start a few steps and the
// orbit either blows up (color by when) or comes back to the bands, where the
// number of folds it has crossed counts the hue.

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;
const STEPS: i32 = 64;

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

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // the plane of the map, centred on the attractor, rocking with the song
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    p = p * 2.9 + vec2<f32>(0.0, 0.05);
    let rock = 0.2 * sin(0.09 * u.time) + 0.12 * sin(0.031 * u.time);
    p = mul(p - vec2<f32>(0.1, 0.2), vec2<f32>(cos(rock), sin(rock))) + vec2<f32>(0.1, 0.2);

    // the kick tightens the fold: a breathes with the bass about its 1.4
    let a = 1.4 + 0.05 * u.bass * sin(2.1 * u.time);
    let b = 0.3;

    // run the map; color by the escape, and by the folds it has crossed
    var q = p;
    var folds = 0.0;
    var esc = f32(STEPS);
    var l2 = 0.0;
    for (var n = 0; n < STEPS; n = n + 1) {
        let nq = vec2<f32>(1.0 - a * q.x * q.x + q.y, b * q.x);
        // a fold: the orbit crossed the attractor's waist
        if (nq.x * q.x < 0.0) {
            folds = folds + 1.0;
        }
        q = nq;
        if (dot(q, q) > 64.0) {
            esc = f32(n);
            l2 = dot(q, q);
            break;
        }
    }

    var rgb: vec3<f32>;
    if (esc < f32(STEPS)) {
        // the basin's outer field: the direction the point flew out sweeps
        // the hue round the frame, the smooth escape time rings it, and the
        // glow fades with distance so the rim is the brightest
        let dir = atan2(q.y, q.x);
        let sm = esc + 1.0 - log2(log2(max(l2, 64.0)));
        let t = dir / TAU + 0.11 * sm;
        rgb = gradient(t);
        rgb = rgb * (0.3 + 0.7 * smoothstep(1.5, 22.0, sm));
    } else {
        // the attractor's body: dark, the folds burning through as bands
        let band = abs(sin(folds * 2.4 + q.x * 9.0));
        rgb = mix(u.accents[0] * 0.14, gradient(folds * 0.31 + 0.5), 0.35 + 0.5 * band);
        // the fixed point's neighbourhood, the heart of the fold, glows
        let heart = exp(-6.0 * length(q - vec2<f32>(0.6314, 0.1894)));
        rgb = rgb + u.accents[2] * (0.5 * heart);
    }

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.7 + 0.5 * kick) + u.accents[1] * (0.13 * kick);
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.05 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
