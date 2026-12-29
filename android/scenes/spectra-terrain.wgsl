// native/spectra-terrain: a landscape pushed up by the music. The ground is a
// real travelling wave field — sines at three scales, the bass long slow
// swells, the mid middle ridges, the treble a fine roughness — and the camera
// flies forward over it, so the hills roll toward and under you. The terrain
// is raymarched and shaded by its own slope under a low sun: valleys fall
// into the cool accent, peaks catch the warm one, and the far hills dissolve
// into the accents as fog. The bass lifts the whole swell and hurries the
// flight; a kick brightens the ridges the way a loud bass does a floor.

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

// The terrain's height at (x, z), the waves travelling as z scrolls by.
fn hgt(x: f32, z: f32) -> f32 {
    var h = 0.0;
    // bass: two long slow swells
    h += (0.16 + 0.34 * u.bass) * sin(0.45 * x + 0.85 * z + 0.3);
    h += (0.13 + 0.26 * u.bass) * sin(0.95 * x - 0.55 * z + 1.7);
    // mid: two middle ridges
    h += (0.08 + 0.17 * u.mid) * sin(1.8 * x + 1.4 * z + 0.9);
    h += (0.05 + 0.12 * u.mid) * sin(2.6 * x + 2.2 * z + 2.3);
    // treb: three fine ribs riding the larger forms
    h += (0.04 + 0.11 * u.treb) * sin(4.2 * x - 3.6 * z + 2.4);
    h += (0.03 + 0.08 * u.treb) * sin(6.5 * x + 5.2 * z + 1.1);
    h += (0.02 + 0.05 * u.treb) * sin(9.0 * x - 7.0 * z + 0.6);
    return h;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let uv = in.uv;
    let horizon = 0.50;

    // the view ray: forward and down toward the ground, the sky above
    let dir = normalize(vec3<f32>((uv.x - 0.5) * 1.7, (horizon - uv.y) * 1.2, 1.0));
    let camh = 0.66;
    let flow = u.time * (0.5 + 0.7 * u.bass);
    let kick = exp(-6.0 * fract(u.beat));

    // raymarch the wave field, then refine the hit
    var t = 0.4;
    var hit = false;
    for (var i: i32 = 0; i < 48; i = i + 1) {
        let x = dir.x * t;
        let z = dir.z * t;
        let y = camh + dir.y * t;
        if (y < hgt(x, z + flow)) {
            hit = true;
            break;
        }
        t += 0.35;
    }
    if (hit) {
        var lo = t - 0.35;
        var hi = t;
        for (var i: i32 = 0; i < 5; i = i + 1) {
            let m = 0.5 * (lo + hi);
            let x = dir.x * m;
            let z = dir.z * m;
            let y = camh + dir.y * m;
            if (y < hgt(x, z + flow)) {
                hi = m;
            } else {
                lo = m;
            }
        }
        t = 0.5 * (lo + hi);
    }

    let x = dir.x * t;
    let z = dir.z * t;
    let h = hgt(x, z + flow);

    if (!hit) {
        // the sky: a dusk wash of the accents, the sun glowing near the horizon
        let sun = exp(-dot(uv - vec2<f32>(0.40, horizon - 0.09), uv - vec2<f32>(0.40, horizon - 0.09)) * 120.0);
        var sky = gradient(0.30 + uv.y * 0.7);
        sky = mix(sky, u.accents[1] * 0.7 + u.accents[2] * 0.35, smoothstep(horizon + 0.18, horizon - 0.05, uv.y));
        sky = sky + u.accents[2] * (sun * (0.6 + 0.4 * u.mid));
        return vec4<f32>(sky * u.fade, u.fade);
    }

    // the slope, for the light
    let e = 0.05;
    let nx = hgt(x + e, z + flow) - hgt(x - e, z + flow);
    let nz = hgt(x, z + e + flow) - hgt(x, z - e + flow);
    let n = normalize(vec3<f32>(-nx / (2.0 * e), 1.0, -nz / (2.0 * e)));
    let l = normalize(vec3<f32>(0.45, 0.8, 0.3));
    let diffuse = max(dot(n, l), 0.0);
    let spec = pow(max(dot(n, normalize(l + vec3<f32>(0.0, 0.0, 1.0))), 0.0), 28.0);

    // the land: valleys cool and deep, peaks warm and lit
    let land = mix(u.accents[1] * 0.30, u.accents[2] * 0.78, smoothstep(-0.45, 0.55, h));
    let fog = 1.0 - exp(-t * 0.11);
    let fogcol = mix(u.accents[0] * 0.7, u.accents[1] * 0.9, 0.55);
    // steep slopes read dark on one face and lit on the other, so the ridges stand out
    let relief = 0.06 + 1.05 * diffuse;
    var rgb = mix(land * relief, fogcol, fog);
    // the sun glints off the ridges, and the kick brightens them
    rgb = rgb + u.accents[2] * (spec * 0.55 * (1.0 - fog));
    rgb = rgb * (0.85 + 0.25 * kick) + u.accents[2] * (0.10 * kick * diffuse * (1.0 - fog));
    return vec4<f32>(rgb * u.fade, u.fade);
}
