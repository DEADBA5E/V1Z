// native/lissa-pendulums: a pendulum wave — forty pendulums hanging from a
// rail, each detuned from its neighbour, so the curtain of bobs falls forever
// through waves, zigzags and near-rephases.
//
// Galileo's toy: pendulum i swings at f_i = (K + i)/T, so the row is an
// interference pattern of oscillators and the eye reads travelling waves,
// standing waves and double helices where the phases braid. The lengths carry
// the physics honestly: a pendulum's period goes as the square root of its
// length, so L_i is set by 1/f_i^2, the long slow bobs at one end and the
// short quick ones at the other. A small irrational detune in the spacing
// smears the exact rephase past any watch, so the pattern never quite starts
// over. The bass is the hand in the curtain: the kick pumps the swing, the
// break lets it die down; the treble glints on the bobs.

const TAU: f32 = 6.283185307179586;
const N: i32 = 40;
// The first pendulum's cycles per rephase window, and the window in seconds.
const K: f32 = 24.0;
const T: f32 = 64.0;
// The longest pendulum's string; the shortest follows from 1/f^2.
const L0: f32 = 0.52;
const RAIL: f32 = 0.24;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// Distance from p to the segment ab.
fn segd(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-9), 0.0, 1.0);
    return length(p - a - ab * t);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let kick = exp(-6.0 * fract(u.beat));
    // the swing's amplitude rides the bass: the kick pumps, the break dies down
    let amp = 0.20 + 0.24 * clamp(u.bass * 0.75, 0.0, 1.0);
    var rgb = u.accents[0] * (0.04 + 0.04 * in.uv.y);
    // the rail
    let dr = segd(p, vec2<f32>(-0.5, RAIL), vec2<f32>(0.5, RAIL));
    rgb = rgb + u.accents[1] * (0.22 * (1.0 - smoothstep(0.0008, 0.0016, dr)));
    for (var i = 0; i < N; i = i + 1) {
        let fi = f32(i);
        // the small irrational detune keeps the rephase smeared forever
        let num = K + fi * 1.0031;
        let f = num / T;
        let len = L0 * (K / num) * (K / num);
        let th = amp * sin(TAU * fract(f * u.time));
        let anchor = vec2<f32>(-0.48 + fi * (0.96 / 39.0), RAIL);
        let bob = anchor + vec2<f32>(len * sin(th), -len * cos(th));
        let col = gradient(fi / f32(N) + u.time / 59.0);
        let ds = segd(p, anchor, bob);
        let string = 1.0 - smoothstep(0.0006, 0.0014, ds);
        let db = length(p - bob);
        let w = 0.0055 * (1.0 + 0.15 * kick);
        let core = 1.0 - smoothstep(w * 0.5, w, db);
        let halo = exp(-db / 0.018);
        rgb = rgb + col * (string * 0.55 + core * 0.9 + halo * 0.26);
        // the treble glints on the bobs
        rgb = rgb + u.accents[2] * (core * 0.30 * u.treb);
    }
    return vec4<f32>(rgb * u.fade, u.fade);
}
