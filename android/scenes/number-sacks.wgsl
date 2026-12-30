// native/number-sacks: the Sacks spiral — the integers laid out so each one
// sits at radius sqrt(n) and angle 2*pi*sqrt(n) (Robert Sacks). The squares
// n = k^2 then land in a straight ray, and the primes light up along curving
// arms: real quadratic-residue structure, not a drawing. The field turns
// slowly and the primes swell on the kick.
//
// A pixel belongs to the nearest integer's dot, found exactly: sqrt(n) must be
// near r and carry the pixel's angle, which pins n in one step.

// The largest radius shown, in sqrt(n) units: n up to about this squared.
const R: f32 = 60.0;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn is_prime(n: i32) -> bool {
    if (n < 2) {
        return false;
    }
    if (n % 2 == 0) {
        return n == 2;
    }
    if (n % 3 == 0) {
        return n == 3;
    }
    var result = true;
    for (var i: i32 = 5; i * i <= n; i = i + 6) {
        if (n % i == 0 || n % (i + 2) == 0) {
            result = false;
            break;
        }
    }
    return result;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // slow turn on an irrational ratio
    let ca = cos(u.time * 0.035);
    let sa = sin(u.time * 0.035);
    let q = vec2<f32>(ca * p.x + sa * p.y, -sa * p.x + ca * p.y) * R;

    let r = length(q);
    let th = atan2(q.y, q.x);
    // the nearest integer: sqrt(n) keeps r and matches the angle mod 2*pi
    let f = fract(th / 6.28318530718);
    let s = round(r - f) + f;
    let n = i32(round(s * s));

    // the dot n sits at (sqrt(n), 2*pi*sqrt(n)); measure to its neighbours too
    var best: f32 = 1e18;
    var best_n: i32 = n;
    for (var d: i32 = -1; d <= 1; d = d + 1) {
        let nn = max(n + d, 0);
        let rn = sqrt(f32(nn));
        let a = rn * 6.28318530718;
        let dp = q - vec2<f32>(rn * cos(a), rn * sin(a));
        let dd = dot(dp, dp);
        if (dd < best) {
            best = dd;
            best_n = nn;
        }
    }

    let prime = is_prime(best_n);
    // a dot glows with a radius a touch under the ~pi spacing of its neighbours
    let glow = exp(-best * 1.4);

    var rgb = gradient(f32(best_n) / 240.0);
    // non-primes stay as a faint field; primes burn through
    let body = select(u.accents[0] * 0.16, vec3<f32>(0.0), prime);
    let head = select(vec3<f32>(0.0), rgb * (0.55 + 0.85 * glow), prime);
    rgb = body * (0.25 + 0.75 * glow) + head;
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.22 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
