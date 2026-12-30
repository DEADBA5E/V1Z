// native/phase-pendulum: the phase plane of the damped driven pendulum,
// colored through the three accent colors.
//
// theta'' = -sin(theta) - b theta' + F cos(omega t), a system with one degree
// of freedom whose phase space is a cylinder (theta, theta'): every state is
// a point here, and the flow carries it along the arrows. The curves drawn
// are its invariant foliation: the energy H = theta'^2/2 - cos(theta), and
// the measure that tells libration (inside the separatrix, the bob swings)
// from rotation (outside it, the bob keeps going over the top).
//
// The separatrix H = 1 is the figure-eight through the saddle at
// (pi, 0); it is the brightest line, drawn by hand. Inside it the picture
// reads angle; outside it reads speed. The drive rocks the plane and the
// separatrix breathes with the kick.

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;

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

// The vector field of the pendulum at (theta, omega), lightly damped and
// driven; only its direction is used, to stream the picture along the flow.
fn field(p: vec2<f32>, t: f32) -> vec2<f32> {
    let drive = 0.35 * u.bass;
    return vec2<f32>(p.y, -sin(p.x) - 0.12 * p.y + drive * cos(1.7 * t));
}

// The energy foliation H = omega^2/2 - cos(theta), stretched by the drive so
// the separatrix (H = 1) breathes with the music.
fn energy(p: vec2<f32>, t: f32) -> f32 {
    let pump = 1.0 + 0.06 * u.bass * sin(1.7 * t);
    return 0.5 * p.y * p.y - cos(p.x) * pump;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // the phase plane, theta wrapped to [-pi, pi] across the width,
    // omega across the height, drifting slowly with the song
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    p.x = p.x * TAU;
    p.y = p.y * 5.5;
    // a slow vertical drift so the plane breathes, on an irrational period
    p.y = p.y + 0.35 * sin(0.173 * u.time) + 0.2 * sin(0.071 * u.time);
    p.x = p.x + 0.4 * sin(0.113 * u.time);

    let H = energy(p, u.time);
    let v = field(p, u.time);
    let speed = length(v);

    // color by the foliation: inside the separatrix the hue runs with the
    // libration angle, outside with the rotation; the separatrix is bright
    let inside = H < 1.0;
    var tcol: f32;
    if (inside) {
        tcol = 0.5 + 0.5 * atan2(p.y, 2.0 * sin(0.5 * p.x));
    } else {
        tcol = 0.2 * log(1.0 + abs(H - 1.0)) + 0.1 * p.x;
    }
    var rgb = gradient(tcol);

    // the separatrix: the level H = 1, anti-aliased, the brightest line
    let dH = abs(H - 1.0);
    let sep = exp(-30.0 * dH);
    // the streamlines of the flow: a few integral curves through the plane,
    // drawn by the same level trick on a sheared copy
    let flow = exp(-8.0 * abs(sin(4.0 * H + 0.5 * speed)));
    rgb = rgb * (0.35 + 0.5 * flow) + u.accents[1] * (0.8 * sep);

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.7 + 0.5 * kick) + u.accents[1] * (0.15 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.06 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
