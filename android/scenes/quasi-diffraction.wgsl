// native/quasi-diffraction: the electron diffraction of a decagonal
// quasicrystal, the photograph that cost Shechtman a Nobel and a career's
// worth of being told it could not be — sharp Bragg spots in ten-fold
// symmetry, exactly what a crystal is forbidden to have.
//
// The reciprocal lattice of a decagonal quasicrystal is a decagram: spots on
// rings whose radii stand in powers of tau = (1+sqrt5)/2, ten spots to a
// ring, the rings alternating their ten-fold orientation by half a step.
// That tau-scaling is the same self-similarity the real space has, one
// inflation deep. Here the rings are drawn at radii r0 * tau^(n/2), the
// bright and faint spots uneven the way a real film is uneven, all on a
// phosphor-dark field.
//
// The sample turns slowly on an irrational period; the bass breathes the
// lattice (the rings swell, the way heat or phason strain shifts the peaks),
// and the treble sharpens the spots. It never ends and never starts over.

const TAU5: f32 = 6.283185307179586;
const PHI: f32 = 1.6180339887498949;  // tau
const SQPHI: f32 = 1.272019649514069;  // sqrt(tau)
// Base radius of the first ring, in units of the screen height.
const R0: f32 = 0.085;
// Rings.
const RINGS: i32 = 9;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    let t = u.time;
    // the sample turns slowly, never quite coming back
    let rot = TAU5 * t / 97.0;
    // the lattice breathes on the bass, and a slow radial tide on the mid
    let breath = 1.0 + 0.05 * u.bass + 0.03 * u.mid;
    let r0 = R0 * breath;
    // pixel in the sample's rotating frame
    let r = length(p);
    let a = atan2(p.y, p.x) - rot;
    // spot radius in world units: fat bright spots, sharpened by the treble
    let sig = (9.0 / u.resolution.y) * (1.5 - 0.8 * u.treb);

    var acc = 0.0;
    var col = vec3<f32>(0.0);
    // the direct beam, a bright disc at the centre
    let beam = exp(-(r * r) / (2.0 * sig * sig));
    col = col + u.accents[1] * (0.9 * beam);

    for (var n = 0; n < RINGS; n = n + 1) {
        let rn = r0 * pow(PHI, f32(n) * 0.5);
        // rings alternate their ten-fold orientation by half a step
        let delta = f32(n % 2) * TAU5 / 20.0;
        // the nearest of the ten spots on this ring
        let m = round((a - delta) * 10.0 / TAU5);
        let sa = m * TAU5 / 10.0 + delta;
        let dth = (a - sa) * rn;  // arc length, small angle
        let dr = r - rn;
        let d2 = dth * dth + dr * dr;
        // uneven weights, the inner rings the brighter
        let wgt = (0.5 + 0.5 * (0.5 + 0.5 * sin(f32(n) * 2.71 + m * 1.31)))
            / (1.0 + 0.10 * f32(n));
        let g = wgt * exp(-d2 / (2.0 * sig * sig));
        acc = acc + g;
        // color by ring: inner rings the hot accent, outer rings the cool
        let f = clamp(f32(n) / f32(RINGS), 0.0, 1.0);
        let sc = mix(u.accents[1], u.accents[0], smoothstep(0.0, 1.0, f));
        col = col + sc * (1.3 * g);
    }
    // the film: a faint diffuse halo, the spots burning through
    var rgb = u.accents[0] * (0.02 + 0.30 * exp(-r * r / 0.08));
    rgb = rgb + col;
    rgb = rgb + u.accents[2] * (0.10 * acc);
    // a kick on the beat brightens the beam
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.82 + 0.34 * kick) + u.accents[1] * (0.12 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
