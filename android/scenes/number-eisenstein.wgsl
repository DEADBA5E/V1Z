// native/number-eisenstein: the Eisenstein primes — the primes of the
// hexagonal integers a + b w (w = e^(2 pi i / 3), norm a^2 - a b + b^2).
// A cell glows when the norm is a prime (the primes 1 mod 3) or when it lies
// on one of the six rays carrying a rational prime 2 mod 3: the complete
// classification, laid on a triangular lattice that turns slowly.

const CELLS: f32 = 34.0;
const SQRT3: f32 = 1.7320508075688772;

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

// The exact test for an Eisenstein prime a + b w.
fn eisenstein_prime(a: i32, b: i32) -> bool {
    if (a == 0 && b == 0) {
        return false;
    }
    let n = a * a - a * b + b * b;
    if (n < 2) {
        return false;
    }
    if (is_prime(n)) {
        return true;
    }
    var q = 0;
    if (a == 0) {
        q = abs(b);
    } else if (b == 0) {
        q = abs(a);
    } else if (a == b) {
        q = abs(a);
    } else {
        return false;
    }
    return is_prime(q) && (q % 3 == 2);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let ca = cos(u.time * 0.045);
    let sa = sin(u.time * 0.045);
    let q = vec2<f32>(ca * p.x + sa * p.y, -sa * p.x + ca * p.y) * CELLS;

    // nearest Eisenstein integer on the triangular lattice
    let v = q.y * 2.0 / SQRT3;
    let uu = q.x - v * 0.5;
    let a = i32(round(uu));
    let b = i32(round(v));
    let pos = vec2<f32>(f32(a) + f32(b) * 0.5, f32(b) * SQRT3 * 0.5);
    let d2 = dot(q - pos, q - pos);
    let glow = exp(-d2 * 6.0);

    let prime = eisenstein_prime(a, b);
    // six-fold rainbow from the angle, so the hex symmetry shows
    let ang = atan2(pos.y, pos.x);
    var rgb = gradient(ang / 6.28318530718 * 3.0);
    rgb = rgb * (select(0.0, 1.0, prime) * glow * 0.85);
    // the three ray pairs carrying primes 2 mod 3 read as a cool six-star
    let ray = (a == 0 || b == 0 || a == b);
    rgb = rgb + u.accents[0] * (select(0.0, 0.4 * glow, ray && prime));
    // a faint honeycomb body so the field is never empty
    rgb = rgb + u.accents[0] * (0.03 * exp(-d2 * 1.2));
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.2 * kick);
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
