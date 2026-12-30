// native/fourd-tesseract: the 4-cube (16 vertices, 32 edges) turned in four
// dimensions and seen through a stereographic projection, its edges glowing.
//
// The tesseract sits on the unit 3-sphere S^3. A screen pixel, under an
// orthographic camera along z, is a ray (x, y, t); each point on the ray
// lifts back to S^3 by the inverse stereographic map
//     s = (2P, |P|^2 - 1) / (|P|^2 + 1),
// is turned in R^4, and its distance to the edge set is measured there as a
// chord. Stereographic projection is conformal with scale (1 + |P|^2) / 2, so
// that chord distance, times the scale, is the true distance from P to the
// projected edge in R^3: the ray is marched by it (sphere tracing) and the
// closest approach lights the pixel. Every chord of the 4-cube projects to a
// circular arc in R^3, so the edges read as round, glowing arcs that swell and
// sweep as the cube turns.
//
// The fold keeps it cheap: the cube's edges are one orbit of the
// hyperoctahedral group (permute the axes, flip their signs), whose
// fundamental chamber is x1 >= x2 >= x3 >= x4 >= 0. Sorting |s| descending
// folds any point into the chamber, where the single edge
// [(1,1,1,1),(1,1,1,-1)]/2 stands for all 32 (verified against the brute
// force edge set).
//
// The music: the kick brightens the arcs and pushes them toward the hot
// accent, the bass breathes the projection in and out, the treble flares the
// vertices. The turn is a double rotation in the (x,w) and (y,w) planes on
// irrational, incommensurate rates, so it never repeats and never starts over.

const TAU: f32 = 6.283185307179586;
const SQRT2: f32 = 1.4142135623730951;

// A smooth color cycling through the three accents.
fn grad(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The inverse stereographic projection R^3 -> S^3, from the pole on the 4th axis.
fn lift(p: vec3<f32>) -> vec4<f32> {
    let r2 = dot(p, p);
    let d = 1.0 / (1.0 + r2);
    return vec4<f32>(2.0 * p * d, (r2 - 1.0) * d);
}

// Fold into the hyperoctahedral chamber: sort |s| descending.
fn fold(s: vec4<f32>) -> vec4<f32> {
    var v = abs(s);
    if (v.x < v.y) { let t = v.x; v.x = v.y; v.y = t; }
    if (v.z < v.w) { let t = v.z; v.z = v.w; v.w = t; }
    if (v.x < v.z) { let t = v.x; v.x = v.z; v.z = t; }
    if (v.y < v.w) { let t = v.y; v.y = v.w; v.w = t; }
    if (v.y < v.z) { let t = v.y; v.y = v.z; v.z = t; }
    return v;
}

// Distance from p to the segment [a, b] in R^4.
fn seg4(p: vec4<f32>, a: vec4<f32>, b: vec4<f32>) -> f32 {
    let d = b - a;
    let t = clamp(dot(p - a, d) / dot(d, d), 0.0, 1.0);
    return length(p - a - t * d);
}

// The canonical edge and vertex of the chamber, and their chord distances.
const EDGE_A: vec4<f32> = vec4<f32>(0.5, 0.5, 0.5, 0.5);
const EDGE_B: vec4<f32> = vec4<f32>(0.5, 0.5, 0.5, -0.5);
const VERTEX: vec4<f32> = vec4<f32>(0.5, 0.5, 0.5, 0.5);

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // the projection breathes with the bass
    let scale = 0.95 * (1.0 + 0.15 * (u.bass - 0.5));
    let px = (in.uv.x - 0.5) * 2.0 * aspect * scale;
    let py = (in.uv.y - 0.5) * 2.0 * scale;
    // a double rotation in the (x,w) and (y,w) planes on irrational rates
    let a1 = TAU * fract(u.time * 0.0317);
    let a2 = TAU * fract(u.time * 0.0443);
    let a3 = TAU * fract(u.time * 0.0597);
    let c1 = cos(a1); let s1 = sin(a1);
    let c2 = cos(a2); let s2 = sin(a2);
    let c3 = cos(a3); let s3 = sin(a3);

    let px_per_unit = u.resolution.y / (2.0 * scale);
    var t = -2.4;
    var glow = 0.0;
    var vglow = 0.0;
    var halo_acc = 0.0;
    var edge_hue = 0.0;
    for (var i = 0; i < 44; i = i + 1) {
        let p = vec3<f32>(px, py, t);
        var s = lift(p);
        // rotate (x,w), then (y,w), then (z,w): a full 4D turn
        s = vec4<f32>(c1 * s.x - s1 * s.w, s.y, s.z, s1 * s.x + c1 * s.w);
        s = vec4<f32>(s.x, c2 * s.y - s2 * s.w, s.z, s2 * s.y + c2 * s.w);
        s = vec4<f32>(s.x, s.y, c3 * s.z - s3 * s.w, s3 * s.z + c3 * s.w);
        let f = fold(s);
        let de = seg4(f, EDGE_A, EDGE_B);
        let dv = length(f - VERTEX);
        // the conformal scale turns the chord distance into R^3 distance
        let r2 = dot(p, p);
        let conf = (1.0 + r2) * 0.5;
        let pxe = de * conf * px_per_unit;
        let pxv = dv * conf * px_per_unit;
        let ge = exp(-pxe * pxe / 36.0);
        let halo = exp(-pxe * pxe / 500.0);
        let gv = exp(-pxv * pxv / 16.0);
        if (ge > glow) {
            glow = ge;
            edge_hue = f.x * 0.71 + f.y * 0.41 + f.z * 0.23;
        }
        vglow = max(vglow, gv);
        halo_acc = max(halo_acc, halo);
        t = t + max(de * 0.5, 0.004);
        if (t > 2.4) { break; }
    }

    // the arcs, colored by where they sit in the fold; the vertices flare,
    // and a soft halo lifts the whole figure off the dark
    var rgb = u.accents[0] * 0.06;
    rgb = rgb + grad(edge_hue + u.time * 0.0071) * (0.9 * glow);
    rgb = rgb + grad(edge_hue) * (0.35 * halo_acc);
    rgb = rgb + u.accents[1] * (0.5 * vglow);
    // a kick on the beat brightens the arcs, felt not flashed
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.78 + 0.30 * kick) + u.accents[1] * (0.20 * kick * glow);
    // the treble flares the vertices
    rgb = rgb + u.accents[2] * (0.12 * u.treb * vglow);
    return vec4<f32>(rgb * u.fade, u.fade);
}
