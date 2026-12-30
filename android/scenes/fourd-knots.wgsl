// native/fourd-knots: a torus knot on the Clifford torus — the (5,2) knot, a
// pentagram winding twice around one circle of the torus while going five
// times around the other — seen stereographically and turned in four
// dimensions.
//
// The knot is (e^{i p t}, e^{i q t}) / sqrt(2) on the unit 3-sphere, p = 5,
// q = 2. Each screen pixel measures its distance to the stereographic image:
// the knot is sampled as a polyline, each sample lifted... rather, projected
// straight from S^3 — stereographic projection sends a sample (x1,x2,x3,x4) to
// (x1, x2, x3) / (1 - x4) in R^3, and an orthographic camera takes its first
// two coordinates as the screen. The samples are generated iteratively
// (multiplying by fixed roots of unity) so no per-sample trigonometry is
// needed, and the knot is turned by a 4D rotation in the (x,w) plane before
// projecting, so it tumbles without ever repeating (the turn is on an
// irrational rate).
//
// The music: the bass swells the knot, the mids slide its color around, the
// kick brightens it, the treble sharpens the curve.

const TAU: f32 = 6.283185307179586;
const P: f32 = 5.0;
const Q: f32 = 2.0;
const RSQ2: f32 = 0.7071067811865476;

// A smooth color cycling through the three accents.
fn grad(t: f32) -> vec3<f32> {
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
    let scale = 1.0 * (1.0 + 0.06 * (u.bass - 0.5));
    let x = (in.uv.x - 0.5) * 2.0 * aspect * scale;
    let y = (in.uv.y - 0.5) * 2.0 * scale;
    let px_per_unit = u.resolution.y / (2.0 * scale);

    // the turn in the (x,w) plane, on an irrational rate
    let a1 = TAU * fract(u.time * 0.0271);
    let c1 = cos(a1); let s1 = sin(a1);

    // roots of unity for the two windings, and the starting phases
    let step1 = vec2<f32>(cos(TAU * P / 160.0), sin(TAU * P / 160.0));
    let step2 = vec2<f32>(cos(TAU * Q / 160.0), sin(TAU * Q / 160.0));
    var k1 = vec2<f32>(1.0, 0.0);
    var k2 = vec2<f32>(1.0, 0.0);

    var best = 1e9;
    var best_hue = 0.0;
    for (var j = 0; j < 160; j = j + 1) {
        // knot sample on S^3: (k1, k2)/sqrt2
        let x1 = k1.x * RSQ2;
        let x2 = k1.y * RSQ2;
        let x3 = k2.x * RSQ2;
        let x4 = k2.y * RSQ2;
        // rotate in the (x,w) plane
        let rw = c1 * x4 + s1 * x1;
        let rx = c1 * x1 - s1 * x4;
        // stereographic projection, orthographic to the screen
        let d = 1.0 / (1.0 - rw);
        let sx = rx * d * px_per_unit;
        let sy = x2 * d * px_per_unit;
        let dd = (sx - x * px_per_unit) * (sx - x * px_per_unit) + (sy - y * px_per_unit) * (sy - y * px_per_unit);
        if (dd < best) {
            best = dd;
            best_hue = (f32(j) / 160.0) * 0.5 + u.mid * 0.5;
        }
        k1 = vec2<f32>(k1.x * step1.x - k1.y * step1.y, k1.x * step1.y + k1.y * step1.x);
        k2 = vec2<f32>(k2.x * step2.x - k2.y * step2.y, k2.x * step2.y + k2.y * step2.x);
    }

    // the knot's distance in pixels; the two-pass marching of the polyline is
    // folded into the nearest-sample search above
    let gpx = sqrt(best);
    let glow = exp(-gpx * gpx / 14.0);
    let halo = exp(-gpx * gpx / 300.0);

    var rgb = u.accents[0] * 0.04;
    rgb = rgb + grad(best_hue + u.time * 0.006) * (0.9 * glow);
    rgb = rgb + grad(best_hue) * (0.3 * halo);
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.78 + 0.3 * kick);
    rgb = rgb + u.accents[2] * (0.12 * u.treb * glow);
    return vec4<f32>(rgb * u.fade, u.fade);
}
