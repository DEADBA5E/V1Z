// native/terrain-contour: a topographic map of a magnetic dipole's field.
//
// The height field is the scalar potential of a magnetic dipole — two poles,
// one north and one south — each falling off as 1/r, so the equipotential lines
// are the contour lines a surveyor would draw around the magnet's two ends.
// Drawn as a dark sheet with each contour line glowing in the colour of its
// elevation, so the field's shape is the picture itself. The two poles drift on
// incommensurable orbits so the field never returns, the bass widens their
// swing, the treble draws the contours finer, and a kick brightens the lines.
// Near each pole the contours crowd infinitely, so they are faded out there
// instead of aliasing.

fn hash(p: vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    let q = p3 + dot(p3, p3.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn palette(t: f32) -> vec3<f32> {
    let x = clamp(t, 0.0, 1.0) * 2.0;
    if (x < 1.0) {
        return mix(u.accents[0], u.accents[1], smoothstep(0.0, 1.0, x));
    }
    return mix(u.accents[1], u.accents[2], smoothstep(0.0, 1.0, x - 1.0));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let uv = in.uv;
    let p = (uv - 0.5) * vec2<f32>(aspect * 1.6, 1.6);

    let t = u.time;
    // the two poles, drifting on incommensurable orbits; the bass widens them
    let swing = 0.4 + 1.2 * u.bass;
    let p1 = vec2<f32>(-0.48 + 0.17 * swing * sin(t * 0.11), 0.22 + 0.15 * swing * cos(t * 0.071));
    let p2 = vec2<f32>(0.48 + 0.17 * swing * sin(t * 0.089 + 2.0), -0.22 + 0.15 * swing * cos(t * 0.053 + 1.0));

    // the dipole potential, clamped a small distance from each pole
    let r1 = max(length(p - p1), 0.05);
    let r2 = max(length(p - p2), 0.05);
    let h = 0.45 / r1 - 0.45 / r2;

    // elevation, clamped to a readable range
    let elev = clamp(h * 0.2 + 0.5, 0.0, 1.0);

    // contour lines at every level; the treble draws them finer
    let density = 1.2 + 1.4 * u.treb;
    let f = fract(h * density);
    let width = 0.1;
    let line = (1.0 - smoothstep(0.0, width, f)) + (1.0 - smoothstep(0.0, width, 1.0 - f));

    // near the poles the contours crowd; fade them out before they alias
    let near = 1.0 - smoothstep(0.15, 0.5, r1 + r2);

    // a near-black sheet, each contour line glowing in its elevation's colour
    let sheet = u.accents[1] * 0.03;
    let linecol = palette(elev) * (0.7 + 0.8 * elev);
    var rgb = sheet;
    rgb = mix(rgb, linecol, clamp(line, 0.0, 1.0) * (1.0 - near) * 0.95);

    // a soft halo around the lines lifts them off the sheet
    let halo = (1.0 - smoothstep(0.0, 0.3, f)) + (1.0 - smoothstep(0.0, 0.3, 1.0 - f));
    rgb += linecol * (0.25 * halo * (1.0 - near));

    // a kick brightens the lines
    let kick = exp(-5.0 * fract(u.beat));
    rgb = rgb * (1.0 + 0.2 * kick);

    let g = pow(max(rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(g * u.fade, u.fade);
}
