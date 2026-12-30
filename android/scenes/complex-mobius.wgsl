// native/complex-mobius: the coaxal circle system of a loxodromic Möbius map, drawn as an
// orthogonal net of circles. A Möbius map with fixed points a (attracting) and b (repelling)
// and multiplier k acts on the cross-ratio u = (z-a)/(z-b) as u -> k u, so its two invariant
// circle families are the level sets of |u| (the Apollonian circles, with a,b as limiting
// points) and the level sets of arg u (the pencil of circles through a and b). The frame shows
// both: the Apollonian circles as rings and the pencil as the fan through the two foci, crossed
// at right angles. The foci drift on slow incommensurable orbits; the kick draws the Apollonian
// rings tighter and brightens, the bass scales them outward, the treble sparkles.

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

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let px = aspect / max(u.resolution.x, 1.0);
    let x = (in.uv.x - 0.5) * aspect;
    let y = 0.5 - in.uv.y;
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));

    // the two fixed points (foci) on slow incommensurable orbits
    let ax = 0.45 * cos(t * 0.11) + 0.1 * sin(t * 0.07);
    let ay = 0.3 * sin(t * 0.13);
    let bx = -0.5 * sin(t * 0.09) + 0.1;
    let by = -0.28 * cos(t * 0.12);

    // cross-ratio u = (z - a)/(z - b)
    let num_re = x - ax;
    let num_im = y - ay;
    let den_re = x - bx;
    let den_im = y - by;
    let den2 = max(den_re * den_re + den_im * den_im, 1e-12);
    let u_re = (num_re * den_re + num_im * den_im) / den2;
    let u_im = (num_im * den_re - num_re * den_im) / den2;
    let lu = 0.5 * log(max(u_re * u_re + u_im * u_im, 1e-30)); // log |u|
    let au = atan2(u_im, u_re);                                // arg u

    // fade the net into smooth color at the two foci, where the circles pile up
    let da2 = (x - ax) * (x - ax) + (y - ay) * (y - ay);
    let db2 = (x - bx) * (x - bx) + (y - by) * (y - by);
    let fade = smoothstep(px * 2.0, px * 9.0, sqrt(da2)) * smoothstep(px * 2.0, px * 9.0, sqrt(db2));

    // Apollonian circles: level sets |u| = e^{n s}, the rings |u| = const. The
    // kick draws them tighter; the bass scales them outward (a slide in log |u|).
    let sa = (lu - 0.55 * u.bass) / (0.24 - 0.07 * kick);
    let ga = max(fwidth(sa), 1e-4);
    let da = abs(sa - round(sa));
    let apollonian = exp(-(da * da) / (ga * ga * 2.2));

    // pencil circles: level sets arg u = const, the circles through a and b
    let dtheta = TAU / 18.0;
    let sp = au / dtheta;
    let gp = max(fwidth(sp), 1e-4);
    let dp = abs(sp - round(sp));
    let pencil = exp(-(dp * dp) / (gp * gp * 1.8));

    let net = clamp(max(apollonian, pencil) * fade, 0.0, 1.0);

    // hue: a smooth wheel from arg u, so the fan of circles is the accent rainbow
    let hue = gradient(fract(au / TAU));
    var rgb = hue * (0.56 + 0.44 * net);
    // the lines catch the cool and hot accents so the net reads against any palette
    rgb = rgb + u.accents[0] * (0.18 * net);
    rgb = rgb * (0.78 + 0.36 * kick) + u.accents[1] * (0.15 * kick);
    rgb = rgb + u.accents[2] * (0.07 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
