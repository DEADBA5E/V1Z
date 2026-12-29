// native/lissa-talbot: the Talbot carpet — near-field diffraction's
// self-imaging — drawn as a scroll through the revivals of a Ronchi grating.
//
// A Ronchi grating (a 50% square wave) is a sum of odd harmonics,
// t(x) = 1/2 + (2/pi) [cos Gx - cos(3Gx)/3 + cos(5Gx)/5 - ...], and Fresnel
// propagation gives the m-th order the phase e^(-i m^2 phi), phi = pi z / z_T:
//     psi(x, phi) = 1/2 + (2/pi) sum_odd_m (-1)^((m-1)/2)/m cos(m G x) e^(-i m^2 phi)
// At phi = 0 the orders rephase and the grating is reborn (the Talbot image);
// at phi = pi/2 it is reborn shifted; between, at p/q of the way, the field
// breaks into q interleaved ghosts — the fractional revivals. The carpet of
// |psi|^2 against phi is one of the most beautiful pictures in optics, and it
// is drawn here as the vertical coordinate scrolls phi forever: the pattern
// is 2 pi-periodic in phi, so the scroll never ends and never starts over.
// The bass breathes the propagation plane, the treble sharpens the lace.

const TAU: f32 = 6.283185307179586;
// The grating: twelve slits across the width.
const G: f32 = 75.39822368615504;
// Odd harmonics 1..17: nine terms.
const TERMS: i32 = 9;
// m^2 for the nine odd m, as floats.
const M2: array<f32, 9> = array<f32, 9>(1.0, 9.0, 25.0, 49.0, 81.0, 121.0, 169.0, 225.0, 289.0);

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

fn wrap(x: f32) -> f32 {
    let q = x * (1.0 / TAU);
    return TAU * (q - floor(q));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // the propagation plane: a scroll through the revivals, the bass breathing
    let phi0 = TAU * fract(u.time / 53.0) + 0.15 * (u.bass - 0.55);
    let phi = phi0 + (0.5 - in.uv.y) * TAU * 1.2;
    // cos(m G x) by recurrence over the odd m; e^(-i m^2 phi) direct, wrapped
    var cx = vec2<f32>(cos(G * p.x), sin(G * p.x));
    let sx = vec2<f32>(cos(2.0 * G * p.x), sin(2.0 * G * p.x));
    var re = 0.5;
    var im = 0.0;
    var sign = 1.0;
    for (var k = 0; k < TERMS; k = k + 1) {
        let m = f32(2 * k + 1);
        let cm = sign * 2.0 / (3.141592653589793 * m);
        let ph = wrap(M2[k] * phi);
        // cos(m G x) e^(-i m^2 phi), added into psi
        re = re + cm * cx.x * cos(ph);
        im = im - cm * cx.x * sin(ph);
        cx = mul(cx, sx);
        sign = -sign;
    }
    let inten = re * re + im * im;
    // the treble sharpens the lace
    let gam = 0.7 + 0.6 * u.treb;
    let lace = pow(inten, gam);
    let col = gradient(inten * 1.3 + u.time / 67.0);
    var rgb = u.accents[0] * 0.05;
    rgb = rgb + col * (lace * 1.35);
    // a kick at the beat is felt in the body of the light, not flashed
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.85 + 0.25 * kick) + u.accents[2] * (0.05 * kick * lace);
    return vec4<f32>(rgb * u.fade, u.fade);
}
