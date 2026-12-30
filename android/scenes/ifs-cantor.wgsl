// native/ifs-cantor: Cantor dust along a line, drifting forever, colored
// through the three accent colors.
//
// The middle-third Cantor set is the numbers in [0,1] with no digit 1 in
// base 3. A point x falls into the gap removed at level i exactly when its
// i-th base-3 digit is 1, so the level of the gap is read by folding x
// (multiply by 3, look at the integer part, drop it) until a 1 appears. The
// dust itself is the bright limit where no 1 ever appears; the gaps shade by
// their generation, so the frame is a self-similar staircase of brightness
// along a glowing thread. It drifts on irrational ratios and never repeats.

const LEVELS: i32 = 26;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The generation of the gap holding x (0 = the middle third, LEVELS = dust),
// folded with a smooth measure of how deep within the gap x sits.
fn cantor(x: f32) -> f32 {
    var t = fract(x);
    for (var i = 0; i < LEVELS; i = i + 1) {
        let d = floor(t * 3.0);
        if (d == 1.0) {
            let f = fract(t * 3.0);
            return f32(i) + 0.5 - abs(f - 0.5);
        }
        t = t * 3.0 - select(0.0, 2.0, d >= 2.0);
    }
    return f32(LEVELS);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let kick = exp(-6.0 * fract(u.beat));
    let t = u.time;
    // the dust runs along a horizontal line, drifting on irrational ratios,
    // swayed by the mids
    let px = (in.uv.x - 0.5) * aspect;
    let py = (in.uv.y - 0.5) + 0.16 * u.mid * sin(t * 0.43);
    let drift = t * 0.071 + 0.05 * u.bass * sin(t * 0.31);
    let x = fract(px * 1.1 + drift);

    let lvl = cantor(x);
    // the finest gaps (below a couple of pixels) fade into the dust's glow
    let pxw = 1.0 / u.resolution.x;
    let finest = 24.0 + log(pxw) / log(3.0);
    let fade = smoothstep(finest - 1.5, finest, lvl);
    // every gap generation takes an accent color; the dust is brightest
    let base = mix(0.22, 1.0, smoothstep(0.0, f32(LEVELS), lvl));
    let bright = mix(base, 1.0, fade);

    // the band of dust: the bass opens it wide
    let band = exp(-py * py * (4.0 + 22.0 * u.bass));
    let glow = 0.55 + 0.45 * u.bass;
    // dust glows in the accent walk (the mids turn the walk)
    var rgb = u.accents[0] * 0.06;
    rgb = rgb + gradient(lvl / 7.0 + t * 0.02 + 0.6 * u.mid) * (bright * band * glow);
    // the treble shimmers the thread
    rgb = rgb + u.accents[2] * (0.28 * bright * band * u.treb);
    // a kick on the beat brightens the whole thread
    rgb = rgb * (0.78 + 0.40 * kick) + u.accents[1] * (0.15 * kick * band);
    return vec4<f32>(rgb * u.fade, u.fade);
}
