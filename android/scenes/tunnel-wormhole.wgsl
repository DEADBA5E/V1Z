// native/tunnel-wormhole: hovering inside the throat of an Ellis wormhole,
// colored through the three accent colors.
//
// The wormhole is the Ellis (Morris-Thorne) geometry: ds^2 = -dt^2 + dl^2 +
// (l^2 + b0^2) dOmega^2, throat radius b0. The camera sits on the throat
// (l = 0): every pixel is a null geodesic leaving at angle psi from the
// forward axis, with impact parameter b = b0 sin psi. Rays with psi < 90
// degrees fall through to the other universe; rays with psi > 90 degrees come
// back out into this one; the rim at 90 degrees is the photon ring, where
// light orbits the throat and the sky winds around infinitely often.
//
// For this metric the geodesic equation integrates to a quadrature: the
// angle a ray is deflected through is
//
//   Theta(q) = integral_0^inf q / sqrt(cosh^2 s - q^2) ds,   q = sin psi
//
// (substituting l = b0 sinh s), taken here by a 24-point midpoint rule under
// s = t^2, which is exact enough that the far pole is misplaced by less than
// a pixel and honest about the logarithmic divergence at the photon ring.
// The skies are procedural (stars on a grid, a galactic band), the far one
// seen through the throat, both drawn only from the palette's accents. The
// sky wheels slowly on irrational rates; the bass breathes the throat and
// widens the far sky, and the kick lights the photon ring. It never ends and
// never starts over.

const TAU: f32 = 6.283185307179586;
const PI: f32 = 3.141592653589793;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The deflection integral: how far around the sky a ray leaving the throat
// at sin(psi) = q arrives, in radians from the forward pole.
fn theta(q0: f32) -> f32 {
    let q = min(q0, 0.99995);
    var sum = 0.0;
    let T = 2.236;
    let dt = T / 24.0;
    for (var i = 0; i < 24; i = i + 1) {
        let tt = (f32(i) + 0.5) * dt;
        let s = tt * tt;
        let c = cosh(s);
        sum = sum + 2.0 * tt * q / sqrt(max(c * c - q * q, 1e-9));
    }
    return sum * dt;
}

fn hash3(p: vec3<f32>) -> vec3<f32> {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q = q + dot(q, q.yxz + vec3<f32>(33.33));
    return fract((q.xxy + q.yxx) * q.zyx);
}

// A sky of accent-tinted stars and a galactic band, sampled by direction.
// `turn` wheels the whole sky; `shift` rolls the accents for the far sky.
fn sky(dir0: vec3<f32>, turn: f32, shift: u32) -> vec3<f32> {
    // wheel the sky about the band's axis
    let ca = cos(turn);
    let sa = sin(turn);
    let dir = vec3<f32>(dir0.x * ca - dir0.z * sa, dir0.y, dir0.x * sa + dir0.z * ca);

    // the galactic band: a soft equator of the sky
    let band = pow(1.0 - abs(dir.y), 6.0);
    var rgb = u.accents[shift % 3u] * (0.08 + 0.45 * band);
    rgb = rgb + u.accents[(shift + 1u) % 3u] * (0.16 * pow(1.0 - abs(dir.y), 2.5));

    // stars: one per grid cell on a cube around the direction, two scales
    for (var o = 0; o < 2; o = o + 1) {
        let scale = 14.0 + 11.0 * f32(o);
        let pg = dir * scale;
        let cell = floor(pg);
        var bright = 0.0;
        for (var i = -1; i <= 1; i = i + 1) {
            for (var j = -1; j <= 1; j = j + 1) {
                for (var k = -1; k <= 1; k = k + 1) {
                    let c = cell + vec3<f32>(f32(i), f32(j), f32(k));
                    let h = hash3(c + f32(o) * 17.31);
                    let star = c + 0.5 + (h - 0.5) * 0.9;
                    let d = length(pg - star);
                    let w = exp(-d * d * 14.0);
                    let mag = step(0.82, h.z) * (h.z - 0.82) / 0.18;
                    bright = bright + w * mag;
                }
            }
        }
        let tw = 0.85 + 0.5 * u.treb;
        let tint = mix(u.accents[(shift + 2u) % 3u], (u.accents[0] + u.accents[1] + u.accents[2]) / 3.0, 0.6);
        rgb = rgb + tint * (bright * tw * (1.1 - 0.45 * f32(o)));
    }
    return rgb;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let bass = clamp(u.bass, 0.0, 1.0);
    let kick = exp(-6.0 * fract(u.beat));

    // The camera on the throat, looking along the wormhole's axis, rolling
    // slowly. psi is the pixel's angle from the forward axis, chi its
    // azimuth around it.
    let sp = (in.uv - vec2<f32>(0.5)) * 2.0 * vec2<f32>(aspect, 1.0);
    let roll = 0.05 * t * 0.6180339887;
    let cr = cos(roll);
    let sr = sin(roll);
    let rp = vec2<f32>(sp.x * cr - sp.y * sr, sp.x * sr + sp.y * cr);
    let rad = length(rp);
    let psi = atan2(rad, 1.15);
    let chi = atan2(rp.y, rp.x);

    // The throat breathes with the bass: q widens and narrows a little.
    let q = sin(psi) * (1.0 + 0.06 * bass + 0.03 * kick);
    let defl = theta(min(q, 1.0));

    var rgb: vec3<f32>;
    if (q < 1.0 && psi < PI * 0.5) {
        // through the throat: the far universe's sky, deflected by defl
        let dir = vec3<f32>(sin(defl) * cos(chi), sin(defl) * sin(chi), cos(defl));
        rgb = sky(dir, t * 0.037, 1u);
        // the lensing brightens what it squeezes: most near the ring
        rgb = rgb * (1.0 + 1.6 * exp(-3.0 * (1.0 - q) * (1.0 - q) * 18.0));
    } else {
        // back into this universe
        let psi2 = PI - psi;
        let q2 = sin(psi2) * (1.0 + 0.06 * bass + 0.03 * kick);
        let defl2 = theta(min(q2, 1.0));
        let dir = vec3<f32>(sin(defl2) * cos(chi), sin(defl2) * sin(chi), -cos(defl2));
        rgb = sky(dir, t * 0.031, 0u);
    }

    // the photon ring: the rim where light orbits the throat
    let ring = exp(-pow((psi / (PI * 0.5) - 1.0) * 9.0, 2.0));
    rgb = rgb + u.accents[2] * (ring * (0.5 + 1.3 * kick) * 0.75);

    // a kick on the beat brightens and pushes toward the hot accent
    rgb = rgb * (0.88 + 0.35 * kick) + u.accents[1] * (0.10 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
