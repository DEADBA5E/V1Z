// native/lissa-interference: a ripple tank of two detuned sources — wave
// superposition drawn as a lit water surface, with beat envelopes that sweep
// forever.
//
// Two pins in a pond, driven at omega and omega(1+delta): the field is
//     A(p) = sum cos(k r_i - omega_i t) / sqrt(r_i)
// the hyperbolic fringes of two-source interference, and because the sources
// are detuned, the fringes are never still: the beat between them sweeps the
// pattern through its nulls forever. The surface is rendered as water seen
// under a light: the height field A is differenced for a normal, the diffuse
// is the body of the water, the specular its glints. The separation of the
// pins breathes on a slow tide; the bass is the drive of the pins — through
// the break the pond calms — and the kick shimmers the crests. Phases are
// wrapped before the trig so the arithmetic holds at any hour.

const TAU: f32 = 6.283185307179586;
// The wavenumber: fourteen wavelengths across the width.
const K: f32 = 87.96459430051421;
// The drive frequencies, cycles a radian-second: detuned by six percent.
const W1: f32 = 7.853981633974483;
const W2: f32 = 8.325220524533952;

fn wrap(x: f32) -> f32 {
    let q = x * (1.0 / TAU);
    return TAU * (q - floor(q));
}

// The height of the water at p: two damped circular waves, detuned.
fn height(p: vec2<f32>, s: f32, t: f32, amp: f32, kw: f32) -> f32 {
    let r1 = length(p - vec2<f32>(-s, 0.0));
    let r2 = length(p - vec2<f32>(s, 0.0));
    let h1 = cos(wrap(kw * r1 - W1 * t)) / sqrt(r1 + 0.06);
    let h2 = cos(wrap(kw * r2 - W2 * t)) / sqrt(r2 + 0.06);
    return amp * 0.5 * (h1 + h2);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let kick = exp(-6.0 * fract(u.beat));
    // the pins' separation breathes on a slow tide
    let s = 0.16 + 0.10 * sin(TAU * u.time / 71.0);
    // the wavelength rides the mids a little
    let kw = K * (1.0 + 0.20 * (u.mid - 0.9));
    // the bass is the drive of the pins: through the break the pond calms
    let amp = 0.35 + 0.65 * clamp(u.bass * 0.8, 0.0, 1.0);
    let t = u.time;
    // the height and its slope, by central differences
    let h = 0.004;
    let hc = height(p, s, t, amp, kw);
    let hx = height(p + vec2<f32>(h, 0.0), s, t, amp, kw) - height(p - vec2<f32>(h, 0.0), s, t, amp, kw);
    let hy = height(p + vec2<f32>(0.0, h), s, t, amp, kw) - height(p - vec2<f32>(0.0, h), s, t, amp, kw);
    // a water surface under a light
    let n = normalize(vec3<f32>(-hx * 2.5, -hy * 2.5, 2.0 * h));
    let l = normalize(vec3<f32>(0.35, 0.45, 0.82));
    let hv = normalize(l + vec3<f32>(0.0, 0.0, 1.0));
    let diff = 0.5 + 0.5 * dot(n, l);
    let spec = pow(max(dot(n, hv), 0.0), 28.0) * (0.25 + 0.45 * u.treb);
    let crest = clamp(hc * 0.5 + 0.5, 0.0, 1.0);
    // the pins themselves, two points of light
    let pins = exp(-min(length(p - vec2<f32>(-s, 0.0)), length(p - vec2<f32>(s, 0.0))) / 0.008);
    var rgb = u.accents[0] * 0.06;
    rgb = rgb + u.accents[1] * (diff * (0.16 + 0.30 * crest));
    rgb = rgb + u.accents[2] * (spec + 0.18 * kick * smoothstep(0.6, 1.0, crest));
    rgb = rgb + u.accents[2] * (pins * (0.35 + 0.30 * kick));
    return vec4<f32>(rgb * u.fade, u.fade);
}
