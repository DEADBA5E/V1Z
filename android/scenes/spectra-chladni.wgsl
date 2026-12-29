// native/spectra-chladni: a thin circular plate (a Chladni plate) driven by
// the music. The three bands excite three of the plate's real normal modes,
// and the sand gathers where the plate stands still — the nodal lines of the
// standing wave — so the picture is the plate's actual mode shape, morphing as
// bass, mid and treble rise and fall.
//
// A circular plate's normal modes are Bessel standing waves: the displacement
// at radius r and angle t is J_n(k r) cos(n t), where k is a zero of J_n' for
// a free edge. The three modes here are
//   bass  (n=3, k=4.2012): six petals (the first free-edge mode of J_3')
//   mid   (n=0, k=10.1735): three concentric rings (the third of J_0')
//   treb  (n=1, k=8.5363): two lobes and a ring (the third of J_1')
// Their sum is a real mode superposition: its zero set is the sand. The phases
// of the diametral modes drift on irrational ratios so the pattern never
// repeats, and a kick shakes the fine mode with a fast transient.

const TAU: f32 = 6.283185307179586;
const R: f32 = 0.46; // the plate's radius (the screen's half-width is 0.5)
const K3: f32 = 4.2012; // n=3, first zero of J_3'
const K0: f32 = 10.1735; // n=0, third zero of J_0' (J_1)
const K1: f32 = 8.5363; // n=1, third zero of J_1'

// Bessel J_0 and J_1 (Abramowitz & Stegun 9.4.1-9.4.3), accurate to ~1e-8.
fn j0(x: f32) -> f32 {
    if (x < 8.0) {
        let y = x * x;
        let a1 = 57568490574.0 + y * (-13362590354.0 + y * (651619640.7 + y * (-11214424.18 + y * (77392.33017 + y * (-184.9052456)))));
        let a2 = 57568490411.0 + y * (1029532985.0 + y * (9494680.718 + y * (59272.64853 + y * (267.8532712 + y))));
        return a1 / a2;
    }
    let z = 8.0 / x;
    let y = z * z;
    let xx = x - 0.785398164;
    let a1 = 1.0 + y * (-0.1098628627e-2 + y * (0.2734510407e-4 + y * (-0.2073370639e-5 + y * 0.2093887211e-6)));
    let a2 = -0.1562499995e-1 + y * (0.1430488765e-3 + y * (-0.6911147651e-5 + y * (0.7621095161e-6 + y * (-0.934945152e-7))));
    return sqrt(0.636619772 / x) * (cos(xx) * a1 - z * sin(xx) * a2);
}

fn j1(x: f32) -> f32 {
    if (x < 8.0) {
        let y = x * x;
        let a1 = x * (72362614232.0 + y * (-7895059235.0 + y * (242396853.1 + y * (-2972611.439 + y * (15704.48260 + y * (-30.16036606))))));
        let a2 = 144725228442.0 + y * (2300535178.0 + y * (18583304.74 + y * (99447.43394 + y * (376.9991397 + y))));
        return a1 / a2;
    }
    let z = 8.0 / x;
    let y = z * z;
    let xx = x - 2.356194491;
    let a1 = 1.0 + y * (0.183105e-2 + y * (-0.3516396496e-4 + y * (0.2457520174e-5 + y * (-0.240337019e-6))));
    let a2 = 0.04687499995 + y * (-0.2002690873e-3 + y * (0.8449199096e-5 + y * (-0.88228987e-6 + y * 0.105787412e-6)));
    return sqrt(0.636619772 / x) * (cos(xx) * a1 - z * sin(xx) * a2);
}

// J_2 and J_3 by the recurrence J_{n+1} = (2n/x) J_n - J_{n-1}.
fn j2(x: f32) -> f32 {
    if (x < 1e-4) {
        return 0.0;
    }
    return 2.0 / x * j1(x) - j0(x);
}

fn j3(x: f32) -> f32 {
    if (x < 1e-4) {
        return 0.0;
    }
    return 4.0 / x * j2(x) - j1(x);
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

// The plate's displacement, with the band weights and diametral phases.
fn height(p: vec2<f32>, wb: f32, wm: f32, wt: f32, phib: f32, phit: f32) -> f32 {
    let r = length(p);
    let th = atan2(p.y, p.x);
    let rr = r / R;
    if (rr > 1.0) {
        return 0.0;
    }
    return wb * j3(K3 * rr) * cos(3.0 * th + phib)
        + wm * j0(K0 * rr)
        + wt * j1(K1 * rr) * cos(th + phit);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let r = length(p);
    let th = atan2(p.y, p.x);

    // the bands, with a floor so the plate always shows a pattern in silence
    let wb = 0.5 + 1.1 * u.bass;
    let wm = 0.3 + 1.0 * u.mid;
    let wt = 0.15 + 0.9 * u.treb;
    // the diametral phases drift on irrational ratios: the pattern never repeats
    let phib = u.time * 0.131;
    let phit = u.time * 0.097 + 1.7;
    let kick = exp(-6.0 * fract(u.beat));

    let h = height(p, wb, wm, wt, phib, phit);
    // distance to the nodal line: |h| over the slope, so the band is a fixed
    // width however steep or gentle the plate is there
    let e = 1.0 / max(u.resolution.x, 1.0);
    let gx = height(p + vec2<f32>(e, 0.0), wb, wm, wt, phib, phit) - height(p - vec2<f32>(e, 0.0), wb, wm, wt, phib, phit);
    let gy = height(p + vec2<f32>(0.0, e), wb, wm, wt, phib, phit) - height(p - vec2<f32>(0.0, e), wb, wm, wt, phib, phit);
    let slope = max(length(vec2<f32>(gx, gy)) / (2.0 * e), 1e-3);
    let d = abs(h) / slope;
    // the sand band, a few pixels wide, held to at least two pixels
    let wpx = 2.0 / max(u.resolution.x, 1.0);
    let line = 1.0 - smoothstep(0.6 * wpx, 6.0 * wpx, d);

    // the plate: dark, tinted by the cool accent; a rim light at its edge
    let in_plate = 1.0 - smoothstep(0.90, 1.0, r / R);
    let edge = smoothstep(1.02, 0.90, r / R) - smoothstep(0.55, 0.90, r / R);

    // the plate shows its height a little, then the sand glows on the nodes
    var rgb = u.accents[0] * (0.07 + 0.10 * in_plate) + u.accents[0] * (0.05 * h);
    let sand = gradient(0.5 + th / TAU + 0.05 * h);
    rgb = mix(rgb, sand * (0.7 + 0.7 * line), line * in_plate);
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.10 * kick * line);
    // rim light and a faint treble sparkle on the sand
    rgb = rgb + u.accents[2] * (edge * 0.16 + 0.06 * u.treb * line);
    return vec4<f32>(rgb * u.fade, u.fade);
}
