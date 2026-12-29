// native/astro-aurora: aurora curtains hanging from the top of the sky,
// colored through the three accent colors.
//
// An aurora is a curtain: electrons rain along the Earth's magnetic field
// lines and the light comes out in sheets, each sheet following a field line
// down. Seen from under them they are vertical curtains that fold and ripple
// as the field is shaken. Here the field lines are drawn by a slowly
// drifting potential: a curtain is a level set of fbm(x, k y), so it hangs
// vertically and bends with the noise; five of them at staggered depths, the
// near ones brighter. The oxygen green-line glow peaks at a fixed height and
// falls off exponentially above and below it (the real scale-height falloff
// of the excited layer), and the curtain's lower edge is its sharpest, as in
// the sky. The bass shakes the field (the curtains sway), the treble runs a
// shimmer along the curtains (the flicker of the incoming electron stream),
// and the mids open slow folds in the sheets. It drifts on irrational ratios
// and never repeats.

const TAU: f32 = 6.283185307179586;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(234.34, 435.345));
    let q2 = q + dot(q, q + 34.23);
    return fract(q2.x * q2.y);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    for (var i = 0; i < 4; i = i + 1) {
        v = v + a * vnoise(q);
        q = q * 2.11 + vec2<f32>(7.3, 13.1);
        a = a * 0.5;
    }
    return v;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let kick = exp(-6.0 * fract(u.beat));
    // the sky: uv.y from 0 (horizon) to 1 (zenith), x wide
    let uv = vec2<f32>(in.uv.x * aspect, in.uv.y);
    let t = u.time;

    // night sky base: deep cool accent, dark
    var col = u.accents[0] * 0.03;
    // stars behind the curtains, twinkling with the treble
    let sg = uv * vec2<f32>(60.0, 40.0);
    let sid = floor(sg);
    let sh = hash21(sid);
    let soff = (vec2<f32>(sh, hash21(sid + 5.0)) - 0.5) * 0.7;
    let sd = length(fract(sg) - 0.5 - soff);
    let star = step(0.93, sh) * smoothstep(0.10, 0.0, sd) *
               (0.6 + 0.4 * sin(t * (2.0 + 4.0 * sh) + sh * 50.0)) * (0.5 + 0.5 * u.treb);
    col = col + gradient(sh * 3.0) * star * 0.5;

    // the field-line potential: slow drift plus a bass shake
    let sway = 0.4 * u.bass * sin(t * 0.9) + 0.5 * kick * sin(t * 3.7);
    // five curtains at staggered depths: each a level set of fbm(x, k y)
    for (var i = 0; i < 5; i = i + 1) {
        let fi = f32(i);
        // deeper curtains drift slower (parallax)
        let depth = 1.0 - fi * 0.16;
        let px = uv.x * (2.2 + 0.7 * fi) + t * (0.017 + 0.011 * fi) * (1.0 + 0.618 * fi);
        let pinch = 0.35 + 0.3 * fi; // how strongly the curtain hangs vertical
        let pot = fbm(vec2<f32>(px + sway * depth, uv.y * pinch * depth));
        // a curtain is a band of the potential; fold it so bands repeat
        let band = abs(fract(pot * 3.0 + fi * 0.37) - 0.5) * 2.0;
        // the sheet's profile across its width
        let sheet = exp(-band * band * 18.0);
        // the glow's height profile: sharpest at the lower edge, an
        // exponential fall above (scale height) and a cut below
        let base = 0.28 + 0.10 * fi;
        let hprof = smoothstep(base - 0.02, base + 0.02, uv.y) *
                    exp(-(uv.y - base) * (3.2 - 0.3 * fi));
        // the mids open slow folds: widen the sheet with them
        let fold = 0.7 + 0.8 * u.mid * sin(t * 0.31 + fi * 2.1);
        // shimmer along the curtain with the treble
        let shimmer = 0.8 + 0.5 * u.treb * sin(uv.x * 60.0 + t * 7.0 + fi * 9.0);
        let light = sheet * hprof * fold * shimmer * depth;
        // each curtain takes a color from along the accents: the oxygen green
        // of the palette, whichever accent that is, with the tall curtains
        // shifting toward the next
        col = col + gradient(0.15 + fi * 0.22) * light * 0.85;
    }

    // a faint glow along the horizon where the curtains' feet land
    col = col + u.accents[1] * (0.06 * exp(-uv.y * 6.0) * (0.5 + 0.5 * kick));

    // the kick breathes the whole sky a little
    col = col * (0.9 + 0.25 * kick);
    return vec4<f32>(col * u.fade, u.fade);
}
