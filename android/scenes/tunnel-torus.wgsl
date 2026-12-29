// native/tunnel-torus: a flight around a toroidal ring corridor that never
// ends and never starts over, colored through the three accent colors.
//
// The corridor is the inside of a torus of major radius R and tube radius r:
// a ring accelerator the size of a building, seen from within. The camera
// rides the major circle (one e-fold of u.zoom is one unit of arc, so the
// zoom-period is the circumference), banked into the curve like a bobsled.
// Rib rings every eighth of a lap carry the pulse: a train of light running
// the ring once a beat. Panel seams grid the tube; the far side of the ring
// is always in view, curving overhead — the corridor never ends because it
// closes on itself, and at the wrap nothing changes.
//
// zoom-period: 15.079644737231007

const TAU: f32 = 6.283185307179586;
const R_MAJOR: f32 = 2.4;
const R_TUBE: f32 = 0.85;
const PERIOD: f32 = 15.079644737231007; // TAU * R_MAJOR

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The corridor: the torus tube, with a rib ring every PERIOD/64 of arc.
fn sdf(p: vec3<f32>, phi_c: f32) -> f32 {
    let rho = length(p.xz);
    let uc = length(vec2<f32>(rho - R_MAJOR, p.y)); // distance to the tube's circle
    let tube = R_TUBE - uc; // positive inside the corridor: distance to its wall
    // arc distance to the nearest rib plane, on the branch nearest the camera
    let phi = atan2(p.z, p.x) + TAU * floor((phi_c - atan2(p.z, p.x)) / TAU + 0.5);
    let lane = PERIOD / 64.0;
    let w = (fract(phi * R_MAJOR / lane + 0.5) - 0.5) * lane;
    let rib = length(vec2<f32>(uc - (R_TUBE - 0.055), w)) - 0.05;
    return min(tube, rib);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let bass = clamp(u.bass, 0.0, 1.0);

    // The camera on the major circle, swaying a little in the tube, banked in.
    let phi_c = u.zoom / R_MAJOR;
    let radial = -0.12 + 0.10 * sin(0.271 * t + 1.1);
    let high = 0.10 * sin(0.313 * t + 3.7);
    let ro = vec3<f32>((R_MAJOR + radial) * cos(phi_c), high, (R_MAJOR + radial) * sin(phi_c));
    // forward is the major circle's tangent, inward-banked
    let fwd = normalize(vec3<f32>(-sin(phi_c), 0.0, cos(phi_c)));
    let out = normalize(vec3<f32>(cos(phi_c), 0.0, sin(phi_c)));
    let sp = (in.uv - vec2<f32>(0.5)) * 2.0 * vec2<f32>(aspect, 1.0);
    let bank = 0.42 + 0.06 * sin(0.141 * t);
    let up = normalize(vec3<f32>(out.x * sin(bank), cos(bank), out.z * sin(bank)));
    let right = normalize(cross(fwd, up));
    var rd = normalize(fwd * 1.25 + right * sp.x + up * sp.y);
    let yaw = 0.07 * sin(0.173 * t + 0.8);
    let pitch = 0.06 * sin(0.211 * t + 2.6);
    rd = normalize(rd + right * yaw + up * pitch);

    var dist = 0.0;
    var hit = false;
    var p = ro;
    for (var i = 0; i < 48; i = i + 1) {
        p = ro + rd * dist;
        let d = sdf(p, phi_c);
        if (d < 0.0016 * (1.0 + dist)) {
            hit = true;
            break;
        }
        dist = dist + d * 0.95;
        if (dist > 14.0) {
            break;
        }
    }

    var rgb = u.accents[0] * 0.14;
    if (hit) {
        let rho = length(p.xz);
        let q = vec2<f32>(rho - R_MAJOR, p.y);
        let uc = length(q);
        let phi = atan2(p.z, p.x) + TAU * floor((phi_c - atan2(p.z, p.x)) / TAU + 0.5);
        let psi = atan2(q.y, q.x); // around the tube: 0 faces outward
        let lane = PERIOD / 64.0;
        let w = (fract(phi * R_MAJOR / lane + 0.5) - 0.5) * lane;
        let on_rib = length(vec2<f32>(uc - (R_TUBE - 0.055), w)) - 0.05 < R_TUBE - uc;

        // the pulse train: one ring of light per beat, eight per lap
        let kick = exp(-6.0 * fract(u.beat));
        let lane8 = PERIOD / 8.0;
        let wp = (fract((phi * R_MAJOR - fract(u.beat) * lane8) / lane8 + 0.5) - 0.5) * lane8;
        let pulse = exp(-0.20 * wp * wp) * (0.25 + 0.75 * bass) * (0.30 + 0.50 * kick);

        if (on_rib) {
            rgb = u.accents[0] * 0.38 + u.accents[1] * (pulse * 1.1);
        } else {
            // panels: 24 sectors around the tube, accent by third
            let sect = u32(floor((psi / TAU + 0.5) * 24.0)) % 24u;
            var wall = u.accents[sect % 3u] * 0.28;
            // seams: around the tube and across it
            let seam_a = 1.0 - smoothstep(0.0, 0.03, abs(fract((psi / TAU + 0.5) * 24.0 + 0.5) - 0.5) / 24.0 * TAU * R_TUBE);
            let seam_b = 1.0 - smoothstep(0.0, 0.02, abs(w));
            // the window band on the outer equator glows with the pulse
            let band = exp(-18.0 * psi * psi) * step(0.0, cos(psi));
            rgb = wall + u.accents[2] * (0.40 * seam_a + 0.55 * seam_b);
            rgb = rgb + u.accents[1] * (pulse * (0.25 + 0.8 * band));
        }
        rgb = rgb / (1.0 + dist * 0.14);
        let fog = 1.0 - exp(-dist * 0.24);
        rgb = mix(rgb, u.accents[0] * 0.14, fog);
    }

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.88 + 0.30 * kick) + u.accents[1] * (0.10 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.10 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
