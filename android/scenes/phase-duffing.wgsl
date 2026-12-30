// native/phase-duffing: the twin-well Duffing oscillator, colored through the
// three accent colors.
//
// x'' = x - x^3 - delta x' + gamma cos(omega t): a particle in a double-well
// potential with damping and a periodic kick. Its phase plane (x, x') has two
// wells about x = +-1 with a hill at 0; the separatrix through the hill is a
// figure-eight, and inside it every orbit circles one well or the other. The
// picture is the potential's foliation: the height -V(x) = x^2/2 - x^4/4,
// its level sets the Duffing Hamiltonian's own orbits when the drive is off,
// and the shear that the kick keeps turning.
//
// As the drive rises with the bass the wells deepen and the picture leans
// from one well to the other; near the Melnikov threshold the separatrix
// tangles and the color there is hottest.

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

// The Duffing potential V(x) = -x^2/2 + x^4/4; the undriven orbits are its
// level sets in (x, v). The drive tilts it, one well against the other.
fn hamiltonian(p: vec2<f32>, t: f32) -> f32 {
    let tilt = 0.25 * u.bass * cos(1.4 * t);
    let x = p.x;
    return 0.5 * p.y * p.y - 0.5 * x * x + 0.25 * x * x * x * x + tilt * x;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // the phase plane: x across the width, v across the height, slowly
    // breathing with the song and sheared by the kick
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    p.x = p.x * 3.4;
    p.y = p.y * 2.6;
    let shear = 0.35 * sin(0.11 * u.time) + 0.2 * sin(0.043 * u.time);
    p = vec2<f32>(p.x, p.y + shear * p.x);
    p.x = p.x + 0.2 * sin(0.131 * u.time);

    let H = hamiltonian(p, u.time);
    let well = select(-1.0, 1.0, p.x > 0.0);

    // color by which well and by the level: inside the wells the hue runs
    // round, outside it reads the escape
    var tcol: f32;
    if (H < 0.0) {
        tcol = 0.15 * well + 0.4 * atan2(p.y, p.x - well);
    } else {
        tcol = 0.3 * log(1.0 + H) + 0.2 * atan2(p.y, p.x);
    }
    var rgb = gradient(tcol);

    // the separatrix: H = 0, the figure-eight through the hill
    let sep = exp(-22.0 * abs(H));
    // the level sets of the Hamiltonian: the undriven orbits, drawn bright
    let lev = exp(-7.0 * abs(sin(6.0 * H)));
    rgb = rgb * (0.35 + 0.5 * lev) + u.accents[0] * (0.7 * sep);

    // a kick on the beat deepens the wells and leans the picture
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.68 + 0.52 * kick) + u.accents[1] * (0.14 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.06 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
