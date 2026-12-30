// native/field-iron: iron filings round a bar magnet. Every grain is a short
// dash lying along its own field line — the circles through the two poles —
// and the dashes line up into chains, denser and brighter where the field is
// strong (near the poles), exactly how filings behave. The magnet turns
// slowly and the bass makes the filings jump toward it.
//
// A field line of the 2D dipole (poles at +-a on the x-axis) is a circle
// through both poles: centre (0, c), radius R = sqrt(a^2 + c^2), parametrized
// by the angle alpha, point (R cos alpha, c + R sin alpha), tangent
// (-sin alpha, cos alpha). The field strength along it is
// | (g - a)/|g - a|^2 - (g + a)/|g + a|^2 |. A grain sits at one (c, alpha)
// and points along the tangent; grains on one circle chain together.

const TAU: f32 = 6.283185307179586;

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

fn segdist(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-8), 0.0, 1.0);
    return length(p - (a + ab * t));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // The magnet's local frame: it turns slowly, poles at +-a on the local x-axis.
    let ang = u.time * 0.09;
    let ca = cos(ang);
    let sa = sin(ang);
    let lp = vec2<f32>(ca * p.x + sa * p.y, -sa * p.x + ca * p.y); // rotate into local frame
    let a = 0.26;

    // the magnet body: a dark bar between the poles
    var rgb = u.accents[0] * 0.05;
    let inbody = abs(lp.x) < a && abs(lp.y) < 0.045;
    if (inbody) {
        // a bar, darker than the field, with a faint sheen
        let sheen = 1.0 - abs(lp.y) / 0.045;
        rgb = u.accents[0] * 0.02 + u.accents[2] * (0.12 * sheen * sheen);
        let kick = exp(-6.0 * fract(u.beat));
        rgb = rgb * (0.9 + 0.25 * kick);
        return vec4<f32>(rgb * u.fade, u.fade);
    }

    // field-line parameters of this pixel
    let y = lp.y;
    let x = lp.x;
    let c = clamp((x * x + y * y - a * a) / (2.0 * max(abs(y), 1e-3)), -2.6, 2.6);
    let rr = sqrt(a * a + c * c);
    let alpha = atan2(y - c, x);

    // grain lattice in (c, alpha) space; a grain's dash length rides the field
    let dc = 0.085;
    let da = 0.22;
    let m0 = floor(c / dc);
    let n0 = floor(alpha / da);

    var glow = 0.0;
    for (var i: i32 = -1; i <= 1; i = i + 1) {
        for (var j: i32 = -1; j <= 1; j = j + 1) {
            let m = m0 + f32(i);
            let n = n0 + f32(j);
            let cc = (m + (hash2(vec2<f32>(m, n)) - 0.5)) * dc;
            let aa = (n + (hash2(vec2<f32>(m, n + 37.0)) - 0.5)) * da;
            let rr2 = sqrt(a * a + cc * cc);
            let g = vec2<f32>(rr2 * cos(aa), cc + rr2 * sin(aa));
            let t = vec2<f32>(-sin(aa), cos(aa));
            // field strength at the grain (filings cluster where it is strong)
            let gpa = g - vec2<f32>(a, 0.0);
            let gma = g + vec2<f32>(a, 0.0);
            let e = length(gpa / max(dot(gpa, gpa), 1e-4) - gma / max(dot(gma, gma), 1e-4));
            let strong = clamp(e * 0.09, 0.0, 1.0);
            // dash length follows the arc spacing so chains stay connected
            let len = rr2 * da * (0.45 + 0.4 * strong);
            // the bass makes the filings jump toward the magnet
            let pull = 0.004 * u.bass * sin(u.time * 31.0 + m * 7.0 + n * 13.0);
            let g2 = g - normalize(g) * pull;
            let d = segdist(lp, g2 - t * len * 0.5, g2 + t * len * 0.5);
            let thick = 0.0045;
            glow = glow + exp(-d * d / (thick * thick)) * (0.35 + 1.2 * strong);
        }
    }

    rgb = u.accents[0] * 0.05;
    rgb += (u.accents[1] * 0.7 + u.accents[2] * 0.5) * glow;
    // bright caps at the poles
    let cap = exp(-dot(lp - vec2<f32>(a, 0.0), lp - vec2<f32>(a, 0.0)) * 400.0)
        + exp(-dot(lp + vec2<f32>(a, 0.0), lp + vec2<f32>(a, 0.0)) * 400.0);
    rgb += u.accents[1] * cap * 1.2;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.14 * kick);
    rgb = rgb + u.accents[2] * (0.05 * u.treb);

    return vec4<f32>(rgb * u.fade, u.fade);
}
