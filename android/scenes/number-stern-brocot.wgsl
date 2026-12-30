// native/number-stern-brocot: the Stern-Brocot tree, laid out flat — every
// reduced fraction p/q as a point at (p/q, y(q)) with the denominator spread
// on a log scale down the frame, so the tree's two halves (0/1 and 1/1) sit
// at the top and each fraction's mediant children fill in beneath it, denser
// the deeper it goes, down to q = 64. A pixel finds its fraction exactly:
// q from its height, p = round(x q), kept only when coprime. The whole tree
// turns slowly.

const QMAX: f32 = 64.0;
const LOGQ: f32 = 6.0; // log2(QMAX)

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn gcd(a: i32, b: i32) -> i32 {
    var x = abs(a);
    var y = abs(b);
    for (var i: i32 = 0; i < 64; i = i + 1) {
        if (y == 0) {
            break;
        }
        let t = x % y;
        x = y;
        y = t;
    }
    return x;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let ca = cos(u.time * 0.03);
    let sa = sin(u.time * 0.03);
    let q = vec2<f32>(ca * p.x + sa * p.y, -sa * p.x + ca * p.y);
    let xx = clamp(q.x * 1.1 + 0.5, 0.0, 1.0);
    let yy = clamp(q.y * 1.1 + 0.5, 0.0, 1.0);

    var best_g: f32 = 0.0;
    var best_c: vec3<f32> = vec3<f32>(0.0);
    // height -> denominator: yy = 1 - log2(q)/LOGQ, spread so the dense
    // bottom rows are not crushed into a sliver
    let q0 = clamp(round(exp2((1.0 - yy) * LOGQ)), 1.0, QMAX);
    for (var d: i32 = -1; d <= 1; d = d + 1) {
        let qc = clamp(q0 + f32(d), 1.0, QMAX);
        var pp = round(xx * qc);
        pp = clamp(pp, 0.0, qc);
        let pi = i32(pp);
        let qi = i32(qc);
        if (gcd(pi, qi) != 1) {
            continue;
        }
        let px = pp / qc;
        let py = 1.0 - log2(qc) / LOGQ;
        // distance in pixels; the glow is wide and bright, so the dense lower
        // rows merge into a shining wedge while the small fractions stay
        // sharp points — the Farey triangle, not fog
        let dx = (xx - px) * 1280.0;
        let dy = (yy - py) * 720.0;
        let d2 = dx * dx + dy * dy;
        let g = exp(-d2 * 0.006);
        if (g > best_g) {
            best_g = g;
            // colour by the denominator, one smooth turn through the accents
            best_c = gradient(log2(qc) / LOGQ);
        }
    }

    var rgb = u.accents[0] * 0.03;
    rgb = rgb + best_c * (best_g * 1.15);
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
