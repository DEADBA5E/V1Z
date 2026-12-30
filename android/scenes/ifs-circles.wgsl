// native/ifs-circles: an Apollonian limit set by inverting circles, colored
// through the three accent colors.
//
// Four mutually tangent circles — three unit circles at the corners of an
// equilateral triangle, and the outer circle tangent to all three — generate
// the Apollonian group by inversion in each. A pixel's orbit under repeated
// inversion, each step across the nearest circle other than the one it just
// left, wanders the group; its closest approach to any circle's boundary is
// the trap. On the limit set (the gasket) the trap goes to zero, and the
// circles' arcs glow; the gaps stay dark. The bass opens the glow and the
// kick brightens the gasket, which turns slowly and never repeats.

const LEVELS: i32 = 64;
const R: f32 = 1.0;
const ROUTER: f32 = 2.1547005383792515;
const C0: vec2<f32> = vec2<f32>(0.0, 1.1547005383792515);
const C1: vec2<f32> = vec2<f32>(-1.0, -0.5773502691896258);
const C2: vec2<f32> = vec2<f32>(1.0, -0.5773502691896258);
const C3: vec2<f32> = vec2<f32>(0.0, 0.0);

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The inversion orbit's closest approach to any circle boundary.
fn gasket(p: vec2<f32>) -> f32 {
    var q = p;
    var trap = 1e9;
    var prev: i32 = -1;
    for (var i: i32 = 0; i < LEVELS; i = i + 1) {
        let s0 = length(q - C0) - R;
        let s1 = length(q - C1) - R;
        let s2 = length(q - C2) - R;
        let s3 = length(q) - ROUTER;
        trap = min(trap, abs(s0));
        trap = min(trap, abs(s1));
        trap = min(trap, abs(s2));
        trap = min(trap, abs(s3));
        // reflect across the nearest circle, never the one just left
        var best = 1e9;
        var bi: i32 = 0;
        if (prev != 0 && s0 < best) {
            best = s0;
            bi = 0;
        }
        if (prev != 1 && s1 < best) {
            best = s1;
            bi = 1;
        }
        if (prev != 2 && s2 < best) {
            best = s2;
            bi = 2;
        }
        if (prev != 3 && s3 < best) {
            best = s3;
            bi = 3;
        }
        var c = C0;
        var r = R;
        if (bi == 1) {
            c = C1;
        } else if (bi == 2) {
            c = C2;
        } else if (bi == 3) {
            c = C3;
            r = ROUTER;
        }
        let dd = q - c;
        q = c + (r * r / max(dot(dd, dd), 1e-6)) * dd;
        prev = bi;
        if (dot(q, q) > 1e10) {
            break;
        }
    }
    return trap;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));
    // the gasket turns slowly, forever
    let rot = t * 0.06;
    let c = cos(rot);
    let s = sin(rot);
    let p0 = (in.uv - vec2<f32>(0.5)) * vec2<f32>(4.6, 4.6 / aspect);
    let p = vec2<f32>(c * p0.x - s * p0.y, s * p0.x + c * p0.y);

    let trap = gasket(p);
    // the arcs glow; the bass opens the glow
    let w = 0.014 + 0.012 * u.bass;
    let line = exp(-trap / w);
    let aura = exp(-trap / (w * 5.0));
    // dark field, tinted by the cool accent
    var rgb = u.accents[0] * 0.05;
    rgb = rgb + gradient(trap * 9.0 + t * 0.03) * aura * 0.45;
    rgb = rgb + (u.accents[0] + u.accents[1] + u.accents[2]) * line * 0.26;
    // the kick brightens the gasket
    rgb = rgb * (0.80 + 0.38 * kick);
    // the treble shimmers the arcs
    rgb = rgb + u.accents[2] * (0.10 * line * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
