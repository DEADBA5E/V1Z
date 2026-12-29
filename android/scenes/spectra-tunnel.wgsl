// native/spectra-tunnel: a tunnel you fly through, its walls the three bands.
// The wall is a tube whose radius swells and shrinks with three travelling
// waves along its length — the bass a wide slow swell, the mid a middle
// ring, the treble a fine ripple — so flying forward is flying through the
// music: each band is a ring system on the wall, and the beat pushes the
// whole tunnel ahead a little harder. A 1D raymarch along the view ray (the
// camera looks straight down the tube, so a ray's angle and its depth to the
// wall are one equation) finds the wall; the rings are lit by their slope as
// the light comes down the bore, and the far end dissolves into the accents
// as fog.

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

// The wall's radius at depth z and angle th.
fn wall(z: f32, th: f32) -> f32 {
    let a = 0.50 + 0.22 * u.bass * sin(2.7 * z + 3.0 * th);
    let b = 0.18 * u.mid * sin(4.6 * z + 2.0 * th + 1.3);
    let c = 0.12 * u.treb * sin(7.5 * z + th);
    return a + b + c;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let rr = length(p);
    let th = atan2(p.y, p.x);
    let flow = u.time * (0.75 + 1.1 * u.bass); // the beat pushes the tunnel on

    let kick = exp(-6.0 * fract(u.beat));

    // raymarch the ray straight down the tube: the wall is where rr * t = wall(t)
    var t = 0.07;
    var hit = false;
    for (var i: i32 = 0; i < 48; i = i + 1) {
        let z = t + flow;
        if (rr * t > wall(z, th)) {
            hit = true;
            break;
        }
        t = t + 0.22;
    }
    if (hit) {
        var lo = t - 0.22;
        var hi = t;
        for (var i: i32 = 0; i < 6; i = i + 1) {
            let m = 0.5 * (lo + hi);
            let z = m + flow;
            if (rr * m > wall(z, th)) {
                hi = m;
            } else {
                lo = m;
            }
        }
        t = 0.5 * (lo + hi);
    } else {
        t = 12.0;
    }

    let z = t + flow;
    // slope of the wall: how the rings catch the light coming down the bore
    let e = 0.05;
    let slope = (wall(z + e, th) - wall(z - e, th)) / (2.0 * e);
    let shade = 0.55 + 0.55 * clamp(slope * 2.5, -1.0, 1.0);

    // depth fog: the far end glows with the accents
    let fog = 1.0 - exp(-t * 0.10);
    // the wall's colour cycles along its length and around it
    let wall_col = gradient(0.5 + z * 0.35 + th / TAU * 0.8);
    let far = mix(u.accents[0] * 0.9, u.accents[1] * 1.1, 0.5);

    var rgb = mix(wall_col * (0.55 + 0.65 * shade), far, fog);
    // the nearest rings catch a rim light, and the treble a fine sparkle
    let rim = (1.0 - fog) * smoothstep(0.30, 0.02, rr);
    rgb = rgb + u.accents[2] * (0.18 * rim + 0.10 * u.treb * (1.0 - fog) * (0.5 + 0.5 * slope));
    // the kick brightens the wall toward the warm accent
    rgb = rgb * (0.82 + 0.25 * kick) + u.accents[1] * (0.16 * kick * (1.0 - fog));
    return vec4<f32>(rgb * u.fade, u.fade);
}
