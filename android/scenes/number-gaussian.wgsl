// native/number-gaussian: the Gaussian primes — the primes of the complex
// integers a + b i. On the axes sit the rational primes 3 mod 4 (3, 7, 11,
// ...); off the axes, a cell glows exactly when its norm a^2 + b^2 is a prime
// (Fermat's two-squares theorem: those are the primes 1 mod 4). A real,
// complete classification, drawn as a slowly turning star field.

const CELLS: f32 = 40.0;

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

// The exact test for a Gaussian prime a + b i.
fn gaussian_prime(a: i32, b: i32) -> bool {
    if (a == 0 && b == 0) {
        return false;
    }
    let n = a * a + b * b;
    if (n < 2) {
        return false;
    }
    if (is_prime(n)) {
        return true;
    }
    if (a == 0) {
        return is_prime(abs(b)) && (abs(b) % 4 == 3);
    }
    if (b == 0) {
        return is_prime(abs(a)) && (abs(a) % 4 == 3);
    }
    return false;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let ca = cos(u.time * 0.04);
    let sa = sin(u.time * 0.04);
    let q = vec2<f32>(ca * p.x + sa * p.y, -sa * p.x + ca * p.y) * CELLS;

    let cell = floor(q + vec2<f32>(0.5));
    let frac = q - cell;
    let a = i32(cell.x);
    let b = i32(cell.y);
    let prime = gaussian_prime(a, b);

    let wall = min(min(frac.x, 1.0 - frac.x), min(frac.y, 1.0 - frac.y));
    let grid = 1.0 - smoothstep(0.0, 0.035, wall);
    let dc = frac - vec2<f32>(0.5);
    let glow = exp(-dot(dc, dc) * 9.0);

    // the faint square lattice reads throughout; primes burn through it
    var rgb = u.accents[0] * (0.05 + 0.06 * grid + 0.05 * glow);
    if (prime) {
        // colour by the norm: the primes 1 mod 4 gather into rings
        let norm = f32(a * a + b * b);
        rgb = gradient(norm / 200.0) * (0.3 + 0.7 * glow);
        // the axis primes 3 mod 4 read as a cool cross through the middle
        if (a == 0 || b == 0) {
            rgb = rgb + u.accents[0] * (0.5 * glow);
        }
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.2 * kick);
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
