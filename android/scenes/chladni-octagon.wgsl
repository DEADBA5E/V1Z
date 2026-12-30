// native/chladni-octagon: the Faraday instability's eightfold quasi-pattern.
// When a fluid is shaken with two incommensurate drive frequencies it can
// settle into a pattern of eightfold rotational symmetry that is not periodic
// in any direction — a quasicrystal of the surface (the eightfold one first
// seen by Edwards and Fauve, 1994). The field is a sum of four standing
// waves at 45-degree bearings,
//     eta = sum_j cos(k e_j . x + phi_j),  e_j at 0, 45, 90, 135 degrees,
// whose wavevector components hold both k and k/sqrt(2): the two length
// scales are incommensurate, so the pattern never exactly repeats.
//
// Drawn as the lit surface: crests hot, troughs cool, the eightfold stars of
// the quasi-lattice catching the light. Its motion is the phason drift — the
// four phases run at incommensurate rates, so the pattern flows and reshapes
// forever without ever coming back, and without the breathing of a single
// standing wave.
//
// The music: the bass drives the amplitude, the treble the wavenumber
// (finer lattice), the kick jolts the drift.

const PI: f32 = 3.141592653589793;
const RELIEF: f32 = 0.8;
const C: f32 = 0.7071067811865476;

fn light(h: f32, s: vec2<f32>, glint: f32) -> vec3<f32> {
    let n = normalize(vec3<f32>(-s.x * RELIEF, -s.y * RELIEF, 1.0));
    let l = normalize(vec3<f32>(-0.55, -0.30, 0.78));
    let dif = max(dot(n, l), 0.0);
    let hv = normalize(l + vec3<f32>(0.0, 0.0, 1.0));
    let sp = pow(max(dot(n, hv), 0.0), 44.0);
    // the wave's own field: trough in the deep accent, the node in the mid
    // accent, the crest in the light accent — each accent on its own zone, no
    // muddy averages
    // the ramp reaches the pure accents at |h| = 0.5, so a wave of moderate
    // height still shows all three accents, not a band of averages
    let t = clamp(h, -1.0, 1.0);
    var c: vec3<f32>;
    if (t < 0.0) {
        c = mix(u.accents[0], u.accents[1], smoothstep(-0.5, 0.0, t));
    } else {
        c = mix(u.accents[1], u.accents[2], smoothstep(0.0, 0.5, t));
    }
    // the key light shades the surface: bright toward it, dark away
    c = c * (0.34 + 0.72 * dif);
    // specular glints ride the crests in the light's own color
    c = c + u.accents[2] * (sp * 0.8 * glint);
    return c;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let q = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // the wavenumber walks: finer as the treble lifts the drive pitch
    let k = 2.0 * PI * (2.7 + 1.0 * sin(u.time * 0.071 * 1.29099445) + 1.2 * u.treb);

    // the phason drift: four phases at incommensurate rates, so the
    // quasi-pattern reshapes forever and never repeats
    let v = 0.12 * u.time;
    let ph0 = v;
    let ph1 = v * 1.7320508076;
    let ph2 = v * 2.2360679775;
    let ph3 = v * 2.6457513111;

    let kick = exp(-6.0 * fract(u.beat));
    let amp = 0.5 + 0.4 * u.bass + 0.25 * kick;

    let d0 = k * q.x + ph0;
    let d1 = k * C * (q.x + q.y) + ph1;
    let d2 = k * q.y + ph2;
    let d3 = k * C * (q.y - q.x) + ph3;

    let h = amp * (cos(d0) + cos(d1) + cos(d2) + cos(d3)) / 4.0;
    // dimensionless slope: grad eta / k, so the relief reads the same at
    // every wavenumber the walk reaches
    let sx = -(sin(d0) + C * sin(d1) - C * sin(d3)) / 4.0;
    let sy = -(C * sin(d1) + sin(d2) + C * sin(d3)) / 4.0;
    let s = amp * vec2<f32>(sx, sy);

    return vec4<f32>(light(h, s, 0.6 + 0.5 * u.treb) * u.fade, u.fade);
}
