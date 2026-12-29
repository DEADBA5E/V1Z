// native/astro-lens: a Schwarzschild black hole, its accretion disc, and the
// star field behind it bent by its gravity, colored through the three accent
// colors.
//
// A photon passing a mass with impact parameter b is deflected by
// 2 r_s / b (r_s the Schwarzschild radius); the light that grazes the photon
// sphere at r = 1.5 r_s orbits it, so rays closer than the critical impact
// b_c = (3 sqrt(3) / 2) r_s = 2.598 r_s are lost. That is the shadow, ringed
// by the Einstein ring where the deflection is 180 degrees and the whole sky
// behind is squeezed into a circle. Here r_s = 0.32 of the frame's half
// height; each pixel is one backward ray, its starfield direction deflected
// by min(2 r_s / b, pi), and rays inside b_c fall in: the lensing is the real
// far-field formula, and it never zooms — it drifts, the camera rolling
// slowly on irrational ratios so the field never repeats.
//
// The disc is Keplerian: its inner edge is the ISCO at 3 r_s, its gas orbits
// at v = sqrt(r_s / 2 r), and the approaching side is brighter
// (relativistic beaming: intensity ~ (1 + v . n)^3, v toward line of sight).
// Seen nearly edge-on, the far half of the disc is bent over the top of the
// shadow by the same deflection: the classic image.

const RS: f32 = 0.32;             // Schwarzschild radius, in half-heights
const BC: f32 = 0.83138458;       // critical impact parameter (3*sqrt(3)/2)*RS
const DISC_IN: f32 = 0.96;        // inner edge = ISCO, 3 * RS
const DISC_OUT: f32 = 2.4;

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
        q = q * 2.03 + vec2<f32>(11.7, 9.2);
        a = a * 0.5;
    }
    return v;
}

