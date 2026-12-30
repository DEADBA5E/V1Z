// native/bulb-sponge: the Menger sponge raymarched in three dimensions,
// lit through the three accent colors.
//
// The Menger sponge is the cube [0,1]^3 with the middle of every face and
// the centre bored out, over and over: the set of points no ternary level of
// which has two coordinates with digit 1. This scene marches its distance
// field from a camera that orbits it slowly on two irrational frequencies;
// the bass pulls the camera in toward the sponge. The surface is shaded
// with the cool accent in its voids, the mid accent as key light, and the
// hot accent on its rims and speculars.
//
// Nothing here is a deep point: the camera stays at the size of the cube,
// and f32 holds it exactly.

const ITERS: i32 = 5;
const MAXSTEPS: i32 = 32;

// Signed distance from p to a box centred at the origin of half-extent b.
fn sd_box(p: vec3<f32>, b: vec3<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}

// The Menger sponge's distance field: the outer box, then the cross of
// every level bored out of it.
fn spongeDE(p: vec3<f32>) -> f32 {
    var d: f32 = sd_box(p, vec3<f32>(1.0));
    var s: f32 = 1.0;
    for (var i: i32 = 0; i < ITERS; i = i + 1) {
        let m = p * s;
        let a = m - 2.0 * floor(m * 0.5) - 1.0;
        s = s * 3.0;
        let r = abs(1.0 - 3.0 * abs(a));
        let da = max(r.x, r.y);
        let db = max(r.y, r.z);
        let dc = max(r.z, r.x);
        let c = (min(da, min(db, dc)) - 1.0) / s;
        d = max(d, c);
    }
    return d;
}

// March the ray to the sponge's surface; -1 when it never hits.
fn march(ro: vec3<f32>, rd: vec3<f32>) -> f32 {
    // the sponge sits inside the sphere of radius 1.9: skip rays that miss it
    let b = dot(ro, rd);
    let c = dot(ro, ro) - 1.9 * 1.9;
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
        let d = spongeDE(ro + rd * t);
        if (d < 0.0015) {
            return t;
        }
        t = t + d * 0.8;
        if (t > tmax) {
            break;
        }
    }
    return -1.0;
}

// The surface normal by the distance field's gradient.
fn normal(p: vec3<f32>) -> vec3<f32> {
    let e = 0.001;
    let d = spongeDE(p);
    return normalize(vec3<f32>(
        spongeDE(p + vec3<f32>(e, 0.0, 0.0)) - d,
        spongeDE(p + vec3<f32>(0.0, e, 0.0)) - d,
        spongeDE(p + vec3<f32>(0.0, 0.0, e)) - d
    ));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * 2.0;
    // a camera that orbits on two irrational frequencies, the bass pulling
    // it in toward the sponge
    let a1 = u.time * 0.16;
    let a2 = u.time * 0.097 + 2.2;
    let dist = 3.2 - 0.6 * u.bass;
    let ro = dist * vec3<f32>(cos(a1) * cos(a2), sin(a2) * 0.9, sin(a1) * cos(a2));
    let ta = vec3<f32>(0.0);
    let ww = normalize(ta - ro);
    let uu = normalize(cross(ww, vec3<f32>(0.0, 1.0, 0.0)));
    let vv = cross(uu, ww);
    let rd = normalize(p.x * aspect * uu + p.y * vv + 1.5 * ww);

    var rgb: vec3<f32> = u.accents[0] * 0.05;
    let t = march(ro, rd);
    if (t > 0.0) {
        let hit = ro + rd * t;
        let n = normal(hit);
        let view = -rd;
        // the key light rides with the camera, so the side we see is always lit
        let light = normalize(ro + vec3<f32>(0.6, 1.0, 0.4));
        let diff = max(dot(n, light), 0.0);
        let rim = pow(1.0 - max(dot(n, view), 0.0), 2.2);
        let spec = pow(max(dot(reflect(-light, n), view), 0.0), 22.0);
        rgb = u.accents[0] * 0.14
            + u.accents[1] * (0.65 * diff)
            + u.accents[2] * (0.55 * rim + 0.6 * spec);
        // a little distance fog pulls the far side toward the cool accent
        let fog = 1.0 - exp(-0.3 * t * t);
        rgb = mix(rgb, u.accents[0] * 0.05, fog * 0.4);
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.75 + 0.4 * kick) + u.accents[1] * (0.15 * kick);
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.07 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
