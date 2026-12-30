// native/bulb-march: the power-8 Mandelbulb raymarched in three dimensions,
// lit through the three accent colors.
//
// The power-8 Mandelbulb is the set of c in R^3 for which the orbit of 0
// under z -> z^8 + c (the power taken in the bulb's spherical coordinates)
// stays bounded. This scene marches a distance estimator of that set from a
// camera that orbits it slowly on two irrational frequencies; the bass
// leans the camera in toward the bulb. The surface is shaded with the cool
// accent in its folds, the mid accent as key light, and the hot accent on
// its rims and speculars.
//
// Nothing here is a deep point: the camera stays at the size of the set,
// and f32 holds it exactly.

const ITERS: i32 = 6;
const MAXSTEPS: i32 = 40;

// The Mandelbulb's distance estimate: how far p is from the set, on the
// safe side, scaled by the orbit's growth.
fn bulbDE(p: vec3<f32>) -> f32 {
    var z: vec3<f32> = p;
    var dr: f32 = 1.0;
    var r: f32 = max(length(z), 1e-10);
    for (var i: i32 = 0; i < ITERS; i = i + 1) {
        if (r > 2.0) {
            break;
        }
        let theta = acos(clamp(z.z / r, -1.0, 1.0));
        let phi = atan2(z.y, z.x);
        let r2 = r * r;
        let r4 = r2 * r2;
        let r7 = r * r2 * r4;
        let r8 = r4 * r4;
        dr = r7 * 8.0 * dr + 1.0;
        let th = theta * 8.0;
        let ph = phi * 8.0;
        z = r8 * vec3<f32>(sin(th) * cos(ph), sin(th) * sin(ph), cos(th)) + p;
        r = max(length(z), 1e-10);
    }
    return 0.5 * log(r) * r / dr;
}

// March the ray to the bulb's surface; -1 when it never hits.
fn march(ro: vec3<f32>, rd: vec3<f32>) -> f32 {
    // the bulb sits inside the sphere of radius 2.1: skip rays that miss it
    let b = dot(ro, rd);
    let c = dot(ro, ro) - 2.1 * 2.1;
    let h = b * b - c;
    if (h < 0.0) {
        return -1.0;
    }
    let s = sqrt(h);
    let tmax = -b + s;
    if (tmax < 0.0) {
        return -1.0;
    }
    var t = max(-b - s, 0.0);
    for (var i: i32 = 0; i < MAXSTEPS; i = i + 1) {
        let d = bulbDE(ro + rd * t);
        if (d < 0.003) {
            return t;
        }
        t = t + d * 0.7;
        if (t > tmax) {
            break;
        }
    }
    return -1.0;
}

// The surface normal by the distance field's gradient.
fn normal(p: vec3<f32>) -> vec3<f32> {
    let e = 0.001;
    let d = bulbDE(p);
    return normalize(vec3<f32>(
        bulbDE(p + vec3<f32>(e, 0.0, 0.0)) - d,
        bulbDE(p + vec3<f32>(0.0, e, 0.0)) - d,
        bulbDE(p + vec3<f32>(0.0, 0.0, e)) - d
    ));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * 2.0;
    // a camera that orbits on two irrational frequencies, the bass pulling
    // it in toward the bulb
    let a1 = u.time * 0.12;
    let a2 = u.time * 0.071 + 1.7;
    let dist = 2.6 - 0.5 * u.bass;
    let ro = dist * vec3<f32>(cos(a1) * cos(a2), sin(a2) * 0.85, sin(a1) * cos(a2));
    let ta = vec3<f32>(0.0);
    let ww = normalize(ta - ro);
    let uu = normalize(cross(ww, vec3<f32>(0.0, 1.0, 0.0)));
    let vv = cross(uu, ww);
    let rd = normalize(p.x * aspect * uu + p.y * vv + 1.7 * ww);

    var rgb: vec3<f32> = u.accents[0] * 0.05;
    let t = march(ro, rd);
    if (t > 0.0) {
        let hit = ro + rd * t;
        let n = normal(hit);
        let view = -rd;
        // the key light rides with the camera, so the side we see is always lit
        let light = normalize(ro + vec3<f32>(0.7, 1.1, 0.35));
        let diff = max(dot(n, light), 0.0);
        let rim = pow(1.0 - max(dot(n, view), 0.0), 2.5);
        let spec = pow(max(dot(reflect(-light, n), view), 0.0), 18.0);
        rgb = u.accents[0] * 0.22
            + u.accents[1] * (0.9 * diff)
            + u.accents[2] * (0.7 * rim + 0.7 * spec);
        // a little distance fog pulls the far side toward the cool accent
        let fog = 1.0 - exp(-0.35 * t * t);
        rgb = mix(rgb, u.accents[0] * 0.05, fog * 0.4);
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.75 + 0.4 * kick) + u.accents[1] * (0.15 * kick);
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.07 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
