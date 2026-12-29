// native/lissa-harmonograph: the trail of a two-pendulum harmonograph, drawn
// as a comet that rings down and is re-excited by the bass.
//
// The classic harmonograph: two pendulums swinging on one axis and two on the
// other, each pair detuned by a few percent, so the drawn figure precesses
// through its family as the pairs beat:
//     x(t) = e^-dt (A1 sin(f1 t + p1) + A2 sin(f2 t + p2))
//     y(t) = e^-dt (A3 sin(f3 t + p3) + A4 sin(f4 t + p4))
// The scene draws the last T seconds of that trace as a comet: the head hot
// and thick, the tail fading the way the plate's amplitude dies, and the whole
// comet re-excited by the music: the bass is the hand that sets the pendulums
// going again, so the figure blooms after the drop and dies down through the
// break. Each oscillator is a damped complex recurrence (the step multiplies
// by e^(-d dt) e^(i f TAU dt)): no trig in the loop, exact in f32 however long
// it runs, and the four phases drift on incommensurate periods so no figure
// is quite seen twice.

const TAU: f32 = 6.283185307179586;
const SEG: i32 = 96;
// The trail's length in seconds, and the decay of its tail.
const T: f32 = 11.0;
const DAMP: f32 = 0.26;
// The two detuned pairs of frequencies, cycles a second: x then y.
const F1: f32 = 0.50;
const F2: f32 = 0.53;
const F3: f32 = 0.75;
const F4: f32 = 0.78;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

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

// A damped oscillator stepped as a recurrence: v holds e^(-d tau) e^{i...}.
fn stepd(v: vec2<f32>, s: vec2<f32>, damp: f32) -> vec2<f32> {
    return mul(v, s) * damp;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let kick = exp(-6.0 * fract(u.beat));
    // the excitation: the bass is the hand that sets the plate going again
    let ex = 0.62 + 0.38 * clamp(u.bass * 0.8, 0.0, 1.0) + 0.08 * kick * clamp(u.bass, 0.0, 1.0);
    // the four phases drift on incommensurate periods
    let p1 = TAU * fract(u.time / 31.0);
    let p2 = TAU * fract(u.time / 47.0 + 0.3);
    let p3 = TAU * fract(u.time / 41.0 + 0.6);
    let p4 = TAU * fract(u.time / 59.0 + 0.1);
    let dtau = T / f32(SEG);
    let decay = exp(-DAMP * dtau);
    // four damped recurrences, two per axis
    var v1 = vec2<f32>(cos(p1), sin(p1));
    let s1 = vec2<f32>(cos(F1 * TAU * dtau), sin(F1 * TAU * dtau));
    var v2 = vec2<f32>(cos(p2), sin(p2));
    let s2 = vec2<f32>(cos(F2 * TAU * dtau), sin(F2 * TAU * dtau));
    var v3 = vec2<f32>(cos(p3), sin(p3));
    let s3 = vec2<f32>(cos(F3 * TAU * dtau), sin(F3 * TAU * dtau));
    var v4 = vec2<f32>(cos(p4), sin(p4));
    let s4 = vec2<f32>(cos(F4 * TAU * dtau), sin(F4 * TAU * dtau));
    let sc = 0.34 * ex;
    var prev = sc * vec2<f32>(0.5 * (v1.y + v2.y), 0.36 * (v3.y + v4.y));
    var best = 1e9;
    var bestw = 0.0;
    var tau = 0.0;
    for (var i = 0; i < SEG; i = i + 1) {
        v1 = stepd(v1, s1, decay);
        v2 = stepd(v2, s2, decay);
        v3 = stepd(v3, s3, decay);
        v4 = stepd(v4, s4, decay);
        let cur = sc * vec2<f32>(0.5 * (v1.y + v2.y), 0.36 * (v3.y + v4.y));
        let dd = segd(p, prev, cur);
        if (dd < best) {
            best = dd;
            bestw = tau / T;
        }
        prev = cur;
        tau = tau + dtau;
    }
    // the comet: the head hot and thick, the tail fading and thinning
    let w = 1.0 - bestw;
    let wd = 0.0026 * (0.35 + 0.65 * w) * (1.0 + 0.4 * kick);
    let core = 1.0 - smoothstep(wd * 0.5, wd, best);
    let halo = exp(-best / 0.015);
    let col = gradient(w * 0.85 + u.time / 59.0);
    let fade_t = 0.12 + 0.88 * w;
    var rgb = u.accents[0] * 0.05;
    rgb = rgb + col * (core * fade_t * (0.85 + 0.45 * kick) + halo * 0.30 * fade_t);
    // the treble adds a faint sparkle to the head
    rgb = rgb + u.accents[2] * (0.07 * u.treb * halo * w);
    return vec4<f32>(rgb * u.fade, u.fade);
}
