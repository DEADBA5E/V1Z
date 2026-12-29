// native/astro-remnant: a supernova remnant, colored through the three
// accent colors.
//
// After the star blows, its ejecta drive a blast wave into the interstellar
// medium. In the Sedov–Taylor phase the shock's radius grows as t^(2/5) —
// the explosion's energy is fixed, and the shock slows as it sweeps up more
// gas. The shocked gas is a thin shell just behind the blast wave (in the
// strong-shock limit the whole swept-up mass is in a shell ~ 1/12 of the
// radius thick), and the contact surface between ejecta and swept-up gas is
// Rayleigh–Taylor unstable: the dense shell fingers into the low-density
// bubble behind the shock, the fingers you see in Cassiopeia A. Here the
// shell is drawn at R(t) = R0 (t/t0)^(2/5), its edge a sharp shock front,
// its thickness the 1/12 shell, its rim broken into RT fingers by noise
// stretched azimuthally (the fingers point outward). The kick sends a
// pressure wave through the shell (the remnant brightens and the fingers
// grow a touch); the treble shimmers the hot gas; the mids stir the fingers.
// It never repeats: the shell's growth and the finger noise drift apart.

const TAU: f32 = 6.283185307179586;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(234.34, 435.345));
    let q2 = q + dot(q, q + 34.23);
    return fract(q2.x * q2.y);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    for (var i = 0; i < 4; i = i + 1) {
        v = v + a * vnoise(q);
        q = q * 2.13 + vec2<f32>(9.1, 4.7);
        a = a * 0.5;
    }
    return v;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let kick = exp(-6.0 * fract(u.beat));
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.6;
    let r = length(p) + 1e-4;
    let th = atan2(p.y, p.x);
    let t = u.time;

    // the Sedov–Taylor radius: R ~ t^(2/5), slow; loop it gently so the
    // remnant is always mid-life. The bass feeds the blast: a low surge in
    // the shock's radius, felt as the whole shell breathing.
    let phase = fract(t * 0.011); // one long growth cycle, then a new one
    let R = 0.5 + 1.3 * pow(phase, 0.4) + 0.07 * u.bass * sin(0.5 * t);
    // shell thickness ~ R/12
    let thick = R / 12.0;

    // background: the interstellar medium — faint warm dust, a few stars
    var col = u.accents[0] * 0.025;
    let sg = in.uv * vec2<f32>(70.0, 45.0);
    let sh = hash21(floor(sg));
    let sd = length(fract(sg) - 0.5);
    col = col + gradient(sh * 2.5) * (step(0.95, sh) * smoothstep(0.1, 0.0, sd) *
          (0.4 + 0.4 * sin(t * (1.0 + 3.0 * sh) + sh * 30.0)));

    // Rayleigh–Taylor fingers: noise in the angle, stretched outward; the
    // fingers' length grows with the shell's age and with the kick. The
    // mids stir the fingers, shifting them around the shell.
    let fingern = fbm(vec2<f32>(th * 5.0 + 2.0 * u.mid * sin(0.27 * t),
                                R * 3.0 - t * 0.05 + 2.0 * u.mid * cos(0.19 * t)));
    let fingerlen = thick * (2.0 + 2.5 * fingern + 1.2 * kick);
    // distance from the shock front, positive inward
    let dfront = R - r;
    // the shell: bright at the shock front, fading inward through the shell
    let shellprof = smoothstep(-0.03, 0.03, dfront) *
                    exp(-max(dfront, 0.0) / thick);
    // the fingers: the shell's inner edge is ragged, by the finger noise
    let fingermask = smoothstep(fingerlen, 0.0, max(dfront, 0.0));
    let shell = shellprof * (0.4 + 0.6 * fingermask);

    // the hot bubble inside: faint, hot-colored, stirred by the mids
    let bubble = smoothstep(R - thick, R * 0.2, r) * 0.12;
    let stir = 0.7 + 0.5 * u.mid * sin(th * 2.0 + t * 0.4);

    // colors: the shock front hot (the hot accent), cooling through the
    // shell toward the cool accent
    let cool = clamp(dfront / max(thick * 2.5, 0.05), 0.0, 1.0);
    var shellcol = gradient(0.85 - cool * 0.7);
    // the kick: a pressure wave — the whole shell brightens and the front
    // flashes hot
    shellcol = shellcol * (0.8 + 0.6 * kick);
    col = col + shellcol * shell * (0.75 + 0.45 * u.treb * fingern);
    col = col + u.accents[1] * (bubble * stir);

    // the shock front itself: a thin hot rim
    let rim = exp(-pow(dfront / (thick * 0.18), 2.0));
    col = col + u.accents[2] * (rim * (0.35 + 0.5 * kick));

    // the star's corpse at the center: a neutron star's dim point
    col = col + u.accents[2] * exp(-r * r * 500.0) * 0.9;

    col = col * (0.88 + 0.2 * kick + 0.14 * u.bass);
    return vec4<f32>(col * u.fade, u.fade);
}
