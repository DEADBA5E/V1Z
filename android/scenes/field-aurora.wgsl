// native/field-aurora: an aurora — electrons spiralling down the dipole field
// lines and lighting the high atmosphere. The light hangs in vertical sheets
// along the field: curtains whose lower edge burns brightest where the
// particles stop, rayed with the fine vertical striations of the field lines
// themselves. The curtains ripple and drift (the mids move them, the bass
// brightens them), so the picture is always changing and never repeats.
//
// Each curtain is a wavy vertical band; the rays are the field-line striations
// tilted slightly so the whole curtain fans like the dipole field it follows.

const TAU: f32 = 6.283185307179586;

fn hash11(n: f32) -> f32 {
    return fract(sin(n) * 43758.5453);
}

fn vnoise(x: f32) -> f32 {
    let i = floor(x);
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(hash11(i), hash11(i + 1.0), u);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let xc = (in.uv.x - 0.5) * 2.0 / aspect;
    let yc = (in.uv.y - 0.5) * 2.0;

    // the night sky, with a few stars
    var rgb = u.accents[0] * 0.035;
    let cell = floor(vec2<f32>(xc, yc) * 14.0);
    let star = hash11(cell.x * 13.0 + cell.y * 7.0);
    let sf = step(0.985, star);
    let starp = fract(vec2<f32>(xc, yc) * 14.0) - 0.5;
    rgb += (u.accents[0] + u.accents[1]) * (0.5 * sf * exp(-dot(starp, starp) * 120.0));

    // the curtains
    var aurora = 0.0;
    var hot = 0.0;
    for (var k = 0; k < 5; k = k + 1) {
        let fk = f32(k);
        let ph = hash11(fk * 2.3) * TAU;
        let speed = 0.4 + 0.3 * hash11(fk * 5.9);
        // the curtain's centreline wanders with two incommensurate waves
        let xk = 0.34 * sin(1.5 * yc + u.time * speed * (0.6 + u.mid) + ph)
            + 0.20 * sin(3.3 * yc - u.time * speed * 0.4 + ph * 1.7)
            + 0.22 * sin(u.time * 0.07 + ph * 0.5);
        let d = xc - xk;
        let w = 0.10 + 0.06 * (0.5 + 0.5 * sin(yc * 4.0 + ph));
        let band = exp(-d * d / (w * w));
        // the rays: fine field-line striations, fanned slightly
        let ray = 0.5 + 0.5 * sin(yc * 24.0 + d * 9.0 + ph);
        // bright at the lower edge, fading upward
        let vert = smoothstep(0.9, -0.6, yc);
        let a = band * (0.35 + 0.65 * ray) * vert;
        aurora = aurora + a * (0.4 + 0.5 * u.bass);
        hot = hot + a * smoothstep(0.2, -0.4, yc);
    }

    rgb += u.accents[0] * aurora * 0.9;
    rgb += u.accents[1] * hot * 0.6;
    rgb += u.accents[2] * aurora * 0.18;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.78 + 0.35 * kick) + u.accents[1] * (0.1 * kick);
    rgb = rgb + u.accents[2] * (0.04 * u.treb);

    return vec4<f32>(rgb * u.fade, u.fade);
}
