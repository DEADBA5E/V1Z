// native/fourd-5cell: the pentachoron, the 4-simplex (5 vertices, 10 edges) —
// the simplest regular polychoron, a tetrahedron's four-dimensional kin —
// turned in four dimensions and seen stereographically as five bright nodes
// joined by ten glowing arcs.
//
// The 5-cell's five vertices are five points of the unit 3-sphere all an
// equal distance apart (mutual dot product -1/4):
//     (1,0,0,0) and the four (-1/4, +/-c, +/-c, +/-c) with c = sqrt(5)/4,
// one sign each. Every pair is joined by an edge, so the ten edges are
// written out and the distance to each measured directly: no fold is needed
// for a polyhedron this small. The vertices are the show — the treble lights
// them — and the ten arcs are delicate threads between them.
//
// The turn is a double rotation on irrational rates, so it never repeats.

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

// Distance from p to the segment [a, b] in R^4.
fn seg4(p: vec4<f32>, a: vec4<f32>, b: vec4<f32>) -> f32 {
    let d = b - a;
    let t = clamp(dot(p - a, d) / dot(d, d), 0.0, 1.0);
    return length(p - a - t * d);
}

// The five vertices of the 5-cell (unit radius).
const V0: vec4<f32> = vec4<f32>(1.0, 0.0, 0.0, 0.0);
const V1: vec4<f32> = vec4<f32>(-0.25, 0.559016994, 0.559016994, 0.559016994);
const V2: vec4<f32> = vec4<f32>(-0.25, 0.559016994, -0.559016994, -0.559016994);
const V3: vec4<f32> = vec4<f32>(-0.25, -0.559016994, 0.559016994, -0.559016994);
const V4: vec4<f32> = vec4<f32>(-0.25, -0.559016994, -0.559016994, 0.559016994);

// Distance from s to the nearest of the 5-cell's ten edges, and to the
// nearest vertex.
fn dist5(s: vec4<f32>) -> vec2<f32> {
    var de = min(
        min(seg4(s, V0, V1), seg4(s, V0, V2)),
        min(seg4(s, V0, V3), seg4(s, V0, V4))
    );
    de = min(
        de,
        min(
            min(seg4(s, V1, V2), seg4(s, V1, V3)),
            min(seg4(s, V1, V4), seg4(s, V2, V3))
        )
    );
    de = min(de, min(seg4(s, V2, V4), seg4(s, V3, V4)));
    let dv = min(
        min(length(s - V0), length(s - V1)),
        min(length(s - V2), min(length(s - V3), length(s - V4)))
    );
    return vec2<f32>(de, dv);
}

// Rotate (x,w), then (y,w), then (z,w): a full 4D turn.
fn turned(v: vec4<f32>, c1: f32, s1: f32, c2: f32, s2: f32, c3: f32, s3: f32) -> vec4<f32> {
    var s = vec4<f32>(c1 * v.x - s1 * v.w, v.y, v.z, s1 * v.x + c1 * v.w);
    s = vec4<f32>(s.x, c2 * s.y - s2 * s.w, s.z, s2 * s.y + c2 * s.w);
    return vec4<f32>(s.x, s.y, c3 * s.z - s3 * s.w, s3 * s.z + c3 * s.w);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let scale = 0.72 * (1.0 + 0.15 * (u.bass - 0.5));
    let px = (in.uv.x - 0.5) * 2.0 * aspect * scale;
    let py = (in.uv.y - 0.5) * 2.0 * scale;
    let a1 = TAU * fract(u.time * 0.0191);
    let a2 = TAU * fract(u.time * 0.0343);
    let a3 = TAU * fract(u.time * 0.0479);
    let c1 = cos(a1); let s1 = sin(a1);
    let c2 = cos(a2); let s2 = sin(a2);
    let c3 = cos(a3); let s3 = sin(a3);

    let px_per_unit = u.resolution.y / (2.0 * scale);
    var t = -2.2;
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
    for (var i = 0; i < 40; i = i + 1) {
        let r2 = flat2 + t * t;
        let s = (across + t * turn_z + (r2 - 1.0) * pole) / (1.0 + r2);
        let dd = dist5(s);
        let de = dd.x;
        let dv = dd.y;
        let conf = (1.0 + r2) * 0.5;
        let pxe = de * conf * px_per_unit;
        let pxv = dv * conf * px_per_unit;
        if (pxe * pxe < near_edge) {
            near_edge = pxe * pxe;
            hue = s.x * 0.3 + s.z * 0.5 + u.time * 0.006;
        }
        near_vertex = min(near_vertex, pxv * pxv);
        t = t + max(de * 0.5, 0.004);
        if (t > 2.2) { break; }
    }
    let glow = exp(-near_edge / 60.0);
    let vglow = exp(-near_vertex / 40.0);
    let halo_acc = exp(-near_edge / 900.0);

    // five bright nodes and ten fine threads
    var rgb = u.accents[0] * 0.07;
    rgb = rgb + grad(hue) * (0.95 * glow);
    rgb = rgb + grad(hue) * (0.4 * halo_acc);
    rgb = rgb + u.accents[2] * (0.75 * vglow);
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.82 + 0.26 * kick);
    rgb = rgb + u.accents[1] * (0.1 * u.mid * glow);
    return vec4<f32>(rgb * u.fade, u.fade);
}
