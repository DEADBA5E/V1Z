// native/phase-scroll: Chua's double scroll, traced live, colored through the
// three accent colors.
//
// dx/dt = alpha (y - x - h(x)), dy/dt = x - y + z, dz/dt = -beta y, with the
// three-segment resistor h(x) = m1 x + (m0-m1)/2 (|x+1| - |x-1|) and Chua's
// own double-scroll values alpha = 15.6, beta = 28, m0 = -8/7, m1 = -5/7.
// Two flat spiral scrolls, each an orbit about an unstable focus, joined by a
// sheet the orbit keeps crossing: the simplest electronic chaos.
//
// Every pixel measures its distance to one orbit of the attractor, traced a
// short way here (a midpoint RK2 step, cheap and stable where Euler is not),
// so the scroll is a glowing line in space and the dark around it is empty.
// The camera tumbles the attractor slowly on irrational ratios, forever; the
// kick swells the glow and the bass rocks the view harder.

const ALPHA: f32 = 15.6;
const BETA: f32 = 28.0;
const M0: f32 = -1.1428571;  // -8/7
const M1: f32 = -0.7142857;  // -5/7
const DT: f32 = 0.15;
const STEPS: i32 = 50;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// Chua's three-segment nonlinearity.
fn chua_h(x: f32) -> f32 {
    return M1 * x + 0.5 * (M0 - M1) * (abs(x + 1.0) - abs(x - 1.0));
}

// The vector field.
fn deriv(q: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        ALPHA * (q.y - q.x - chua_h(q.x)),
        q.x - q.y + q.z,
        -BETA * q.y
    );
}

// One midpoint (RK2) step; explicit Euler is unstable at this step size.
fn rk2(q: vec3<f32>, dt: f32) -> vec3<f32> {
    let k1 = deriv(q);
    let q2 = q + dt * k1;
    let k2 = deriv(q2);
    return q + 0.5 * dt * (k1 + k2);
}

// Project a world point through the tumbling view to the screen plane: the
// long z axis runs across the frame, the x axis up it, y is depth.
fn project(p: vec3<f32>, cy: f32, sy: f32, cp: f32, sp: f32) -> vec2<f32> {
    let x1 = p.x * cy - p.z * sy;
    let z1 = p.x * sy + p.z * cy;
    let y1 = p.y * cp - z1 * sp;
    let z2 = p.y * sp + z1 * cp;
    return vec2<f32>(z2, x1);
}

// Squared distance from p to the segment a..b, in the 2D screen plane.
fn seg_dist2(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let l2 = dot(ab, ab);
    let t = clamp(dot(p - a, ab) / max(l2, 1e-9), 0.0, 1.0);
    let d = p - (a + t * ab);
    return dot(d, d);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // the screen plane, in world units: the scroll's long z axis across,
    // x up; it spans about 7 in z and 4.5 in x
    let S = 2.7;
    var qp = vec2<f32>((in.uv.x - 0.5) * 2.0 * S * aspect, (in.uv.y - 0.5) * 2.0 * S);

    // the view tumbles slowly, on irrational ratios, never repeating; the
    // bass rocks it harder and swings it further
    let bass = 1.0 + 0.85 * u.bass;
    let yaw = (0.25 * sin(0.13 * u.time) + 0.15 * sin(0.051 * u.time)) * bass;
    let pitch = (0.4 * sin(0.09 * u.time) + 0.25 * sin(0.037 * u.time)) * bass;
    let cy = cos(yaw);
    let sy = sin(yaw);
    let cp = cos(pitch);
    let sp = sin(pitch);

    // trace one orbit from a point the attractor pulls in from, and measure
    // how near this pixel is to it, and how high on the scroll it is
    var q = vec3<f32>(0.7, 0.0, 0.0);
    var md = 1e18;
    var nz = 0.0;
    var last = project(q, cy, sy, cp, sp);
    for (var n = 0; n < STEPS; n = n + 1) {
        q = rk2(q, DT);
        let cur = project(q, cy, sy, cp, sp);
        let d = seg_dist2(qp, last, cur);
        if (d < md) {
            md = d;
            nz = q.z;
        }
        last = cur;
    }

    // the glow: the attractor is a bright line, the dark around it empty;
    // the kick swells the line, the bass thickens it
    let kick = exp(-6.0 * fract(u.beat));
    let thick = 0.008 + 0.005 * u.bass + 0.0035 * kick;
    let glow = exp(-md / thick);
    // color the scroll by its height, swept through the accents; the mids
    // slide the whole sweep up and down
    let tcol = nz * 0.42 + 0.04 * u.time + 0.16 * u.mid;
    var rgb = gradient(tcol) * glow;

    // a faint ambient so the void is not dead black, tinted by the cool accent
    rgb = rgb + u.accents[0] * (0.04 * exp(-md * 0.35));

    // a kick on the beat brightens and pushes toward the hot accent
    rgb = rgb * (0.75 + 0.5 * kick) + u.accents[1] * (0.18 * kick * glow);
    // the treble adds a faint sparkle to the core of the line
    rgb = rgb + u.accents[2] * (0.05 * u.treb * glow);
    return vec4<f32>(rgb * u.fade, u.fade);
}
