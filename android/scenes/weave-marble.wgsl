// native/weave-marble: paper marbling — the combed bath — colored through
// the three accent colors.
//
// Marbling (ebru, suminagashi) is ink floated on size, raked into parallel
// lines, then combed across the rake: the ink lines are dragged by the
// comb's teeth and fold into the scallops of a "getgel" pattern. The map
// is exact: a comb tooth at x_k drags the ink it touches by a delta that
// falls off with distance (Stokes drag on the bath), so a line drawn at
// y arrives at y' = y + sum_k G(x - x_k; y). Combing the combed bath —
// rake, comb, rake again — is the nonpareil: the lines fold into waves,
// the waves into eyes.
//
// Here the bath is stirred forever: the comb's phase runs without end, the
// bass is how hard the comb is pulled, and the kick is a drop of ink
// spreading at the bath's heart. The three accents are the three inks.

const TAU: f32 = 6.283185307179586;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    return mix(u.accents[i % 3u], u.accents[(i + 1u) % 3u], smoothstep(0.0, 1.0, f));
}

// One pass of the comb: teeth every K along x drag the ink in y, the drag
// falling off with distance from each tooth. Returns the displaced y.
fn comb(p: vec2<f32>, k_teeth: f32, phase: f32, drag: f32) -> vec2<f32> {
    let tx = p.x * k_teeth + phase;
    let tooth = floor(tx);
    // two nearest teeth suffice: the falloff is a gaussian, the rest is air
    var dy = 0.0;
    for (var m = 0; m <= 1; m = m + 1) {
        let c = (tooth + f32(m)) / k_teeth;
        let d = (p.x - c) * k_teeth;
        dy = dy + drag * exp(-9.0 * d * d);
    }
    return vec2<f32>(p.x, p.y + dy * sin(TAU * fract(tx) + p.y * 3.0));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let t = u.time;
    let bass = u.bass;
    let kick = exp(-6.0 * fract(u.beat));

    // the bath turns slowly in its tray, never repeating
    let rot = 0.0061 * t;
    let cr = cos(rot);
    let sr = sin(rot);
    p = vec2<f32>(cr * p.x - sr * p.y, sr * p.x + cr * p.y);
    p = p * 2.6;

    // rake, comb, rake: three passes, the comb's pull the bass's
    let drag = 0.28 * (0.4 + 0.6 * bass) * (1.0 + 0.4 * kick);
    var q = p;
    q = comb(q, 9.0, 0.021 * t, drag);          // the comb across the rake
    q = comb(q.yx, 14.0, 0.017 * t, drag * 0.5).yx; // a finer comb across the first
    // the drop of ink the kick spreads at the heart
    let r0 = length(p);
    q = q + 0.10 * kick * (p / max(r0, 1e-4)) * exp(-6.0 * r0);

    // the ink lines: what colour the bath has at the combed position —
    // three inks raked in turn, the lines a fingernail wide
    let lines = 26.0;
    let ph = fract(q.y * lines + 0.013 * t);
    let hue = gradient(ph * 0.999 + 0.010 * t);
    // the line itself is soft: the ink bleeds a little into its neighbour
    let band = 0.55 + 0.45 * sin(TAU * ph);
    // ink density varies with the combing: where lines bunch, the ink is
    // dark; where they spread, the bath shows through
    let bunch = clamp(abs(sin(3.0 * q.x + 1.7 * q.y)), 0.0, 1.0);
    var rgb = hue * (0.24 + 0.62 * band) * (0.55 + 0.45 * bunch);
    // the bath between the inks, barely lit
    rgb = rgb + u.accents[2] * 0.03;
    // the drop the kick spreads, hot at its rim
    let rim = exp(-30.0 * abs(r0 - 0.30 * (1.0 - kick)));
    rgb = rgb + u.accents[1] * (rim * 0.20 * kick);
    rgb = rgb * (0.82 + 0.26 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
