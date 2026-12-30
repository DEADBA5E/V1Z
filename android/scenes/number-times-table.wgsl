// native/number-times-table: the modular multiplication circle — the "times
// table" drawn on a ring. N points on a circle, and from each point k a line
// to the point m*k (mod N). For m = 2 the chords envelope a cardioid, for
// other m a family of epicycloids: the real geometry of multiplication in the
// integers mod N. The multiplier m rides the endless zoom; the chord picture
// is periodic in m with period N (k -> (m+N)k mod N is k -> m k mod N), so
// one period of the zoom is set to carry m exactly N — at the wrap nothing
// changes, and the cardioid keeps opening into new curves, forever.
//
// zoom-period: 1200.0

// Points around the circle, and how tight the lines are drawn.
const N: i32 = 120;
const RADIUS: f32 = 0.5;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn seg_d2(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let ap = p - a;
    let t = clamp(dot(ap, ab) / max(dot(ab, ab), 1e-8), 0.0, 1.0);
    let d = ap - ab * t;
    return dot(d, d);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // a slow turn, and the multiplier rides the zoom from the cardioid m = 2;
    // u.zoom is kept inside one period (1200 e-folds, see above), so m sweeps
    // 2 -> 122 = 2 mod N and the picture at the wrap is the one it started from
    let ca = cos(u.time * 0.02);
    let sa = sin(u.time * 0.02);
    let q = vec2<f32>(ca * p.x + sa * p.y, -sa * p.x + ca * p.y);
    let m = 2.0 + 0.1 * u.zoom;

    // The chord's ends are walked around the circle a turn at a time, k/N of
    // a turn for one and m*k/N for the other, instead of taking four sines
    // and cosines for every chord; and only the nearest chord is kept, its
    // glow and color worked out once at the end.
    let turn_a = vec2<f32>(cos(6.28318530718 / f32(N)), sin(6.28318530718 / f32(N)));
    let am = fract(m / f32(N)) * 6.28318530718;
    let turn_b = vec2<f32>(cos(am), sin(am));
    var a = vec2<f32>(RADIUS, 0.0);
    var b = vec2<f32>(RADIUS, 0.0);
    var best_d2: f32 = 1e9;
    var best_k: i32 = 0;
    for (var k: i32 = 0; k < N; k = k + 1) {
        let d2 = seg_d2(q, a, b);
        if (d2 < best_d2) {
            best_d2 = d2;
            best_k = k;
        }
        a = vec2<f32>(a.x * turn_a.x - a.y * turn_a.y, a.x * turn_a.y + a.y * turn_a.x);
        b = vec2<f32>(b.x * turn_b.x - b.y * turn_b.y, b.x * turn_b.y + b.y * turn_b.x);
    }
    // a line a couple of pixels wide, sharp but antialiased by falloff
    let best_g = 1.0 / (1.0 + best_d2 * 350000.0);
    let best_c = gradient(f32(best_k) / f32(N) * 3.0);

    // dark field with the brightest chord's color; the chords read as a web
    var rgb = u.accents[0] * 0.03;
    rgb = rgb + best_c * (0.85 * best_g);
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.2 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
