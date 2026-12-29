// native/tunnel-twist: a square duct with torsion that never ends and never
// starts over, colored through the three accent colors.
//
// The duct is the tube of a helix's Frenet frame: a square cross-section
// screwed along z at 0.28 radians a unit, the way the normal of a space
// curve turns with the torsion. Its walls carry a grid of conduits, and the
// four corner rails glow. The flight rides u.zoom; one whole turn of the
// screw is 2 pi / 0.28 units, so that is the zoom-period and at the wrap the
// duct has turned exactly once — nothing changes. Four light pulses run the
// duct per period, once a beat (their pattern divides the period, so it is
// the same picture at both ends).
//
// zoom-period: 22.439948014921636

const TAU: f32 = 6.283185307179586;
const TWIST: f32 = 0.28;
const PERIOD: f32 = 22.439948014921636; // TAU / TWIST

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn rot2(p: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c);
}

// The duct: the square |x'|, |y'| < 1 in the frame turned by twist * z.
fn sdf(p: vec3<f32>) -> f32 {
    let q = rot2(p.xy, -TWIST * p.z);
    // distance to the wall inside the duct, derated for the twist's shear
    return (1.0 - max(abs(q.x), abs(q.y))) * 0.72;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let bass = clamp(u.bass, 0.0, 1.0);

    let z0 = u.zoom;
    let sway = vec2<f32>(
        0.30 * sin(0.297 * t + 0.4) + 0.14 * sin(0.711 * t + 2.2),
        0.28 * sin(0.251 * t + 3.9) + 0.13 * sin(0.641 * t + 0.8),
    );
    let ro = vec3<f32>(sway, z0);
    let sp = (in.uv - vec2<f32>(0.5)) * 2.0 * vec2<f32>(aspect, 1.0);
    var rd = normalize(vec3<f32>(sp.x / 1.30, sp.y / 1.30, 1.0));
    let yaw = 0.10 * sin(0.183 * t + 2.0);
    let pitch = 0.08 * sin(0.229 * t + 0.6);
    let roll = 0.14 * sin(0.101 * t + 1.4);
    let cy = cos(yaw);
    let sy = sin(yaw);
    rd = vec3<f32>(rd.x * cy + rd.z * sy, rd.y, -rd.x * sy + rd.z * cy);
    let cp = cos(pitch);
    let spc = sin(pitch);
    rd = vec3<f32>(rd.x, rd.y * cp - rd.z * spc, rd.y * spc + rd.z * cp);
    let cr = cos(roll);
    let sr = sin(roll);
    rd = vec3<f32>(rd.x * cr - rd.y * sr, rd.x * sr + rd.y * cr, rd.z);

    var dist = 0.0;
    var hit = false;
    var p = ro;
    for (var i = 0; i < 44; i = i + 1) {
        p = ro + rd * dist;
        let d = sdf(p);
        if (d < 0.0016 * (1.0 + dist)) {
            hit = true;
            break;
        }
        dist = dist + d;
        if (dist > 16.0) {
            break;
        }
    }

    // the far end of the duct: a glow of the cool accent
    var rgb = u.accents[0] * 0.14;
    if (hit) {
        let q = rot2(p.xy, -TWIST * p.z);
        // which face, and where on it: face coords (along, across)
        let aq = abs(q);
        var face: u32;
        var across: f32;
        if (aq.x > aq.y) {
            face = select(2u, 0u, q.x > 0.0);
            across = q.y;
        } else {
            face = select(3u, 1u, q.y > 0.0);
            across = q.x;
        }

        // the wall: panels in the face's accent, darkened to metal
        var wall = u.accents[face % 3u] * 0.30;

        // the conduits: a grid on the wall, lines across every 0.4 and along
        // every PERIOD/45 units of z (a spacing that divides the period, so
        // the wrap is clean), raised into the light
        let g1 = abs(fract(across / 0.4 + 0.5) - 0.5) * 0.4;
        let lane2 = PERIOD / 45.0;
        let g2 = abs(fract(p.z / lane2 + 0.5) - 0.5) * lane2;
        let line = max(
            1.0 - smoothstep(0.0, 0.035, g1),
            1.0 - smoothstep(0.0, 0.045, g2),
        );

        // the corner rails: bright where the wall meets a corner
        let corner = exp(-40.0 * (1.0 - min(aq.x, aq.y)) * (1.0 - min(aq.x, aq.y)));

        // four light pulses run the duct per period, one a beat
        let kick = exp(-6.0 * fract(u.beat));
        let lane = PERIOD * 0.25;
        let w = abs(fract((p.z - fract(u.beat) * lane) / lane + 0.5) - 0.5) * lane;
        let pulse = exp(-0.55 * w * w) * (0.25 + 0.75 * bass) * (0.35 + 0.65 * kick);

        rgb = wall + u.accents[2] * (line * 0.45) + u.accents[2] * (corner * (0.40 + 0.60 * pulse));
        rgb = rgb + u.accents[1] * (pulse * (0.35 + 0.50 * line));
        // depth shade, then the far wash
        rgb = rgb / (1.0 + dist * 0.15);
        let fog = 1.0 - exp(-dist * 0.26);
        rgb = mix(rgb, u.accents[0] * 0.14, fog);
    }

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.85 + 0.40 * kick) + u.accents[1] * (0.12 * kick);
    // the light at the end of the duct
    rgb = rgb + u.accents[1] * (0.15 * exp(-2.2 * dot(sp, sp)));
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.10 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
