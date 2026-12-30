// native/number-ulam: the Ulam spiral — the integers laid on a square spiral,
// the primes lit. A real, tested fact (Stanislaw Ulam, 1963): primes cling to
// diagonal lines on this spiral, and the picture below is exactly that, slowly
// turning so the diagonals sweep the frame, the primes brightening on the kick.
//
// The spiral is exact: 1 sits at the origin, then 2 right, 3 up, and so on,
// one square ring at a time. Cell (x, y) holds the integer written by
// `spiral_index`; a cell glows when that integer is prime (trial division,
// the real test), and the ring itself shows faintly as the square lattice.

// The number of cells across the width of the frame.
const CELLS: f32 = 44.0;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The integer written in cell (x, y) of the Ulam spiral.
fn spiral_index(x: i32, y: i32) -> i32 {
    let ax = abs(x);
    let ay = abs(y);
    let k = max(ax, ay);
    if (k == 0) {
        return 1;
    }
    let start = (2 * k - 1) * (2 * k - 1) + 1;
    var t: i32;
    if (x == k && y != -k) {
        t = y + k - 1; // right edge, going up
    } else if (y == k && x != k) {
        t = 2 * k + (k - 1 - x); // top edge, going left
    } else if (x == -k && y != k) {
        t = 4 * k + (k - 1 - y); // left edge, going down
    } else {
        t = 6 * k + (x + k - 1); // bottom edge, going right
    }
    return start + t;
}

// Primality by trial division: exact for the integers the spiral shows.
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
    // aspect-correct coordinates, centred, y down; then a very slow zoom-out
    // so the spiral keeps growing (never a loop, never a reset). The rate is
    // gentle on purpose: the primes are trial-divided per pixel, so the cells
    // on screen must stay few enough to stay cheap — and they do, all night.
    let grow = exp2(u.time / 20000.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect) * (CELLS * grow);
    // slow turn on an irrational ratio: the diagonals sweep past forever
    let ca = cos(u.time * 0.04);
    let sa = sin(u.time * 0.04);
    let q = vec2<f32>(ca * p.x + sa * p.y, -sa * p.x + ca * p.y);

    let cell = floor(q);
    let frac = q - cell;
    let n = spiral_index(i32(cell.x), i32(cell.y));
    let prime = is_prime(n);

    // the square ring shows faintly: distance to the nearest cell wall
    let wall = min(min(frac.x, 1.0 - frac.x), min(frac.y, 1.0 - frac.y));
    let grid = 1.0 - smoothstep(0.0, 0.03, wall);

    // a prime lights its whole cell, soft at the edges, centred on the number
    let dc = frac - vec2<f32>(0.5);
    let glow = exp(-dot(dc, dc) * 11.0);

    // the dark square spiral, its ring faintly drawn; primes burn through
    var rgb = u.accents[0] * (0.04 + 0.06 * grid);
    if (prime) {
        // color cycles with the number, so the spiral's arms read as bands
        rgb = gradient(f32(n) / 96.0) * (0.3 + 0.7 * glow);
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.22 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
