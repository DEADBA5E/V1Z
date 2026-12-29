// native/tunnel-nautilus: a flight into a golden logarithmic spiral duct
// that never ends and never starts over, colored through the three accent
// colors.
//
// The duct's centerline is the equiangular spiral r = e^(b theta), b chosen
// so the radius grows by phi^4 a turn (the chambered nautilus's spiral): the
// duct is exactly self-similar — its tube radius is proportional to r — so
// flying one turn inward (ln phi^4 e-folds of u.zoom) returns the same
// picture, and that is the zoom-period. Thirteen septa a turn wall the duct
// into chambers, as the nautilus walls its shell; a light walks the chambers
// once a beat (thirteen divides the turn, so the wrap is clean). The camera
// looks down the spiral's tangent, which meets the radius at a constant
// angle — that is what equiangular means.
//
// zoom-period: 1.9248476552385652

const TAU: f32 = 6.283185307179586;
const B: f32 = 0.30634896253118311; // ln(phi^4) / 2 pi
const PERIOD: f32 = 1.9248476552385652; // 4 ln phi: one turn in
const CHAMBERS: f32 = 13.0;
const TUBE: f32 = 0.17; // tube radius, in units of r

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The duct: distance to the tube wall (positive inside), with the septa.
// th_c is the camera's angle, choosing the branch of theta near it.
fn sdf(p: vec3<f32>, th_c: f32) -> vec2<f32> {
    let r = max(length(p.xz), 1e-4);
    let th_raw = atan2(p.z, p.x);
    let th = th_raw + TAU * floor((th_c - th_raw) / TAU + 0.5);
    let uu = (log(r) - B * th) / sqrt(1.0 + B * B); // spiral offset, in ln r
    let w_in = r * uu; // in-plane distance from the centerline
    let cross = length(vec2<f32>(w_in, p.y));
    let tube = TUBE * r - cross;
    // the septa: discs across the duct, thirteen a turn
    let dth = TAU / CHAMBERS;
    let m = floor(th / dth + 0.5);
    let da = th - m * dth;
    let plane = r * abs(da);
    let septum = max(plane, -tube);
    return vec2<f32>(min(tube, septum), floor(th / dth));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let bass = clamp(u.bass, 0.0, 1.0);

    // The camera rides the centerline inward: r = e^s, theta = s / b, with
    // s = -zoom, so one period of zoom is one turn in.
    let s_c = -u.zoom;
    let r_c = exp(s_c);
    let th_c = s_c / B;
    let er = vec2<f32>(cos(th_c), sin(th_c));
    let et = vec2<f32>(-er.y, er.x);
    // a small sway across the tube
    let sway = vec2<f32>(
        0.05 * sin(0.277 * t + 0.9) + 0.02 * sin(0.619 * t + 2.5),
        0.05 * sin(0.241 * t + 3.6) + 0.02 * sin(0.587 * t + 1.1),
    );
    let cpos = er * r_c + et * (sway.x * r_c);
    let ro = vec3<f32>(cpos.x, sway.y * r_c, cpos.y);
    // the inward tangent: constant angle to the radius
    let tang = normalize(vec2<f32>(-(B * er.x + et.x), -(B * er.y + et.y)));
    let fwd = normalize(vec3<f32>(tang.x, 0.0, tang.y));
    let up0 = vec3<f32>(0.0, 1.0, 0.0);
    let right = normalize(cross(fwd, up0));
    let up = cross(right, fwd);
    let sp = (in.uv - vec2<f32>(0.5)) * 2.0 * vec2<f32>(aspect, 1.0);
    var rd = normalize(fwd * 1.30 + right * sp.x + up * sp.y);
    let roll = 0.10 * sin(0.131 * t + 1.7);
    rd = normalize(rd + right * (roll * sp.y * 0.3) - up * (roll * sp.x * 0.3));

    var dist = 0.0;
    var hit = false;
    var p = ro;
    var chamber = 0.0;
    let maxd = 8.0 * r_c;
    for (var i = 0; i < 48; i = i + 1) {
        p = ro + rd * dist;
        let dn = sdf(p, th_c);
        if (dn.x < 0.0015 * r_c * (1.0 + dist)) {
            hit = true;
            chamber = dn.y;
            break;
        }
        dist = dist + dn.x * 0.8;
        if (dist > maxd) {
            break;
        }
    }

    // the throat of the spiral: a deep glow at the vanishing point
    var rgb = u.accents[0] * 0.14 + u.accents[1] * (0.15 * exp(-2.0 * dot(sp, sp)));
    if (hit) {
        let r = max(length(p.xz), 1e-4);
        let th_raw = atan2(p.z, p.x);
        let th = th_raw + TAU * floor((th_c - th_raw) / TAU + 0.5);
        let uu = (log(r) - B * th) / sqrt(1.0 + B * B);
        let w_in = r * uu;
        let cross = length(vec2<f32>(w_in, p.y));
        let psi = atan2(p.y, w_in + 1e-6); // around the tube
        let dth = TAU / CHAMBERS;
        let da = abs(th - floor(th / dth + 0.5) * dth);
        let on_septum = r * da < TUBE * r - cross;

        // the light walking the chambers, one a beat, thirteen to the turn
        let kick = exp(-6.0 * fract(u.beat));
        let walk = fract(chamber / CHAMBERS - fract(u.beat) + 0.5) - 0.5;
        let pulse = exp(-90.0 * walk * walk) * (0.25 + 0.75 * bass) * (0.30 + 0.50 * kick);

        if (on_septum) {
            // a chamber wall: pearly, veined, catching the walking light
            let vein = 0.6 + 0.4 * cos(TAU * 5.0 * cross / (TUBE * r));
            rgb = u.accents[2] * (0.42 * vein) + u.accents[1] * (pulse * 0.9);
        } else {
            // the duct wall: chambered bands, seams around the tube
            let band = 0.65 + 0.35 * cos(TAU * fract(chamber / CHAMBERS) * 3.0);
            var wallc = gradient(fract(chamber / CHAMBERS) * 2.4) * 0.45 * band;
            let seam = 1.0 - smoothstep(0.0, 0.10, abs(fract(psi / TAU * 8.0 + 0.5) - 0.5) / 8.0 * TAU);
            rgb = wallc + u.accents[2] * (seam * 0.26) + u.accents[1] * (pulse * 0.5);
        }
        // pearly rim light off the walls
        rgb = rgb + u.accents[2] * (0.14 * pow(cross / (TUBE * r), 3.0));
        rgb = rgb / (1.0 + dist * 0.12 / max(r_c, 1e-3));
        let fog = 1.0 - exp(-dist * 0.55 / max(r_c, 1e-3));
        rgb = mix(rgb, u.accents[0] * 0.14 + u.accents[1] * 0.04, fog);
    }

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.88 + 0.28 * kick) + u.accents[1] * (0.10 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.10 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
