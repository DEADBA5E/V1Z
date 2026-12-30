// native/phase-basin: the magnetic pendulum's basins, colored through the
// three accent colors.
//
// A pendulum with an iron bob hangs over three magnets at the corners of an
// equilateral triangle; released from rest at a point of the plane, it
// spirals down onto one of them. Which one it lands on paints the plane in
// three colors, and where the three basins meet the boundary is a fractal:
// a Wada set, every boundary point on all three boundaries at once. The
// picture is that basin map, run live in the shader: each pixel is a release
// point, its color the magnet the orbit finds, the boundary a glow where
// the decision is longest deferred.
//
// The kick rings the magnets: their pull swells with the bass and the basins
// breathe; the camera drifts and zooms slowly across the plane forever, on
// irrational ratios, so the Wada boundary keeps unfolding.

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;
// The three magnets, on the unit circle at 90, 210, 330 degrees.
const M0: vec2<f32> = vec2<f32>(0.0, 1.0);
const M1: vec2<f32> = vec2<f32>(-0.8660254, -0.5);
const M2: vec2<f32> = vec2<f32>(0.8660254, -0.5);
// How far each pixel's orbit is followed; the basin is long decided by then.
const STEPS: i32 = 44;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// One step of the damped pendulum over the three magnets, semi-implicit
// Euler at h = 0.3: cheap, and the basins it draws are the true ones.
fn step_magnet(p: vec2<f32>, v: vec2<f32>, pull: f32, damp: f32, h: f32) -> vec4<f32> {
    var a = vec2<f32>(0.0, 0.0);
    let ms = array<vec2<f32>, 3>(M0, M1, M2);
    for (var k = 0; k < 3; k = k + 1) {
        let d = p - ms[k];
        let r2 = dot(d, d) + 0.09;
        a = a - d * (pull / (r2 * sqrt(r2)));
    }
    a = a - damp * v;
    let nv = v + a * h;
    return vec4<f32>(p + nv * h, nv);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // the plane of release points, drifting and slowly zooming forever
    let zoom = 1.6 * exp(-0.045 * u.time) ;
    let w = 2.2 + 1.8 / (1.0 + zoom);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let drift = vec2<f32>(0.5 * sin(0.021 * u.time), 0.4 * sin(0.016 * u.time + 1.3));
    p = p * w + drift;
    let rock = 0.3 * sin(0.012 * u.time);
    let c = cos(rock);
    let s = sin(rock);
    p = vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);

    // run the pendulum from rest at p; the magnets' pull swells with the bass
    let pull = 0.5 + 0.9 * u.bass;
    var q = p;
    var v = vec2<f32>(0.0, 0.0);
    var turns = 0.0;
    for (var n = 0; n < STEPS; n = n + 1) {
        let r = step_magnet(q, v, pull, 0.28, 0.3);
        let nq = r.xy;
        // count how the orbit winds: the longer the decision, the brighter
        // the boundary
        turns = turns + length(nq - q);
        q = nq;
        v = r.zw;
        if (length(v) < 0.02 && min(min(length(q - M0), length(q - M1)), length(q - M2)) < 0.15) {
            break;
        }
    }
    // the magnet it is on
    let d0 = length(q - M0);
    let d1 = length(q - M1);
    let d2 = length(q - M2);
    var rgb = u.accents[0];
    var dm = d0;
    if (d1 < dm) {
        rgb = u.accents[1];
        dm = d1;
    }
    if (d2 < dm) {
        rgb = u.accents[2];
        dm = d2;
    }
    // the Wada boundary: where the orbit wound long before deciding, brighten
    let wind = clamp(turns * 0.22, 0.0, 1.0);
    rgb = rgb * (0.25 + 0.75 * wind) + u.accents[1] * (0.35 * wind * wind);

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.7 + 0.5 * kick) + u.accents[1] * (0.13 * kick);
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.05 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
