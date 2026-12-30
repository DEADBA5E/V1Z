// native/complex-newton: Newton's method basins for a degree-5 polynomial whose five roots
// drift on incommensurable orbits. Newton step z -> z - p(z)/p'(z) = z - 1/sum_k 1/(z-r_k)
// (the logarithmic derivative sums the pole residues), iterated until it falls into a root's
// basin. Each basin is one accent-derived color; brightness runs from bright at the root to dim
// at the fractal basin boundary, where the three accents meet in the Newton fractal. The roots
// slide with the time and the kick perturbs them, so the basins and their boundaries deform
// forever. The boundary's detail is a genuine Julia-type fractal, kept to 26 steps.

const MAX: i32 = 26;
const TAU: f32 = 6.283185307179586;
const LN2: f32 = 0.6931471805599453;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn basin_color(k: i32) -> vec3<f32> {
    if (k == 3) {
        return mix(u.accents[0], u.accents[1], 0.5);
    }
    if (k == 4) {
        return mix(u.accents[1], u.accents[2], 0.5);
    }
    return u.accents[clamp(k, 0, 2)];
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let x = (in.uv.x - 0.5) * aspect;
    let y = 0.5 - in.uv.y;
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));
    let perturb = 1.0 + 0.1 * kick;

    var roots: array<vec2<f32>, 5>;
    for (var k = 0; k < 5; k = k + 1) {
        let kf = f32(k);
        let ang = 0.55 + kf * 1.25664 + t * (0.045 + 0.013 * kf);
        let rad = (0.40 + 0.15 * sin(t * 0.23 + kf * 2.4)) * perturb;
        roots[k] = vec2<f32>(rad * cos(ang) + 0.06 * sin(t * 0.08 + kf),
                             rad * sin(ang) + 0.06 * cos(t * 0.06 + kf));
    }

    var zx = x * 1.6;
    var zy = y * 1.6;
    let tol = 1e-4;
    var result = -1;
    var sm = 0.0;
    for (var n = 0; n < MAX; n = n + 1) {
        var dr = 0.0;
        var di = 0.0;
        for (var k = 0; k < 5; k = k + 1) {
            let dx = zx - roots[k].x;
            let dy = zy - roots[k].y;
            let d2 = max(dx * dx + dy * dy, 1e-20);
            dr = dr + dx / d2;
            di = di - dy / d2;
        }
        let dsum = dr * dr + di * di;
        if (dsum < 1e-30) {
            break;
        }
        let inv_re = dr / dsum;
        let inv_im = -di / dsum;
        zx = zx - inv_re;
        zy = zy - inv_im;
        for (var k = 0; k < 5; k = k + 1) {
            let dx = zx - roots[k].x;
            let dy = zy - roots[k].y;
            if (dx * dx + dy * dy < tol * tol) {
                let d = sqrt(max(dx * dx + dy * dy, 1e-30));
                let lv = log2(max(tol / d, 1.0));
                sm = clamp(f32(n) + 1.0 - log2(max(lv, 1e-6)), 0.0, f32(MAX));
                result = k;
                break;
            }
        }
        if (result >= 0) {
            break;
        }
    }

    if (result < 0) {
        let dark = u.accents[0] * 0.06;
        return vec4<f32>(dark * u.fade, u.fade);
    }
    let bright = clamp(1.0 - 0.72 * sm / f32(MAX), 0.15, 1.0);
    var rgb = basin_color(result) * bright;
    rgb = rgb * (0.8 + 0.3 * kick) + u.accents[2] * (0.05 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
