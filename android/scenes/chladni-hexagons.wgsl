// native/chladni-hexagons: the Faraday instability's hexagons. Three standing
// waves whose wavevectors close a triangle (k1 + k2 + k3 = 0), sounded
// together:
//     eta = A (cos k1.x + cos k2.x + cos k3.x) cos(omega t),
// the subharmonic roll on a triangular lattice. The three-wave resonance is
// exactly why hexagons win in Faraday's tank: the crests rise to +3 while the
// troughs only fall to -3/2, so up and down are not symmetric — the crests
// form a triangular dot lattice and the troughs a connected honeycomb, the
// pattern of convection cells and of Chladni's own hexagon figures.
//
// Drawn as the lit surface: crests read as bright dots, troughs as the dark
// honeycomb between them. The triad turns slowly, the wavenumber walks on
// irrational ratios, and two scales of the lattice roll at incommensurate
// subharmonic rates so the field never passes through a flat moment — never
// a flash, never a repeat.
//
// The music: the bass drives the amplitude, the treble the wavenumber
// (finer cells), the kick jolts the roll, the mids tilt the turn.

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

// The triad's field and its dimensionless slope at p: three plane waves at
// 120 degrees, centred and scaled so the dot crest is +1 and the honeycomb
// trough is -1.
fn triad(p: vec2<f32>, k: f32) -> vec3<f32> {
    let c = 0.8660254037844386;
    let a = k * p.x;
    let b = k * (-0.5 * p.x + c * p.y);
    let d = k * (-0.5 * p.x - c * p.y);
    let h = (cos(a) + cos(b) + cos(d) - 0.75) / 2.25;
    let sa = sin(a);
    let sb = sin(b);
    let sd = sin(d);
    let sx = -(sa - 0.5 * sb - 0.5 * sd) / 2.25;
    let sy = -(c * sb - c * sd) / 2.25;
    return vec3<f32>(h, sx, sy);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let q = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // the triad turns slowly, riding the mids
    let th = u.time * (0.035 + 0.02 * u.mid);
    let ca = cos(th);
    let sa = sin(th);
    let p = vec2<f32>(ca * q.x - sa * q.y, sa * q.x + ca * q.y);

    // the wavenumber walks: finer as the treble lifts the drive pitch
    let k = 2.0 * PI * (3.0 + 1.0 * sin(u.time * 0.083 * 1.15470054) + 1.3 * u.treb);

    // the subharmonic roll; two scales of the triad roll at incommensurate
    // rates so the field never passes through a flat moment
    let ws = 0.82;
    let kick = exp(-6.0 * fract(u.beat));
    let amp = 0.46 + 0.38 * u.bass + 0.26 * kick;
    let c1 = cos(ws * u.time);
    let c2 = cos(1.6180339887 * ws * u.time + 0.5);

    let t1 = triad(p, k);
    let t2 = triad(p + vec2<f32>(0.37, 0.23) / k, 1.55 * k);
    let h = amp * (0.7 * t1.x * c1 + 0.5 * t2.x * c2);
    let s = amp * (0.7 * t1.yz * c1 + 0.5 * 1.55 * t2.yz * c2);

    return vec4<f32>(light(h, s, 0.6 + 0.5 * u.treb) * u.fade, u.fade);
}
