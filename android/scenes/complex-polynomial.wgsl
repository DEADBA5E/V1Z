// native/complex-polynomial: a degree-6 polynomial p(z) = prod (z - r_k) whose six roots
// drift on incommensurable orbits, drawn by domain coloring: hue is arg p (one full turn
// of the accent wheel per root, so the far field winds six times), brightness rings are the
// level sets |p| = 2^n. Each root is a dark point where the color wheel collapses once.
// The kick nudges the roots' orbits and brightens; the mids breathe their radii; the treble
// adds a faint sparkle. Nothing here is a point stored too deep: arg p and log|p| are summed
// from the six factors, so f32 carries them exactly at any root position.

const TAU: f32 = 6.283185307179586;
const LN2: f32 = 0.6931471805599453;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn domain_color(arg: f32, m: f32, band_fade: f32, dark: f32, spacing: f32) -> vec3<f32> {
    let hue = gradient(fract(arg / TAU));
    var band = 0.5 + 0.5 * cos(TAU * m / spacing);
    band = band * band_fade + 0.5 * (1.0 - band_fade);
    var v = 0.42 + 0.58 * band;
    v = v * (1.0 - 0.85 * dark);
    return hue * v;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let px = aspect / max(u.resolution.x, 1.0);
    let x = (in.uv.x - 0.5) * aspect;
    let y = 0.5 - in.uv.y;
    let t = u.time;
    // the music: kick brightens, mids breathe the roots' radii
    let kick = exp(-6.0 * fract(u.beat));
    let breathe = 1.0 + 0.06 * u.mid;

    var arg = 0.0;
    var m = 0.0;
    var mind = 1e9;
    for (var k = 0; k < 6; k = k + 1) {
        let kf = f32(k);
        let ang = 0.61803398875 * kf * 2.39996 + t * (0.09 + 0.023 * f32(k % 3));
        let rad = (0.22 + 0.16 * kf * 0.42) * breathe * (1.0 + 0.08 * sin(t * 0.37 + kf * 1.7));
        let rx = rad * cos(ang) + 0.25 * sin(t * 0.11 + kf);
        let ry = rad * sin(ang) + 0.2 * cos(t * 0.13 + kf * 2.0);
        let dx = x - rx;
        let dy = y - ry;
        let d2 = dx * dx + dy * dy;
        mind = min(mind, d2);
        arg = arg + atan2(dy, dx);
        m = m + 0.5 * log(max(d2, 1e-30));
    }
    let dist = sqrt(mind);
    let bf = smoothstep(px, px * 8.0, dist);
    let dark = 1.0 - smoothstep(0.0, px * 4.0, dist);
    var rgb = domain_color(arg, m, bf, dark, LN2);
    // the kick brightens and pushes toward the hot accent
    rgb = rgb * (0.72 + 0.4 * kick) + u.accents[1] * (0.16 * kick);
    rgb = rgb + u.accents[2] * (0.07 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
