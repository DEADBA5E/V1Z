// native/spectra-phyllotaxis: a sunflower head — the real phyllotaxis of a
// growing plant. The nth seed sits at radius c*sqrt(n) and angle n*phi, phi
// the golden angle (2 pi (1 - 1/phi)), which packs the seeds with no two at
// the same angle and so makes the spiral arms you see in a sunflower: the
// Fibonacci parastichies. The nearest seed to a pixel is found in closed form
// — the pixel's radius gives its index, and its angle picks the turn of the
// spiral, so the seed is one short step away, never a search. The head turns
// with the music: the bass is how bright the seeds burn, the mid how fast the
// head turns (an irrational rate, so it never lines back up), and the treble
// a fine sparkle on the nearest seeds.

const TAU: f32 = 6.283185307179586;
const GA: f32 = 2.399963229728653; // the golden angle, radians
const C: f32 = 0.034; // the seeds' spacing scale (the head's outermost radius)

// A smooth color cycling through the three accents.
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
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let r = length(p);
    let th = atan2(p.y, p.x);

    let rot = u.time * (0.22 + 0.5 * u.mid);
    let thr = th - rot;
    let s = r * r / (C * C); // the pixel's continuous seed index

    // the turn of the spiral whose angle passes this pixel, then the seed
    // index on that turn; check the turn and its neighbours, and the seed
    // beside each, for the true nearest seed
    var best = 1e10;
    var bestn = 0.0;
    for (var dm: i32 = -1; dm <= 1; dm = dm + 1) {
        let m = round((s * GA - thr) / TAU) + f32(dm);
        let n = round((thr + m * TAU) / GA);
        for (var dn: i32 = -1; dn <= 1; dn = dn + 1) {
            let nn = n + f32(dn);
            if (nn < 0.0) {
                continue;
            }
            let rn = C * sqrt(nn);
            let ang = nn * GA;
            let d2 = r * r + rn * rn - 2.0 * r * rn * cos(thr - ang);
            if (d2 < best) {
                best = d2;
                bestn = nn;
            }
        }
    }

    let w = 0.016; // a seed's glow width
    let glow = exp(-best / (w * w));
    let kick = exp(-6.0 * fract(u.beat));
    let col = gradient(0.5 + bestn * 0.013 + r * 0.7);

    // the dark of the head, lit by the seeds' glow; bass feeds the light
    var rgb = u.accents[0] * 0.06;
    rgb = rgb + col * glow * (0.55 + 0.95 * u.bass);
    // a soft halo around the head, and treble sparkle on the seeds
    rgb = rgb + u.accents[2] * (0.05 * u.treb * smoothstep(0.0, 0.05, glow) + 0.04 * smoothstep(0.7, 0.0, r));
    rgb = rgb * (0.78 + 0.3 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
