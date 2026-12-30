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

// The inverse stereographic projection R^3 -> S^3.
fn lift(p: vec3<f32>) -> vec4<f32> {
    let r2 = dot(p, p);
    let d = 1.0 / (1.0 + r2);
    return vec4<f32>(2.0 * p * d, (r2 - 1.0) * d);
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
    var glow = 0.0;
    var vglow = 0.0;
    var halo_acc = 0.0;
    var hue = 0.0;
    for (var i = 0; i < 40; i = i + 1) {
        let p = vec3<f32>(px, py, t);
        var s = lift(p);
        s = vec4<f32>(c1 * s.x - s1 * s.w, s.y, s.z, s1 * s.x + c1 * s.w);
        s = vec4<f32>(s.x, c2 * s.y - s2 * s.w, s.z, s2 * s.y + c2 * s.w);
        s = vec4<f32>(s.x, s.y, c3 * s.z - s3 * s.w, s3 * s.z + c3 * s.w);
        let dd = dist5(s);
        let de = dd.x;
        let dv = dd.y;
        let r2 = dot(p, p);
        let conf = (1.0 + r2) * 0.5;
        let pxe = de * conf * px_per_unit;
        let pxv = dv * conf * px_per_unit;
        let ge = exp(-pxe * pxe / 60.0);
        let gv = exp(-pxv * pxv / 40.0);
        let halo = exp(-pxe * pxe / 900.0);
        if (ge > glow) {
            glow = ge;
            hue = s.x * 0.3 + s.z * 0.5 + u.time * 0.006;
        }
        vglow = max(vglow, gv);
        halo_acc = max(halo_acc, halo);
        t = t + max(de * 0.5, 0.004);
        if (t > 2.2) { break; }
    }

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
