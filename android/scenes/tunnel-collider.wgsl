// native/tunnel-collider: a flight down an accelerator beam pipe that never
// ends and never starts over, colored through the three accent colors.
//
// The pipe is a cylinder of radius 1 with a rib ring every unit of z, the
// vacuum chamber of a synchrotron: twelve longitudinal sectors (the rf
// cavities and their bellows), gridded by welds. The flight rides u.zoom, one
// rib per e-fold, so the zoom-period is the rib spacing and at the wrap
// nothing changes. A ring of light sweeps down the pipe once a beat — the
// bunch passing: its pattern is periodic in z with the rib spacing, so it is
// the same picture at both ends of the period.
//
// zoom-period: 1.0

const TAU: f32 = 6.283185307179586;
const RADIUS: f32 = 1.0;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The pipe: wall at radius 1, a rib torus of minor radius 0.05 hugging the
// wall at every integer z.
fn sdf(p: vec3<f32>) -> f32 {
    let rho = length(p.xy);
    let wall = RADIUS - rho; // positive inside the pipe: distance to the wall
    let zz = fract(p.z + 0.5) - 0.5; // distance to the nearest rib plane
    let rib = length(vec2<f32>(rho - 0.97, zz)) - 0.05;
    return min(wall, rib);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let bass = clamp(u.bass, 0.0, 1.0);

    // The camera: z rides the zoom, a small sway keeps it off the axis.
    let z0 = u.zoom;
    let sway = vec2<f32>(
        0.22 * sin(0.311 * t) + 0.11 * sin(0.733 * t + 2.1),
        0.20 * sin(0.271 * t + 1.3) + 0.10 * sin(0.617 * t + 4.0),
    );
    let ro = vec3<f32>(sway, z0);
    // Look a touch ahead of the sway, with a slow roll.
    let sp = (in.uv - vec2<f32>(0.5)) * 2.0 * vec2<f32>(aspect, 1.0);
    var rd = normalize(vec3<f32>(sp.x / 1.35, sp.y / 1.35, 1.0));
    let yaw = 0.10 * sin(0.211 * t + 0.5);
    let pitch = 0.08 * sin(0.177 * t + 3.1);
    let roll = 0.12 * sin(0.093 * t + 1.0);
    let cy = cos(yaw);
    let sy = sin(yaw);
    rd = vec3<f32>(rd.x * cy + rd.z * sy, rd.y, -rd.x * sy + rd.z * cy);
    let cp = cos(pitch);
    let spch = sin(pitch);
    rd = vec3<f32>(rd.x, rd.y * cp - rd.z * spch, rd.y * spch + rd.z * cp);
    let cr = cos(roll);
    let sr = sin(roll);
    rd = vec3<f32>(rd.x * cr - rd.y * sr, rd.x * sr + rd.y * cr, rd.z);

    // March: 40 steps, no shadows.
    var dist = 0.0;
    var hit = false;
    var p = ro;
    for (var i = 0; i < 40; i = i + 1) {
        p = ro + rd * dist;
        let d = sdf(p);
        if (d < 0.0015 * (1.0 + dist)) {
            hit = true;
            break;
        }
        dist = dist + d * 0.95;
        if (dist > 14.0) {
            break;
        }
    }

    // Deep down the pipe: the far glow of the next section.
    var rgb = u.accents[0] * 0.12;
    if (hit) {
        let rho = length(p.xy);
        let theta = atan2(p.y, p.x);
        let zz = fract(p.z + 0.5) - 0.5;
        let on_rib = length(vec2<f32>(rho - 0.97, zz)) - 0.05 < RADIUS - rho;

        // The wall: twelve sectors, one accent each around the ring,
        // brightened to brushed metal; welds where the sectors meet and at
        // each rib plane.
        let sector = u32(floor((theta / TAU + 0.5) * 12.0)) % 12u;
        var wall = u.accents[sector % 3u] * 0.58;
        wall = wall * (0.80 + 0.3 * f32((sector * 7u) % 5u) * 0.1);
        let weld_a = 1.0 - smoothstep(0.0, 0.012, abs(fract((theta / TAU + 0.5) * 12.0 + 0.5) - 0.5) / 6.0 * TAU);
        let weld_z = 1.0 - smoothstep(0.0, 0.02, abs(zz));

        // The bunch: a ring of light sweeping down the pipe once a beat,
        // periodic in z with the rib spacing so the wrap is clean.
        let kick = exp(-6.0 * fract(u.beat));
        let w = abs(fract(p.z - fract(u.beat) + 0.5) - 0.5);
        let bunch = exp(-90.0 * w * w) * (0.25 + 0.75 * bass) * (0.35 + 0.65 * kick);

        if (on_rib) {
            // rib face catches the bunch light, darker bare metal otherwise
            rgb = u.accents[0] * 0.62 + u.accents[1] * (bunch * 1.6);
            rgb = rgb + u.accents[2] * (0.35 * weld_z);
        } else {
            rgb = wall + u.accents[1] * bunch + u.accents[2] * (0.20 * weld_a + 0.30 * weld_z);
        }
        // depth shade: the pipe darkens down its length
        rgb = rgb / (1.0 + dist * 0.11);
        // fade into the far glow
        let fog = 1.0 - exp(-dist * 0.22);
        rgb = mix(rgb, u.accents[0] * 0.12, fog);
    }

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.85 + 0.40 * kick) + u.accents[1] * (0.12 * kick);
    // the light at the end of the pipe
    rgb = rgb + u.accents[1] * (0.16 * exp(-2.5 * dot(sp, sp)));
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.10 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
