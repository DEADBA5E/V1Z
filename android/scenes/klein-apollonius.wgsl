// native/klein-apollonius: the circles of Apollonius — the plane seen
// through a circle inversion, as a bipolar web of light between two
// wandering foci — colored through the three accent colors.
//
// Invert a Cartesian grid in a circle and its two families of lines become
// the two families of the bipolar web: the circles of Apollonius about the
// two foci (the levels of |z-a|/|z-b|) and the circles through both foci
// (the levels of arg((z-a)/(z-b))). Here the web is drawn directly from
// u = (z-a)/(z-b): rings where ln|u| is a multiple of the spacing, spokes
// where arg u is. The foci wander on incommensurate orbits, so the web
// morphs forever and never repeats; the kick pulls the foci apart; the
// mids tighten the rings; the treble sparkles where the web runs finest.
//
// Line widths are anti-aliased by the exact gradient |grad u|/|u| =
// |a-b|/(|z-a||z-b|), so the web stays clean however dense it gets.

const TAU: f32 = 6.283185307179586;
const SPOKES: f32 = 18.0;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

fn cdiv(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let m = dot(b, b);
    return vec2<f32>(a.x * b.x + a.y * b.y, a.y * b.x - a.x * b.y) / m;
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

// Distance to the nearest multiple of spacing in a field F, in field units.
fn gridline(fv: f32, spacing: f32) -> f32 {
    return abs(fract(fv / spacing + 0.5) - 0.5) * spacing;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.5, 2.5 / aspect);
    let px = 2.5 / min(u.resolution.x, u.resolution.y);
    // the two foci wander, incommensurate; the kick pulls them apart and the
    // bass holds them wider, so the web breathes with the low end
    let kick = exp(-6.0 * fract(u.beat));
    let rr = 0.55 + 0.12 * kick + 0.10 * u.bass;
    let a = rr * vec2<f32>(cos(TAU * u.time / 36.6), sin(TAU * u.time / 36.6));
    let b = rr * vec2<f32>(cos(TAU * u.time / 23.1 + 3.14), sin(TAU * u.time / 23.1 + 3.14));

    // the Apollonius coordinate (named apart from the uniform block u)
    let ap = cdiv(p - a, p - b);
    let lnu = 0.5 * log(clamp(dot(ap, ap), 1e-12, 1e12));
    let argu = atan2(ap.y, ap.x);
    // its exact gradient magnitude, per pixel
    let ab = max(length(a - b), 1e-6);
    let grad = ab / max(length(p - a) * length(p - b), 1e-9);
    let gw = max(grad * px, 1e-9); // one pixel's width in field units

    // the two families: rings of Apollonius, spokes through the foci
    let spacing = 0.42 + 0.1 * (u.mid - 0.5);
    let dr = gridline(lnu, spacing);
    let ds = gridline(argu, TAU / SPOKES);
    let ring = 1.0 - smoothstep(0.6 * gw, 1.8 * gw, dr);
    let spoke = 1.0 - smoothstep(0.6 * gw, 1.8 * gw, ds);
    // rings in the cool-to-mid gradient (the mids drift the cycle), spokes
    // in the third accent
    let ringc = gradient(lnu * 0.12 + 0.18 * u.mid);
    var rgb = ringc * (0.55 * ring) + u.accents[2] * (0.5 * spoke);
    // where both cross, a brighter node
    rgb = rgb + u.accents[1] * (0.35 * ring * spoke);
    // the foci themselves: two suns
    let fa = exp(-length(p - a) * 9.0);
    let fb = exp(-length(p - b) * 9.0);
    rgb = rgb + u.accents[1] * (0.8 * fa) + u.accents[0] * (0.8 * fb);
    // the field between the lines: a faint sheen, darker far out
    rgb = rgb + gradient(lnu * 0.12 + 0.33) * 0.07;
    rgb = rgb * (1.0 - 0.3 * smoothstep(1.2, 2.2, length(p)));
    // a kick on the beat brightens and pushes toward the hot accent; the
    // bass lifts the whole web so the low end is felt, not just the kick
    rgb = rgb * (0.72 + 0.45 * kick + 0.22 * u.bass) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle where the web runs finest
    rgb = rgb + u.accents[2] * (0.1 * u.treb * clamp(gw * 4.0, 0.0, 1.0));
    return vec4<f32>(rgb * u.fade, u.fade);
}
