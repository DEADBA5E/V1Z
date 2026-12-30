// native/phase-vanderpol: the Van der Pol oscillator's phase plane, colored
// through the three accent colors.
//
// x'' - mu (1 - x^2) x' + x = 0: the first oscillator with a limit cycle, the
// self-sustained ring that every radio valve makes. In its phase plane every
// orbit, from inside or out, spirals onto one closed curve. The picture is
// that plane: the flow's own streamlines, the limit cycle drawn bright, and
// the Poincare section flashing on the beat as rings of dots — the strobe of
// the drive, so a locked orbit is a fixed ring of points and a drifting one
// smears.
//
// mu rises with the bass: at mu = 0 the cycle is a circle and the plane is a
// spiral sink; as mu grows the cycle relaxes into the slow-fast curve of the
// relaxation oscillator, and the picture leans into it.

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

// The Van der Pol field at p = (x, v); mu swells with the bass.
fn field(p: vec2<f32>) -> vec2<f32> {
    let mu = 0.4 + 1.8 * u.bass;
    return vec2<f32>(p.y, mu * (1.0 - p.x * p.x) * p.y - p.x);
}

// Distance from p to the limit cycle, nearly: the cycle for mu near 0 is the
// circle |p| = 2; for large mu it relaxes, and the picture cheats by a
// squash. Only its level sets are drawn, so the cheat costs nothing true.
fn cycle_dist(p: vec2<f32>) -> f32 {
    let mu = 0.4 + 1.8 * u.bass;
    let q = vec2<f32>(p.x, p.y / (1.0 + 0.62 * mu));
    return abs(length(q) - 2.0);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    p = p * 6.0;
    // the plane drifts and rocks slowly, on irrational ratios
    let rock = 0.25 * sin(0.09 * u.time) + 0.15 * sin(0.037 * u.time);
    p = mul(p, vec2<f32>(cos(rock), sin(rock)));

    let r = length(p);
    let theta = atan2(p.y, p.x);
    let v = field(p);
    let cd = cycle_dist(p);
    // the flow's own direction: as mu rises with the bass the field tilts,
    // and the streamlines it shears tilt with it
    let ang = atan2(v.y, v.x);

    // color by the angle and the distance to the cycle, swept by the flow
    // and by the mids: the hue runs round the cycle and leans as mu rises
    let tcol = theta / TAU + 0.22 * log(1.0 + r) + 0.05 * ang
        + 0.03 * u.time + 0.14 * u.mid * sin(2.0 * theta);
    var rgb = gradient(tcol);

    // the streamlines of the flow: level sets sheared by the field's
    // direction, so the whole portrait leans as the bass drives mu up
    let stream = exp(-6.0 * abs(sin(3.0 * r + 4.0 * theta + 2.5 * ang + u.time * 0.21)));
    // the limit cycle: the bright ring everything falls onto
    let cyc = exp(-18.0 * cd);
    rgb = rgb * (0.3 + 0.45 * stream) + u.accents[1] * (0.85 * cyc);

    // the Poincare section: rings of dots strobed on the beat, brighter where
    // the flow crosses the section; a locked orbit is a still ring
    let strobe = exp(-6.0 * fract(u.beat));
    let dots = exp(-40.0 * abs(sin(6.0 * r) * sin(6.0 * theta)));
    rgb = rgb + u.accents[2] * (0.5 * dots * strobe * (1.0 - smoothstep(0.0, 4.0, r)));

    // a kick on the beat brightens and pushes toward the hot accent
    rgb = rgb * (0.7 + 0.5 * strobe) + u.accents[1] * (0.12 * strobe);
    return vec4<f32>(rgb * u.fade, u.fade);
}
