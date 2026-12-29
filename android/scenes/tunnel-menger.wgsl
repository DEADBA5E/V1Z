// native/tunnel-menger: a flight down the central shaft of a Menger sponge
// that never ends and never starts over, colored through the three accent
// colors.
//
// The sponge is the unit cube's fractal: keep the twenty subcubes that touch
// a face or an edge, remove the seven that do not, and recurse. Down its
// axis runs a square shaft, open at every scale: each level's removed centre
// cube leaves the shaft, and smaller cross-shafts branch off it. The sponge
// is two units periodic along z here, so the zoom-period is 2 and at the
// wrap nothing changes. Fog eats the detail past a few cells — below a
// couple of pixels the holes would be noise — and a glow deep in the cross
// shafts breathes with the bass.
//
// zoom-period: 2.0

const TAU: f32 = 6.283185307179586;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The sponge: an infinite slab along z (|x|, |y| < 1/2), carved by four
// levels of the cross removal. Returns (distance, level that bit).
fn menger(p: vec3<f32>) -> vec2<f32> {
    var d = max(abs(p.x), abs(p.y)) - 0.5;
    var lvl = 0.0;
    var s = 1.0;
    for (var i = 0; i < 4; i = i + 1) {
        let a = (p * s) - 2.0 * floor((p * s) * 0.5) - vec3<f32>(1.0);
        s = s * 3.0;
        let r = abs(vec3<f32>(1.0) - 3.0 * abs(a));
        let da = max(r.x, r.y);
        let db = max(r.y, r.z);
        let dc = max(r.z, r.x);
        let c = (min(da, min(db, dc)) - 1.0) / s;
        if (c > d) {
            d = c;
            lvl = f32(i) + 1.0;
        }
    }
    return vec2<f32>(d, lvl);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let bass = clamp(u.bass, 0.0, 1.0);

    // The camera: z rides the zoom, held near the shaft's axis (the shaft is
    // a third of a unit wide at every scale).
    let z0 = u.zoom;
    let sway = vec2<f32>(
        0.045 * sin(0.277 * t + 1.2) + 0.02 * sin(0.631 * t + 3.8),
        0.045 * sin(0.243 * t + 4.4) + 0.02 * sin(0.587 * t + 0.6),
    );
    let ro = vec3<f32>(sway.x, sway.y, z0);
    let sp = (in.uv - vec2<f32>(0.5)) * 2.0 * vec2<f32>(aspect, 1.0);
    var rd = normalize(vec3<f32>(sp.x / 1.30, sp.y / 1.30, 1.0));
    let yaw = 0.10 * sin(0.167 * t + 2.4);
    let pitch = 0.08 * sin(0.199 * t + 0.9);
    let roll = 0.05 * sin(0.083 * t + 1.8);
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
    var lvl = 0.0;
    for (var i = 0; i < 56; i = i + 1) {
        p = ro + rd * dist;
        let dl = menger(p);
        if (dl.x < 0.0012 * (1.0 + dist)) {
            hit = true;
            lvl = dl.y;
            break;
        }
        dist = dist + dl.x * 0.85;
        if (dist > 9.0) {
            break;
        }
    }

    // deep down the shaft: a glow of the cool accent
    var rgb = u.accents[0] * 0.14;
    if (hit) {
        // color by the level that carved the wall, walking the palette, and
        // tint by the face's direction (all periodic with the sponge)
        var base = gradient(0.55 * lvl + 0.4 * fract(p.z * 0.5));
        // a cheap normal and occlusion probe for depth
        let e = 0.004;
        let nx = menger(p + vec3<f32>(e, 0.0, 0.0)).x - menger(p - vec3<f32>(e, 0.0, 0.0)).x;
        let ny = menger(p + vec3<f32>(0.0, e, 0.0)).x - menger(p - vec3<f32>(0.0, e, 0.0)).x;
        let nz = menger(p + vec3<f32>(0.0, 0.0, e)).x - menger(p - vec3<f32>(0.0, 0.0, e)).x;
        let n = normalize(vec3<f32>(nx, ny, nz));
        let probe = menger(p + n * 0.05).x;
        let ao = clamp(probe / 0.05, 0.0, 1.0);
        let rim = pow(1.0 - abs(dot(n, rd)), 2.0);
        // the glow in the cross shafts: a pulse two units of z long, the
        // sponge's own period, sweeping once a beat
        let kick = exp(-6.0 * fract(u.beat));
        let w = abs(fract((p.z - fract(u.beat) * 2.0) / 2.0 + 0.5) - 0.5) * 2.0;
        let pulse = exp(-2.2 * w * w) * (0.25 + 0.75 * bass) * (0.35 + 0.65 * kick);
        rgb = base * (0.50 + 0.45 * ao + 0.30 * rim);
        rgb = rgb + u.accents[1] * (pulse * (0.35 + 0.50 * rim));
        rgb = rgb / (1.0 + dist * 0.18);
        let fog = 1.0 - exp(-dist * 0.42);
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
