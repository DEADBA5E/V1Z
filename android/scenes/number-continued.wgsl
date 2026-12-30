// native/number-continued: the continued fractions of every number in [0,1],
// read straight down the columns. Each column x holds its partial quotients
// a1, a2, ... — a_k = floor(1 / T^k(x)) for the Gauss map T(x) = 1/x mod 1 —
// stacked as horizontal bands, coloured by how large the quotient is. It is
// the real, computed continued-fraction expansion of x, self-similar under the
// Gauss map, turning slowly.

const K: f32 = 9.0; // how many partial quotients are stacked

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // centre on (0.5, 0.5) and turn slowly
    let ca = cos(u.time * 0.03);
    let sa = sin(u.time * 0.03);
    let q = vec2<f32>(ca * p.x + sa * p.y, -sa * p.x + ca * p.y);
    let x = clamp(q.x + 0.5, 0.004, 0.996);
    let y = clamp(q.y + 0.5, 0.0, 1.0);

    // which quotient band this row shows, and where in it
    let k = floor(y * K);
    let band = fract(y * K);

    // iterate the Gauss map k times
    var v = x;
    for (var i: i32 = 0; i < 16; i = i + 1) {
        if (f32(i) >= k) {
            break;
        }
        v = fract(1.0 / v);
        if (v < 0.004) {
            v = 0.004;
        }
    }
    let a = floor(1.0 / v); // the partial quotient, >= 1

    // large quotients are rare and bright: they are the numbers close to
    // rationals, and they speckle the bands like stars
    let la = log2(a);
    let col = gradient(la / 2.5);
    let bright = 0.45 + 0.55 * smoothstep(0.0, 8.0, la);
    // a hairline between bands so the rows read
    let sep = smoothstep(0.0, 0.05, band) * smoothstep(1.0, 0.95, band);
    var rgb = u.accents[0] * 0.04;
    rgb = rgb + col * (bright * (0.35 + 0.65 * sep));
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
