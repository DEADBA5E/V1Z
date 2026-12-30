// native/chladni-squares: the Faraday instability's square pattern. Where the
// stripes are one standing wave, squares are two orthogonal standing waves of
// equal amplitude sounded together:
//     eta = A (cos(k x + p_x) + cos(k y + p_y)) cos(omega t),
// a checkerboard of crests and troughs that breathes at half the drive
// frequency. Faraday's squares are the fourfold neighbour of his stripes: the
// same subharmonic, one dimension more of symmetry.
//
// Drawn as the lit surface: the height field's normal is shaded like water,
// so the crest squares read as bright plateaus and the troughs as a dark
// grid. The two axes' phases drift apart on irrational ratios (the
// checkerboard slides without translating), the lattice turns slowly, and two
// scales of the lattice roll at incommensurate subharmonic rates so the field
// never passes through a flat moment — never a flash, never a repeat.
//
// The music: the bass drives the amplitude (deeper cells), the treble the
// wavenumber (finer cells), the kick jolts the roll, and the mids tilt the
// slow turn of the lattice.

const PI: f32 = 3.141592653589793;
const RELIEF: f32 = 0.8;

fn light(h: f32, s: vec2<f32>, glint: f32) -> vec3<f32> {
    let n = normalize(vec3<f32>(-s.x * RELIEF, -s.y * RELIEF, 1.0));
    let l = normalize(vec3<f32>(-0.55, -0.30, 0.78));
    let dif = max(dot(n, l), 0.0);
    let hv = normalize(l + vec3<f32>(0.0, 0.0, 1.0));
    let sp = pow(max(dot(n, hv), 0.0), 44.0);
    // the wave's own field: trough in the deep accent, the node in the mid
    // accent, the crest in the light accent — each accent on its own zone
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

    // the lattice turns slowly, riding the mids
    let th = u.time * (0.03 + 0.02 * u.mid);
    let ca = cos(th);
    let sa = sin(th);
    let p = vec2<f32>(ca * q.x - sa * q.y, sa * q.x + ca * q.y);

    // the wavenumber walks: finer as the treble lifts the drive pitch
    let k = 2.0 * PI * (2.9 + 1.1 * sin(u.time * 0.069 * 1.73205081) + 1.4 * u.treb);

    // the subharmonic roll; the two axes' phases drift apart on irrational
    // ratios so the checkerboard never repeats its stance
    let ws = 0.85;
    let px = u.time * 0.6180339887;
    let py = -u.time * 0.3819660113 + 1.7;
    let kick = exp(-6.0 * fract(u.beat));
    let amp = 0.46 + 0.4 * u.bass + 0.28 * kick;
    let c1 = cos(ws * u.time);
    let c2 = cos(1.6180339887 * ws * u.time + 0.5);

    // the checkerboard at k, and a second at 1.55 k: two scales of the same
    // fourfold lattice, rolling at incommensurate rates so the field never
    // passes through a flat moment
    let ax = k * p.x + px;
    let ay = k * p.y + py;
    let bx = 1.55 * k * p.x + px;
    let by = 1.55 * k * p.y + py;
    let h = amp * (0.35 * (cos(ax) + cos(ay)) * c1 + 0.25 * (cos(bx) + cos(by)) * c2);
    let s = vec2<f32>(
        amp * (-0.35 * sin(ax) * c1 - 0.3875 * sin(bx) * c2),
        amp * (-0.35 * sin(ay) * c1 - 0.3875 * sin(by) * c2),
    );

    return vec4<f32>(light(h, s, 0.6 + 0.5 * u.treb) * u.fade, u.fade);
}
