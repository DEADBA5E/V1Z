// native/fourd-600cell: the 600-cell (120 vertices, 720 edges), the icosahedral
// regular polychoron built on the golden ratio, turned in four dimensions and
// seen stereographically as a dense glowing constellation of fine threads.
//
// The 600-cell's 120 vertices are the 120 unit icosians (the binary
// icosahedral group) on the unit 3-sphere. Its symmetry is the H4 reflection
// group (order 14400), whose simple roots are four unit vectors realizing the
// Gram matrix of the [5,3,3] Coxeter diagram (Cholesky of the Gram matrix); a
// point is folded into the H4 chamber by reflecting across any simple root it
// is on the wrong side of, until none remains. In the chamber the single
// vertex is (0,0,0,1) and the single edge [(0,0,0,1),(0,0,sin36,cos36)]
// stands for all 720 edges (verified against the brute force set: the folded
// distance to that edge equals the distance to all 720 for every point).
//
// The music: the kick swells the constellation, the mids shift its color, the
// treble sparks the vertices. The turn is a double rotation on irrational
// rates, so it never repeats.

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
    for (var i = 0; i < 28; i = i + 1) {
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

const VERTEX: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, 1.0);
const EDGE_A: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, 1.0);
const EDGE_B: vec4<f32> = vec4<f32>(0.0, 0.0, 0.5877852523, 0.8090169944);

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let scale = 1.1 * (1.0 + 0.15 * (u.bass - 0.5));
    let px = (in.uv.x - 0.5) * 2.0 * aspect * scale;
    let py = (in.uv.y - 0.5) * 2.0 * scale;
    let a1 = TAU * fract(u.time * 0.0217);
    let a2 = TAU * fract(u.time * 0.0353);
    let a3 = TAU * fract(u.time * 0.0481);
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
        let ge = exp(-pxe * pxe / 28.0);
        let gv = exp(-pxv * pxv / 12.0);
        let halo = exp(-pxe * pxe / 460.0);
        if (ge > glow) {
            glow = ge;
            hue = f.x * 0.618 + f.y * 0.382 + f.z * 0.5 + u.mid * 0.3;
        }
        vglow = max(vglow, gv);
        halo_acc = max(halo_acc, halo);
        t = t + max(de * 0.5, 0.004);
        if (t > 2.8) { break; }
    }

    var rgb = u.accents[0] * 0.04;
    rgb = rgb + grad(hue + u.time * 0.004) * (0.9 * glow);
    rgb = rgb + grad(hue) * (0.35 * halo_acc);
    rgb = rgb + u.accents[1] * (0.35 * vglow);
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.76 + 0.32 * kick);
    rgb = rgb + u.accents[2] * (0.14 * u.treb * (glow + vglow));
    return vec4<f32>(rgb * u.fade, u.fade);
}
