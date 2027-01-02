// native/fourd-clifford: the Clifford torus — the flat torus S^1 x S^1, the
// product of two circles — sitting in the 3-sphere and seen stereographically
// as a torus of light carrying its two circle families as a glowing grid.
//
// The Clifford torus is { (a, b) in C^2 : |a| = |b| = 1/sqrt(2) } on the unit
// 3-sphere. A screen ray's points lift to S^3 by the inverse stereographic
// map, are turned in R^4, and the distance to the torus is the chord
//     sqrt( (|a| - 1/sqrt2)^2 + (|b| - 1/sqrt2)^2 ),
// a = (s.x, s.y), b = (s.z, s.w); times the conformal scale (1 + |P|^2)/2 it
// is the true distance in R^3, so the ray is marched by it. The two circle
// families are the grid: the angles of a and of b, drawn as bright lines so
// the torus reads as the product of two circles. A rotation mixing the two
// complex planes rolls it through itself — the flat torus turning inside out.
//
// The music: the bass breathes the torus, the kick brightens the grid, the
// treble sharpens the lines.

const TAU: f32 = 6.283185307179586;
const R0: f32 = 0.7071067811865476; // 1/sqrt(2)

// A smooth color cycling through the three accents.
fn grad(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The inverse stereographic projection R^3 -> S^3.
fn lift(p: vec3<f32>) -> vec4<f32> {
    let r2 = dot(p, p);
    let d = 1.0 / (1.0 + r2);
    return vec4<f32>(2.0 * p * d, (r2 - 1.0) * d);
}

// 1 on the grid lines of a period-n lattice in [0,1], 0 between them.
fn gridline(x: f32, n: f32) -> f32 {
    let f = fract(x * n);
    let d = min(f, 1.0 - f);
    return 1.0 - smoothstep(0.0, 0.05, d);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let scale = 0.8 * (1.0 + 0.07 * (u.bass - 0.5));
    let px = (in.uv.x - 0.5) * 2.0 * aspect * scale;
    let py = (in.uv.y - 0.5) * 2.0 * scale;
    let a1 = TAU * fract(u.time * 0.0289);
    let a2 = TAU * fract(u.time * 0.0417);
    let c1 = cos(a1); let s1 = sin(a1);
    let c2 = cos(a2); let s2 = sin(a2);

    let px_per_unit = u.resolution.y / (2.0 * scale);
    var t = -2.6;
    var surf = 0.0;
    var grid = 0.0;
    var hue = 0.0;
    for (var i = 0; i < 48; i = i + 1) {
        let p = vec3<f32>(px, py, t);
        var s = lift(p);
        // rotate mixing the two complex planes, so the torus rolls through itself
        s = vec4<f32>(c1 * s.x - s1 * s.z, s.y, s1 * s.x + c1 * s.z, s.w);
        s = vec4<f32>(s.x, c2 * s.y - s2 * s.w, s.z, s2 * s.y + c2 * s.w);
        let la = length(vec2<f32>(s.x, s.y));
        let lb = length(vec2<f32>(s.z, s.w));
        let d4 = length(vec2<f32>(la - R0, lb - R0));
        let r2 = dot(p, p);
        let conf = (1.0 + r2) * 0.5;
        let pxd = d4 * conf * px_per_unit;
        // past this the sheet adds nothing an eye or an 8-bit target can see
        if (pxd * pxd < 96.0) {
            let g = exp(-pxd * pxd / 12.0);
            let th = atan2(s.y, s.x) / TAU;
            let ph = atan2(s.w, s.z) / TAU;
            let gl = max(gridline(th + u.time * 0.013, 8.0), gridline(ph - u.time * 0.009, 8.0));
            if (g > surf) {
                surf = g;
                hue = th * 0.7 + ph * 0.3 + u.time * 0.004;
            }
            grid = max(grid, g * gl);
        }
        t = t + max(d4 * 0.5, 0.005);
        if (t > 2.6) { break; }
    }

    var rgb = u.accents[0] * 0.05;
    rgb = rgb + grad(hue) * (0.30 * surf);
    rgb = rgb + u.accents[1] * (0.7 * grid);
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.8 + 0.28 * kick);
    rgb = rgb + u.accents[2] * (0.1 * u.treb * grid);
    return vec4<f32>(rgb * u.fade, u.fade);
}