// The unbent star field in sky-direction d: faint dust and three layers of
// stars, one per cell of a grid.
fn sky(d: vec2<f32>, dust: f32) -> vec3<f32> {
    var col = u.accents[0] * (0.04 * dust);
    for (var L = 0; L < 3; L = L + 1) {
        let n = 9.0 * pow(2.0, f32(L));
        let g = d * n;
        let id = floor(g);
        let h = hash21(id + f32(L) * 17.0);
        let h2 = hash21(id + f32(L) * 31.0 + 7.0);
        let off = (vec2<f32>(h, h2) - 0.5) * 0.72;
        let dd = length(fract(g) - 0.5 - off);
        // fewer stars in the brighter layers
        let rare = step(0.82 - 0.14 * f32(L), h2);
        let twinkle = 0.85 + 0.3 * sin(u.time * (1.0 + 3.0 * h) + h * 40.0);
        let bright = rare * twinkle * smoothstep(0.09, 0.0, dd);
        col = col + gradient(h * 2.7 + f32(L) * 0.4) * (bright * (0.9 - 0.25 * f32(L)));
    }
    return col;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let kick = exp(-6.0 * fract(u.beat));
    // slow roll and drift on irrational ratios: it never repeats
    let roll = 0.10 * u.time;
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.0;
    p = mul(p, vec2<f32>(cos(roll), sin(roll)));
    p = p + 0.12 * vec2<f32>(sin(0.0413 * u.time), cos(0.0337 * u.time));
    let b = length(p);
    let bn = p / max(b, 1e-5);

    // --- the star field, lensed: deflect the ray toward the hole by
    // alpha = 2 r_s / b; to first order that is a pure outward shift of the
    // sky map, b -> b + 2 r_s, whose caustic sits at b = 0. The bass feeds
    // the hole: its lensing strengthens and the sky wheels a little, so the
    // whole field answers the low end without flashing.
    let skyturn = 0.023 * u.time + 0.25 * u.bass * sin(0.11 * u.time);
    let deflect = 2.0 * RS * (1.0 + 0.30 * u.bass);
    let sdir = mul(bn, vec2<f32>(cos(skyturn), sin(skyturn))) * (b + deflect);
    let dust = fbm(sdir * 1.5 + vec2<f32>(0.0, 0.02 * u.time));
    var col = sky(sdir, dust);
    // the lens gathers light: brighten toward the Einstein ring at b_c
    let ring = exp(-pow((b - BC) * 7.0, 2.0));
    col = col * (1.0 + 0.9 * ring);

    // --- the accretion disc, nearly edge-on: screen y is the plane's y
    // compressed by the tilt.
    let tilt = 0.20;
    let dy = p.y / tilt;
    let dr = length(vec2<f32>(p.x, dy));
    let ang = atan2(dy, p.x);
    let inband = smoothstep(DISC_IN, DISC_IN + 0.05, dr) *
                 (1.0 - smoothstep(DISC_OUT - 0.5, DISC_OUT, dr));
    // Kepler shear: omega = sqrt(r_s / 2 r^3)
    let omega = sqrt(RS / (2.0 * dr * dr * dr));
    let phase = ang - omega * u.time * 2.0;
    // gas clumps riding the shear
    let clump = fbm(vec2<f32>(phase * 4.0, dr * 7.0));
    // beaming: the side orbiting toward the viewer is boosted
    let toward = -sin(ang);
    let v = sqrt(RS / (2.0 * dr));
    let doppler = pow(clamp(1.0 + 0.9 * toward * v, 0.1, 2.2), 3.0);
    let heat = 1.0 - smoothstep(DISC_IN, DISC_OUT, dr); // hotter within
    var gas = gradient(heat * 1.6 + 0.3);
    gas = gas * (0.30 + 0.85 * clump) * doppler * (0.65 + 0.5 * kick + 0.55 * u.bass);
    // the disc is thin on screen
    let thin = 1.0 - smoothstep(0.02, 0.16, abs(p.y));
    col = col + gas * (inband * thin);

    // --- the far half of the disc, bent over the top of the shadow into the
    // arc at b ~ b_c + a little: the classic image's upper rim
    let arc = exp(-pow((b - (BC + 0.18)) * 13.0, 2.0)) * smoothstep(0.0, 0.25, p.y);
    let arcr = mix(DISC_IN + 0.3, DISC_IN + 1.1, clamp((b - BC) / 0.7, 0.0, 1.0));
    let arcang = atan2(p.y, p.x);
    let arcomega = sqrt(RS / (2.0 * arcr * arcr * arcr));
    let arcphase = arcang - arcomega * u.time * 2.0;
    let arcclump = fbm(vec2<f32>(arcphase * 4.0, arcr * 7.0));
    let archeat = 1.0 - smoothstep(DISC_IN, DISC_OUT, arcr);
    col = col + gradient(archeat * 1.6 + 0.3) * (arc * (0.25 + 0.75 * arcclump) * 0.85);

    // --- the photon ring and the shadow
    let photon = exp(-pow((b - BC) * 26.0, 2.0));
    col = col + u.accents[1] * (photon * (0.5 + 0.55 * kick + 0.45 * u.bass));
    // nothing escapes: inside b_c it goes dark, tinted by the cool accent
    let inside = smoothstep(BC, BC - 0.03, b);
    col = mix(col, u.accents[0] * 0.015, inside);

    // the disc's variable luminosity: the whole scene breathes with the low
    // end (accretion flicker) and the kick, felt not flashed
    let breathe = 0.86 + 0.20 * u.bass + 0.10 * kick;
    col = col * breathe;

    // vignette so the hole holds the middle
    col = col * (1.0 - 0.22 * smoothstep(1.4, 2.6, b));
    // treble sparkles on the ring and the disc's hot inner edge
    col = col + u.accents[2] * (0.05 * u.treb * ring + 0.04 * u.treb * inband * thin);
    return vec4<f32>(col * u.fade, u.fade);
}
