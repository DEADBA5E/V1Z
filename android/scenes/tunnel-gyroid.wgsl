// native/tunnel-gyroid: a flight down a channel of the gyroid that never ends
// and never starts over, colored through the three accent colors.
//
// The gyroid is the triply periodic minimal surface
//   g(p) = sin x cos y + sin y cos z + sin z cos x = 0,
// splitting space into two congruent labyrinths (its space group is I4_132).
// The walls are the double sheet |g| = w; the open channels are where |g| is
// large. Along x at (y, z) = (pi/2, 0) the field is exactly 1, and a straight
// channel runs the whole way: the flight rides u.zoom down it, one lattice
// constant (2 pi) per period, so at the wrap nothing changes. The bass
// thickens the walls and narrows the channel; a wave of light runs the
// channel once a beat (its pattern is 2 pi-periodic in x, like the flight).
//
// zoom-period: 6.283185307179586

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

// The gyroid field and its gradient (all from the same six trig values).
fn gval(p: vec3<f32>) -> f32 {
    let sp = sin(p);
    let cp = cos(p);
    return sp.x * cp.y + sp.y * cp.z + sp.z * cp.x;
}

fn ggrad(p: vec3<f32>) -> vec3<f32> {
    let sp = sin(p);
    let cp = cos(p);
    return vec3<f32>(
        cp.x * cp.y - sp.z * sp.x,
        cp.y * cp.z - sp.x * sp.y,
        cp.z * cp.x - sp.y * sp.z,
    );
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let bass = clamp(u.bass, 0.0, 1.0);

    // the wall's half-thickness breathes with the bass; the channel along
    // (x, pi/2, 0) stays open (its radius is 0.42 at w = 0.5)
    let w = 0.46 + 0.14 * bass;

    // The camera: x rides the zoom, a small sway inside the channel.
    let x0 = u.zoom;
    let sway = vec2<f32>(
        0.10 * sin(0.283 * t + 0.7) + 0.05 * sin(0.671 * t + 2.9),
        0.10 * sin(0.241 * t + 4.1) + 0.05 * sin(0.587 * t + 1.2),
    );
    let ro = vec3<f32>(x0, 1.5707963267948966 + sway.x, sway.y);
    let sp = (in.uv - vec2<f32>(0.5)) * 2.0 * vec2<f32>(aspect, 1.0);
    var rd = normalize(vec3<f32>(1.0, sp.y / 1.35, -sp.x / 1.35));
    let yaw = 0.09 * sin(0.197 * t + 1.0);
    let pitch = 0.08 * sin(0.163 * t + 2.7);
    let roll = 0.10 * sin(0.089 * t + 0.3);
    let cy = cos(yaw);
    let sy = sin(yaw);
    rd = vec3<f32>(rd.x * cy + rd.z * sy, rd.y, -rd.x * sy + rd.z * cy);
    let cp2 = cos(pitch);
    let sp2 = sin(pitch);
    rd = vec3<f32>(rd.x, rd.y * cp2 - rd.z * sp2, rd.y * sp2 + rd.z * cp2);
    let cr = cos(roll);
    let sr = sin(roll);
    rd = vec3<f32>(rd.x, rd.y * cr - rd.z * sr, rd.y * sr + rd.z * cr);

    // March the sheet |g| = w: step = (|g| - w) / |grad g|, conservative.
    var dist = 0.0;
    var hit = false;
    var p = ro;
    var g = 0.0;
    for (var i = 0; i < 56; i = i + 1) {
        p = ro + rd * dist;
        g = gval(p);
        let gl = max(length(ggrad(p)), 0.6);
        let d = (abs(g) - w) / gl;
        if (d < 0.0018 * (1.0 + dist)) {
            hit = true;
            break;
        }
        dist = dist + d * 0.85;
        if (dist > 11.0) {
            break;
        }
    }

    // deep in the labyrinth: a glow of the cool accent at the vanishing point
    var rgb = u.accents[0] * 0.14;
    if (hit) {
        let n = normalize(ggrad(p)) * sign(g);
        // the two labyrinths wear different ends of the palette
        let side = 0.5 + 0.5 * sign(g);
        var base = mix(
            gradient(0.05 * dist + 0.33),
            gradient(0.05 * dist + 0.66),
            side,
        );
        // crevice shade: deeper into the sheet, darker
        let open = clamp((abs(g) - w) / 0.5, 0.0, 1.0);
        base = base * (0.55 + 0.65 * open);
        // rim of grazing light
        let rim = pow(1.0 - abs(dot(n, rd)), 2.0);
        // the wave running the channel, 2 pi-periodic in x
        let kick = exp(-6.0 * fract(u.beat));
        let ww = abs(fract((p.x - fract(u.beat) * TAU) / TAU + 0.5) - 0.5) * TAU;
        let wave = exp(-1.1 * ww * ww) * (0.25 + 0.75 * bass) * (0.35 + 0.65 * kick);
        rgb = base * (0.5 + 0.5 * rim) + u.accents[2] * (rim * 0.55);
        rgb = rgb + u.accents[1] * (wave * (0.35 + 0.65 * rim));
        // depth shade and the far glow down the channel
        rgb = rgb / (1.0 + dist * 0.16);
        let fog = 1.0 - exp(-dist * 0.30);
        rgb = mix(rgb, u.accents[0] * 0.14, fog);
    }

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.85 + 0.40 * kick) + u.accents[1] * (0.12 * kick);
    // the light at the end of the channel
    rgb = rgb + u.accents[1] * (0.16 * exp(-2.2 * dot(sp, sp)));
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.10 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
