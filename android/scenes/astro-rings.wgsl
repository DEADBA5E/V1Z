// native/astro-rings: planetary rings seen nearly edge-on, with gaps opened
// by orbital resonances, colored through the three accent colors.
//
// Saturn's C ring, Cassini division, A ring: the gaps are where a ring
// particle's orbit would resonate with a moon's — at the 2:1 resonance the
// particle orbits twice for the moon's once, the kicks line up, and the
// particle is thrown out. The big gaps here sit at the real ratios of the
// Cassini division's edges (the 2:1 with Mimas) and the Encke and Keeler
// gaps in the A ring (5:3 with Pandora, 42:43 with Daphnis): their widths
// follow the resonance's strength. Between the gaps the ring is a
// Keplerian disc: particles closer in orbit faster (omega ~ r^-3/2), so any
// clump is sheared into a streak — the rings are drawn sheared, and a pulse
// of clumps is sent in on the kick and sheared away after. The whole disc
// precesses slowly. It drifts and never repeats.

const TAU: f32 = 6.283185307179586;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn hash11(p: f32) -> f32 {
    return fract(sin(p * 127.1) * 43758.5453);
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

// Ring brightness at radius r (0 = planet's edge, 1 = outer A ring): broad
// C ring, dark Cassini division, bright B ring, Encke and Keeler gaps in the
// A ring. Gaps as Gaussian dips at their resonant radii.
fn ring_bright(r: f32) -> f32 {
    // the broad bands: C (dim), B (bright), Cassini division (dark), A (mid)
    var b = 0.0;
    b = b + 0.35 * smoothstep(0.02, 0.10, r) * (1.0 - smoothstep(0.30, 0.36, r)); // C
    b = b + 1.00 * smoothstep(0.40, 0.46, r) * (1.0 - smoothstep(0.62, 0.66, r)); // B
    b = b + 0.55 * smoothstep(0.70, 0.74, r) * (1.0 - smoothstep(0.96, 1.0, r));  // A
    // the gaps: Cassini (2:1, wide), Encke (5:3, narrow), Keeler (very narrow)
    b = b * (1.0 - 0.92 * exp(-pow((r - 0.68) * 24.0, 2.0)));  // Cassini edge
    b = b * (1.0 - 0.85 * exp(-pow((r - 0.86) * 90.0, 2.0)));  // Encke
    b = b * (1.0 - 0.9 * exp(-pow((r - 0.945) * 160.0, 2.0))); // Keeler
    // fine structure: unresolved ringlets, kept above the pixel scale
    b = b * (0.75 + 0.25 * sin(r * 90.0 + 3.0 * sin(r * 23.0)));
    return b;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let kick = exp(-6.0 * fract(u.beat));
    // the disc's plane, tilted; the planet sits below the frame
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.0;
    // slow precession of the ring plane; the mids sway it
    let prec = 0.05 * u.time + 0.22 * u.mid * sin(0.17 * u.time);
    p = vec2<f32>(p.x * cos(prec) - p.y * sin(prec) * 0.2, p.y);
    p = p - vec2<f32>(0.0, -0.55); // the planet's center below the frame
    let tilt = 0.26;
    let dy = p.y / tilt;
    let r = length(vec2<f32>(p.x, dy));
    let ang = atan2(dy, p.x);

    // ring radius normalized: inner edge of C at 0.62, outer A at 1.55
    let rn = (r - 0.62) / 0.93;
    var col = vec3<f32>(0.0);

    // the night sky behind: sparse stars
    let sg = in.uv * vec2<f32>(80.0, 50.0);
    let sh = hash21(floor(sg));
    let sd = length(fract(sg) - 0.5);
    let star = step(0.965, sh) * smoothstep(0.12, 0.0, sd) *
               (0.5 + 0.5 * sin(u.time * (1.5 + 3.0 * sh) + sh * 40.0));
    col = col + gradient(sh * 2.0) * star * 0.4;

    if (rn > -0.05 && rn < 1.08) {
        // Kepler shear: a clump at radius r is carried by omega ~ r^-3/2;
        // the mids feed the shear, so the grain answers the music's body
        let omega = 3.0 * pow(max(r, 0.3), -1.5);
        let phase = ang - omega * u.time * (1.0 + 0.4 * u.mid);
        // clumps: noise in (phase, r), stretched along the orbit by the shear
        let clump = vnoise(vec2<f32>(phase * 6.0, rn * 24.0));
        let clump2 = vnoise(vec2<f32>(phase * 14.0 + 7.0, rn * 40.0));
        let grain = 0.5 + 0.5 * clump * clump2 * 2.0;
        // the kick sends a bright pulse of fresh clumps in at the inner
        // edge, and the bass widens the wake
        let pulse = exp(-4.0 * fract(u.beat)) * exp(-rn * 3.0) * (0.5 + 0.8 * u.bass);
        let bright = ring_bright(rn) * (grain + 0.6 * pulse) * (0.75 + 0.45 * u.bass);
        // color: inner rings cooler, outer warmer, by the accents
        var rc = gradient(rn * 1.4 + 0.1);
        // the unlit side is darker: the planet's shadow across the rings
        let shadow = 0.55 + 0.45 * cos(ang - 0.6);
        rc = rc * shadow;
        col = col + rc * bright * 0.9;
    }

    // the planet's limb: a dark disc edged with a thin sunlit crescent
    let pr = length(p - vec2<f32>(0.0, -0.5));
    let limb = smoothstep(0.56, 0.545, pr);
    // the crescent: a thin bright arc along the limb, lit from above
    let lit = smoothstep(-0.1, 0.15, (p.y + 0.5) / max(pr, 0.05));
    let crescent = exp(-pow((pr - 0.552) * 26.0, 2.0)) * lit;
    col = mix(col, u.accents[0] * 0.05, limb * 0.9);
    col = col + u.accents[2] * crescent * (0.5 + 0.3 * kick);

    // the whole scene breathes with the low end
    col = col * (0.84 + 0.28 * kick + 0.16 * u.bass);
    // treble brightens the finest ringlets
    col = col + u.accents[1] * (0.05 * u.treb * smoothstep(0.0, 0.06, 1.0 - abs(rn - 0.5)));
    return vec4<f32>(col * u.fade, u.fade);
}
