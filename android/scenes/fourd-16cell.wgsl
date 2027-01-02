// native/fourd-16cell: the 4-orthoplex (8 vertices, 24 edges), the cross
// polytope — the tesseract's dual — turning in four dimensions and seen
// stereographically as a glowing star of beams between eight points.
//
// The 16-cell's vertices are the eight sign vectors +/-e_i on the unit
// 3-sphere, and its edges join every pair that is not antipodal. It shares
// the hyperoctahedral symmetry of the tesseract, so the same fold applies:
// sort |s| descending puts any point in the fundamental chamber, where the
// edge [(1,0,0,0),(0,1,0,0)] stands for all 24 (verified against the brute
// force set). The vertices of the chamber are the single point (1,0,0,0).
//
// Where the tesseract reads as a box within a box, the 16-cell reads as eight
// stars joined by sharp beams: the projection is sparser and the vertices are
// the show, flaring with the treble. The turn is a double rotation on
// irrational rates, so it never repeats.

const TAU: f32 = 6.283185307179586;

// A smooth color cycling through the three accents.
fn grad(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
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

const EDGE_A: vec4<f32> = vec4<f32>(1.0, 0.0, 0.0, 0.0);
const EDGE_B: vec4<f32> = vec4<f32>(0.0, 1.0, 0.0, 0.0);
const VERTEX: vec4<f32> = vec4<f32>(1.0, 0.0, 0.0, 0.0);

// Rotate (x,w), then (y,w), then (z,w): a full 4D turn.
fn turned(v: vec4<f32>, c1: f32, s1: f32, c2: f32, s2: f32, c3: f32, s3: f32) -> vec4<f32> {
    var s = vec4<f32>(c1 * v.x - s1 * v.w, v.y, v.z, s1 * v.x + c1 * v.w);
    s = vec4<f32>(s.x, c2 * s.y - s2 * s.w, s.z, s2 * s.y + c2 * s.w);
    return vec4<f32>(s.x, s.y, c3 * s.z - s3 * s.w, s3 * s.z + c3 * s.w);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let scale = 1.6 * (1.0 + 0.15 * (u.bass - 0.5));
    let px = (in.uv.x - 0.5) * 2.0 * aspect * scale;
    let py = (in.uv.y - 0.5) * 2.0 * scale;
    let a1 = TAU * fract(u.time * 0.0237);
    let a2 = TAU * fract(u.time * 0.0379);
    let a3 = TAU * fract(u.time * 0.0521);
    let c1 = cos(a1); let s1 = sin(a1);
    let c2 = cos(a2); let s2 = sin(a2);
    let c3 = cos(a3); let s3 = sin(a3);

    let px_per_unit = u.resolution.y / (2.0 * scale);
    var t = -2.6;
    // squared distances on the screen, in pixels: the nearest the ray comes
    var near_edge = 1e18;
    var near_vertex = 1e18;
    var hue = 0.0;
    // the turn is linear, so its columns are all a step needs: a point of the ray
    // lifts to (2 p, r2 - 1) / (1 + r2), and only its depth t changes on the way
    let turn_x = turned(vec4<f32>(1.0, 0.0, 0.0, 0.0), c1, s1, c2, s2, c3, s3);
    let turn_y = turned(vec4<f32>(0.0, 1.0, 0.0, 0.0), c1, s1, c2, s2, c3, s3);
    let turn_z = 2.0 * turned(vec4<f32>(0.0, 0.0, 1.0, 0.0), c1, s1, c2, s2, c3, s3);
    let pole = turned(vec4<f32>(0.0, 0.0, 0.0, 1.0), c1, s1, c2, s2, c3, s3);
    let across = 2.0 * (px * turn_x + py * turn_y);
    let flat2 = px * px + py * py;
    for (var i = 0; i < 44; i = i + 1) {
        let r2 = flat2 + t * t;
        let s = (across + t * turn_z + (r2 - 1.0) * pole) / (1.0 + r2);
        let f = fold(s);
        let de = seg4(f, EDGE_A, EDGE_B);
        let dv = length(f - VERTEX);
        let conf = (1.0 + r2) * 0.5;
        let pxe = de * conf * px_per_unit;
        let pxv = dv * conf * px_per_unit;
        if (pxe * pxe < near_edge) {
            near_edge = pxe * pxe;
            hue = f.y * 0.5 + f.z * 0.3 + u.time * 0.011;
        }
        near_vertex = min(near_vertex, pxv * pxv);
        t = t + max(de * 0.5, 0.004);
        if (t > 2.6) { break; }
    }
    let glow = exp(-near_edge / 36.0);
    let vglow = exp(-near_vertex / 16.0);
    let halo_acc = exp(-near_edge / 500.0);

    // beams in the cool accents, the eight vertices flaring hot
    var rgb = u.accents[0] * 0.06;
    rgb = rgb + grad(hue) * (0.85 * glow);
    rgb = rgb + grad(hue) * (0.35 * halo_acc);
    rgb = rgb + u.accents[1] * (0.55 * vglow);
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.8 + 0.28 * kick);
    rgb = rgb + u.accents[2] * (0.2 * u.treb * vglow);
    return vec4<f32>(rgb * u.fade, u.fade);
}
