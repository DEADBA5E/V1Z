// native/fourd-120cell: the 120-cell (600 vertices, 1200 edges), the grandest
// of the regular polychora — dodecahedral cells, golden ratio throughout —
// turned in four dimensions and seen stereographically as a lace of light.
//
// The 120-cell is the dual of the 600-cell and shares its H4 symmetry, so the
// same four simple roots and the same fold apply. Its 600 vertices are the
// centers of the 600-cell's 600 tetrahedral cells (normalized to the unit
// 3-sphere); in the H4 chamber the single vertex is
//     (0.1350453784, 0.1858740172, 0.3007504775, 0.9256147934)
// and the single edge to (-0.1350453784, 0.1858740172, 0.3007504775,
// 0.9256147934) stands for all 1200 edges (verified against the brute force
// set: the folded distance to that edge equals the distance to all 1200 for
// every point). It is the densest of the family: a fine glowing lace, the
// vertices too many to read singly, the light carried by the threads.
//
// The music: the bass breathes the whole lace in and out, the kick brightens
// it, the treble turns the fine threads to sparks. The turn is a double
// rotation on irrational rates, so it never repeats.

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

// Reflect s across the wall of the unit normal n.
fn refl(s: vec4<f32>, n: vec4<f32>) -> vec4<f32> {
    return s - (2.0 * dot(s, n)) * n;
}

// The four simple roots of H4, unit length (Cholesky of the Gram matrix).
const N1: vec4<f32> = vec4<f32>(1.0, 0.0, 0.0, 0.0);
const N2: vec4<f32> = vec4<f32>(-0.8090169944, 0.5877852523, 0.0, 0.0);
const N3: vec4<f32> = vec4<f32>(0.0, -0.8506508084, 0.5257311121, 0.0);
const N4: vec4<f32> = vec4<f32>(0.0, 0.0, -0.9510565163, 0.3090169944);

fn fold(s0: vec4<f32>) -> vec4<f32> {
    var s = s0;
    for (var i = 0; i < 44; i = i + 1) {
        var changed = false;
        var d = dot(s, N1);
        if (d < -1e-5) { s = refl(s, N1); changed = true; }
        d = dot(s, N2);
        if (d < -1e-5) { s = refl(s, N2); changed = true; }
        d = dot(s, N3);
        if (d < -1e-5) { s = refl(s, N3); changed = true; }
        d = dot(s, N4);
        if (d < -1e-5) { s = refl(s, N4); changed = true; }
        if (!changed) { break; }
    }
    return s;
}

// Distance from p to the segment [a, b] in R^4.
fn seg4(p: vec4<f32>, a: vec4<f32>, b: vec4<f32>) -> f32 {
    let d = b - a;
    let t = clamp(dot(p - a, d) / dot(d, d), 0.0, 1.0);
    return length(p - a - t * d);
}

const VERTEX: vec4<f32> = vec4<f32>(0.1350453784, 0.1858740172, 0.3007504775, 0.9256147934);
const EDGE_A: vec4<f32> = VERTEX;
const EDGE_B: vec4<f32> = vec4<f32>(-0.1350453784, 0.1858740172, 0.3007504775, 0.9256147934);

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let scale = 1.15 * (1.0 + 0.15 * (u.bass - 0.5));
    let px = (in.uv.x - 0.5) * 2.0 * aspect * scale;
    let py = (in.uv.y - 0.5) * 2.0 * scale;
    let a1 = TAU * fract(u.time * 0.0173);
    let a2 = TAU * fract(u.time * 0.0299);
    let a3 = TAU * fract(u.time * 0.0437);
    let c1 = cos(a1); let s1 = sin(a1);
    let c2 = cos(a2); let s2 = sin(a2);
    let c3 = cos(a3); let s3 = sin(a3);

    let px_per_unit = u.resolution.y / (2.0 * scale);
    var t = -3.0;
    var glow = 0.0;
    var vglow = 0.0;
    var halo_acc = 0.0;
    var hue = 0.0;
    for (var i = 0; i < 44; i = i + 1) {
        let p = vec3<f32>(px, py, t);
        var s = lift(p);
        s = vec4<f32>(c1 * s.x - s1 * s.w, s.y, s.z, s1 * s.x + c1 * s.w);
        s = vec4<f32>(s.x, c2 * s.y - s2 * s.w, s.z, s2 * s.y + c2 * s.w);
        s = vec4<f32>(s.x, s.y, c3 * s.z - s3 * s.w, s3 * s.z + c3 * s.w);
        let f = fold(s);
        let de = seg4(f, EDGE_A, EDGE_B);
        let dv = length(f - VERTEX);
        let r2 = dot(p, p);
        let conf = (1.0 + r2) * 0.5;
        let pxe = de * conf * px_per_unit;
        let pxv = dv * conf * px_per_unit;
        let ge = exp(-pxe * pxe / 24.0);
        let gv = exp(-pxv * pxv / 11.0);
        let halo = exp(-pxe * pxe / 440.0);
        if (ge > glow) {
            glow = ge;
            hue = f.y * 0.618 + f.z * 0.382 + u.time * 0.003;
        }
        vglow = max(vglow, gv);
        halo_acc = max(halo_acc, halo);
        t = t + max(de * 0.5, 0.004);
        if (t > 3.0) { break; }
    }

    var rgb = u.accents[0] * 0.04;
    rgb = rgb + grad(hue) * (0.95 * glow);
    rgb = rgb + grad(hue) * (0.35 * halo_acc);
    rgb = rgb + u.accents[1] * (0.3 * vglow);
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.74 + 0.34 * kick);
    rgb = rgb + u.accents[2] * (0.16 * u.treb * glow);
    return vec4<f32>(rgb * u.fade, u.fade);
}
