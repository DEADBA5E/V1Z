// native/tunnel-helicoid: a flight up the ramp of an Archimedes screw that
// never ends and never starts over, colored through the three accent colors.
//
// The helicoid is the ruled minimal surface
//   f(p) = y cos(z/c) - x sin(z/c) = 0:
// at every height it is a straight radial line, and the line turns as it
// climbs — the only ruled minimal surface, the screw of Archimedes. It walls
// a round shaft (outer cylinder, a central axle) into one spiral corridor,
// and the camera rides up the middle of it: its angle follows z/c, so the
// flight is the screw turning. One pitch is 2 pi c units of z, so that is the
// zoom-period and at the wrap nothing changes. A light runs up the rail where
// the blade meets the outer wall, once a beat, its pattern one pitch long.
//
// zoom-period: 5.026548245743669

const TAU: f32 = 6.283185307179586;
const PITCH_C: f32 = 0.8; // the helicoid's c: pitch is 2 pi c
const PERIOD: f32 = 5.026548245743669; // TAU * PITCH_C
const R_OUT: f32 = 1.0;
const R_AXLE: f32 = 0.14;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// Distances to the three walls: outer shaft, axle, blade. The blade's
// |grad f| is sqrt(1 + (rho/c)^2), so its quotient is a safe step.
fn sdf(p: vec3<f32>) -> vec2<f32> {
    let rho = length(p.xy);
    let th = p.z / PITCH_C;
    let f = p.y * cos(th) - p.x * sin(th);
    let blade = abs(f) / sqrt(1.0 + (rho * rho) / (PITCH_C * PITCH_C));
    let outer = R_OUT - rho;
    let axle = rho - R_AXLE;
    let d = min(min(outer, axle), blade);
    // 1: outer wall, 2: axle, 3: blade
    var which = 3.0;
    if (outer < axle && outer < blade) {
        which = 1.0;
    } else if (axle < blade) {
        which = 2.0;
    }
    return vec2<f32>(d, which);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let bass = clamp(u.bass, 0.0, 1.0);

    // The camera rides the corridor: opposite the blade, mid-shaft, its angle
    // following z/c (a whole turn per pitch, so the wrap is clean).
    let z0 = u.zoom;
    let rho_c = 0.48 + 0.07 * sin(0.231 * t + 1.9);
    let phi_c = z0 / PITCH_C + 1.5707963267948966;
    let ro = vec3<f32>(rho_c * cos(phi_c), rho_c * sin(phi_c), z0);
    let sp = (in.uv - vec2<f32>(0.5)) * 2.0 * vec2<f32>(aspect, 1.0);
    var rd = normalize(vec3<f32>(sp.x / 1.35, sp.y / 1.35, 1.0));
    // look along the corridor: pitch up the ramp's slope (rho/c at the
    // camera) and a slow sway; roll locks to the screw plus a sway
    let climb = atan(rho_c / PITCH_C) * 0.85;
    let yaw = 0.08 * sin(0.191 * t + 0.4);
    let cy = cos(yaw);
    let sy = sin(yaw);
    rd = vec3<f32>(rd.x * cy + rd.z * sy, rd.y, -rd.x * sy + rd.z * cy);
    let cp = cos(climb + 0.05 * sin(0.257 * t + 2.2));
    let spc = sin(climb + 0.05 * sin(0.257 * t + 2.2));
    rd = vec3<f32>(rd.x, rd.y * cp - rd.z * spc, rd.y * spc + rd.z * cp);
    let roll = phi_c + 0.10 * sin(0.113 * t + 3.3);
    let cr = cos(roll);
    let sr = sin(roll);
    rd = vec3<f32>(rd.x * cr - rd.y * sr, rd.x * sr + rd.y * cr, rd.z);

    var dist = 0.0;
    var hit = false;
    var p = ro;
    var which = 0.0;
    for (var i = 0; i < 52; i = i + 1) {
        p = ro + rd * dist;
        let dw = sdf(p);
        if (dw.x < 0.0016 * (1.0 + dist)) {
            hit = true;
            which = dw.y;
            break;
        }
        dist = dist + dw.x * 0.9;
        if (dist > 13.0) {
            break;
        }
    }

    var rgb = u.accents[0] * 0.14;
    if (hit) {
        let rho = length(p.xy);
        let th = p.z / PITCH_C;
        let kick = exp(-6.0 * fract(u.beat));
        // the light running up the rail, one pitch of pattern
        let w = abs(fract((p.z - fract(u.beat) * PERIOD) / PERIOD + 0.5) - 0.5) * PERIOD;
        let pulse = exp(-0.8 * w * w) * (0.25 + 0.75 * bass) * (0.35 + 0.65 * kick);

        if (which < 1.5) {
            // the outer wall: panel rings, and the glowing rail where the
            // blade meets it (a helix of angle th = z/c)
            let rings = 1.0 - smoothstep(0.0, 0.03, abs(fract(p.z / (PERIOD / 8.0) + 0.5) - 0.5) * (PERIOD / 8.0));
            let phi = atan2(p.y, p.x);
            let dang = abs(fract((phi - th) / TAU + 0.5) - 0.5) * TAU;
            let rail = exp(-30.0 * dang * dang * rho * rho);
            rgb = u.accents[0] * 0.32 + u.accents[2] * (0.40 * rings);
            rgb = rgb + u.accents[1] * (rail * (0.5 + 1.3 * pulse));
        } else if (which < 2.5) {
            // the axle: a spiral groove winds down it with the blade
            let phi = atan2(p.y, p.x);
            let dang = abs(fract((phi - th) / TAU + 0.5) - 0.5) * TAU;
            let groove = exp(-60.0 * dang * dang * R_AXLE * R_AXLE);
            rgb = u.accents[2] * 0.34 + u.accents[1] * (groove * (0.55 + 1.0 * pulse));
        } else {
            // the blade: tread grooves across it, sinking toward the axle
            let tread = 0.75 + 0.25 * cos(TAU * rho / 0.11);
            var base = gradient(0.45 * rho + 3.0 * fract(p.z / PERIOD));
            base = base * tread;
            // the blade edge (near the axle) carries the pulse too
            let edge = exp(-28.0 * (rho - R_AXLE) * (rho - R_AXLE));
            rgb = base * 0.75 + u.accents[1] * (edge * (0.4 + pulse));
            // shade the underside
            let f = p.y * cos(th) - p.x * sin(th);
            rgb = rgb * (0.75 + 0.25 * sign(f) * sign(rd.z));
        }
        rgb = rgb / (1.0 + dist * 0.15);
        let fog = 1.0 - exp(-dist * 0.26);
        rgb = mix(rgb, u.accents[0] * 0.14, fog);
    }

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.85 + 0.40 * kick) + u.accents[1] * (0.12 * kick);
    // the light at the end of the shaft
    rgb = rgb + u.accents[1] * (0.15 * exp(-2.2 * dot(sp, sp)));
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.10 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
