// native/fourd-24cell: the 24-cell (24 vertices, 96 edges), the self-dual
// regular polychoron — neither a simplex nor a cross polytope — turned in four
// dimensions and seen stereographically as a dense glowing filigree.
//
// The 24-cell's vertices are the 24 roots of the D4 lattice, (+/-1,+/-1,0,0)
// and its permutations, on the unit 3-sphere. Its symmetry is the F4
// reflection group (order 1152), whose simple roots are
//     (1,-1,0,0), (0,1,-1,0), (0,0,1,0), (-1/2,-1/2,-1/2,-1/2).
// A point is folded into the F4 chamber by reflecting across the wall of any
// simple root it is on the wrong side of, until none remains; in the chamber,
// scaled onto the unit 3-sphere, the single edge
// [(1,0,0,-1),(0,1,0,-1)]/sqrt2 stands for all 96 and the vertex
// (1,0,0,-1)/sqrt2 for all 24 (verified against the brute force set).
//
// The music: the mids slide the color through the accents, the kick brightens
// the filigree, the treble flares the vertices. The turn is a double rotation
// on irrational rates, so it never repeats.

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

// Reflect s across the wall whose normal is n, with 2/dot(n,n) = k.
fn refl(s: vec4<f32>, n: vec4<f32>, k: f32) -> vec4<f32> {
    return s - (k * dot(s, n)) * n;
}

// Fold into the F4 fundamental chamber.
const N1: vec4<f32> = vec4<f32>(1.0, -1.0, 0.0, 0.0);
const N2: vec4<f32> = vec4<f32>(0.0, 1.0, -1.0, 0.0);
const N3: vec4<f32> = vec4<f32>(0.0, 0.0, 1.0, 0.0);
const N4: vec4<f32> = vec4<f32>(-0.5, -0.5, -0.5, -0.5);

fn fold(s0: vec4<f32>) -> vec4<f32> {
    var s = s0;
    for (var i = 0; i < 24; i = i + 1) {
        var changed = false;
        var d = dot(s, N1);
        if (d < -1e-5) { s = refl(s, N1, 1.0); changed = true; }
        d = dot(s, N2);
        if (d < -1e-5) { s = refl(s, N2, 1.0); changed = true; }
        d = dot(s, N3);
        if (d < -1e-5) { s = refl(s, N3, 2.0); changed = true; }
        d = dot(s, N4);
        if (d < -1e-5) { s = refl(s, N4, 2.0); changed = true; }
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

// the 24-cell's vertices (+/-1,+/-1,0,0) sit at radius sqrt(2); scaled onto
// the unit 3-sphere the chamber edge and vertex are these, times 1/sqrt(2).
const EDGE_A: vec4<f32> = vec4<f32>(0.7071067812, 0.0, 0.0, -0.7071067812);
const EDGE_B: vec4<f32> = vec4<f32>(0.0, 0.7071067812, 0.0, -0.7071067812);
const VERTEX: vec4<f32> = vec4<f32>(0.7071067812, 0.0, 0.0, -0.7071067812);

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let scale = 0.9 * (1.0 + 0.15 * (u.bass - 0.5));
    let px = (in.uv.x - 0.5) * 2.0 * aspect * scale;
    let py = (in.uv.y - 0.5) * 2.0 * scale;
    let a1 = TAU * fract(u.time * 0.0263);
    let a2 = TAU * fract(u.time * 0.0401);
    let a3 = TAU * fract(u.time * 0.0557);
    let c1 = cos(a1); let s1 = sin(a1);
    let c2 = cos(a2); let s2 = sin(a2);
    let c3 = cos(a3); let s3 = sin(a3);

    let px_per_unit = u.resolution.y / (2.0 * scale);
    var t = -2.8;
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
        let ge = exp(-pxe * pxe / 32.0);
        let gv = exp(-pxv * pxv / 14.0);
        let halo = exp(-pxe * pxe / 500.0);
        if (ge > glow) {
            glow = ge;
            hue = f.x * 0.4 + f.z * 0.5 + u.mid * 0.6 + u.time * 0.005;
        }
        vglow = max(vglow, gv);
        halo_acc = max(halo_acc, halo);
        t = t + max(de * 0.5, 0.004);
        if (t > 2.8) { break; }
    }

    var rgb = u.accents[0] * 0.04;
    rgb = rgb + grad(hue) * (0.9 * glow);
    rgb = rgb + grad(hue) * (0.35 * halo_acc);
    rgb = rgb + u.accents[1] * (0.4 * vglow);
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.78 + 0.3 * kick);
    rgb = rgb + u.accents[2] * (0.1 * u.treb * (glow + vglow));
    return vec4<f32>(rgb * u.fade, u.fade);
}
