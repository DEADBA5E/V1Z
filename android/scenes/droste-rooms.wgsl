// native/droste-rooms: an enfilade of rooms without end — the picture on the
// wall holds the room, which holds the picture. A zoom that never ends and
// never starts over, colored through the three accent colors.
//
// The classic Droste recursion, made square: the walls of one room are the
// annulus between two Chebyshev circles |z|_inf = 3^k and 3^(k-1), and the
// far wall's picture is the next annulus in. Magnify by 3 and the picture is
// the same, so the picture repeats every ln 3 e-folds with no turn, and
// u.zoom is kept inside that period: at the wrap nothing changes.
//
// zoom-period: 1.0986122886681098
//
// The pixel is carried as its offset from the centre; the log of the square
// radius gives the room and the place within it, and f32 holds it however
// deep. A door on the right wall spills lamplight, a night window on the left
// takes the treble, and the frames sink into a warm haze at the corridor's
// end.

const LN3: f32 = 1.0986122886681098;
const PERIOD: f32 = 1.0986122886681098;
const TURN: f32 = 0.0;
const WIDTH: f32 = 2.6;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// inside a (t,a) rectangle, 0 outside: a soft box mask
fn box_mask(t: f32, a: f32, t0: f32, t1: f32, a0: f32, a1: f32, soft: f32) -> f32 {
    let dt = min(t - t0, t1 - t);
    let da = min(a - a0, a1 - a);
    let d = min(dt, da);
    return smoothstep(0.0, soft, d);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // how far through the period: 0 to 1
    let through = clamp(u.zoom / PERIOD, 0.0, 1.0);
    let turn = TURN * through;
    let scale = WIDTH * exp(-PERIOD * through);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let d = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale;

    // square polar coordinates: R the Chebyshev radius, a the wall and the
    // place along it ([0,4): right, top, left, bottom, counterclockwise)
    let ax = abs(d.x);
    let ay = abs(d.y);
    let r = max(ax, ay);
    var side: f32 = 0.0;
    var along: f32 = 0.0;
    if (ax >= ay) {
        if (d.x >= 0.0) {
            side = 0.0; along = d.y / max(r, 1e-9);
        } else {
            side = 2.0; along = -d.y / max(r, 1e-9);
        }
    } else {
        if (d.y >= 0.0) {
            side = 1.0; along = -d.x / max(r, 1e-9);
        } else {
            side = 3.0; along = d.x / max(r, 1e-9);
        }
    }
    let a = side + (along + 1.0) * 0.5;

    // the room and the place within it: t = 0 at the far wall's picture
    // frame, t = 1 at the portal behind
    let uu0 = log(max(r, 1e-9)) / LN3;
    let t = uu0 - floor(uu0);
    // physical depth, clean across the wrap: one room deeper at the end of
    // the period is the same room
    let phys = uu0 + through;

    // wall paint: brighter toward the portal, the cool accent warmed down
    var wall = u.accents[0] * (0.16 + 0.30 * t);
    // ceiling shadow and floor sheen
    let ceil = smoothstep(0.9, 1.1, a) * (1.0 - smoothstep(1.9, 2.1, a));
    let floor_m = smoothstep(2.9, 3.1, a) * (1.0 - smoothstep(3.9, 4.1, a + 4.0 * step(a, 0.5)));
    wall = wall * (1.0 - 0.45 * ceil);
    wall = wall + u.accents[2] * (0.05 * floor_m * (1.0 - t));

    // a kick on the beat: the lamplight swells
    let kick = exp(-6.0 * fract(u.beat));

    // the door on the right wall, warm light spilling from the next room
    let door = box_mask(t, a, 0.16, 0.64, 0.26, 0.66, 0.02);
    let door_in = box_mask(t, a, 0.20, 0.60, 0.30, 0.62, 0.02);
    var rgb = wall;
    rgb = mix(rgb, u.accents[2] * 0.30, door * 0.8);
    rgb = mix(rgb, u.accents[1] * (0.42 + 0.20 * kick), door_in * 0.85);

    // the night window on the left wall, taking the treble
    let win = box_mask(t, a, 0.22, 0.70, 2.28, 2.72, 0.02);
    let pane = box_mask(t, a, 0.26, 0.66, 2.32, 2.68, 0.02);
    let mull = min(abs(t - 0.46) * 3.0, abs(a - 2.5));
    let glass = u.accents[2] * (0.30 + 0.25 * u.treb) * (0.4 + 0.6 * smoothstep(0.0, 0.04, mull));
    rgb = mix(rgb, u.accents[0] * 0.10, win * 0.85);
    rgb = mix(rgb, glass, pane * 0.9);

    // the sconce: a warm glow where the door wall meets the ceiling
    let gd = (t - 0.78) * (t - 0.78) * 2.2 + (a - 0.72) * (a - 0.72);
    let lamp = exp(-14.0 * gd);
    rgb = rgb + u.accents[1] * (lamp * (0.5 + 0.45 * kick));

    // portal moldings: a bright frame at each opening
    let mold = exp(-t * 26.0) + exp(-(1.0 - t) * 26.0);
    rgb = rgb + u.accents[2] * (0.22 * mold);

    // depth: rooms sink into the haze, and detail thinner than a few pixels
    // melts away; the corridor ends in one warm light
    let shade = clamp(exp(0.26 * min(phys, 1.5)), 0.0, 1.0);
    let melt = smoothstep(-9.0, -6.5, phys);
    rgb = mix(u.accents[0] * 0.10, rgb * shade, melt);
    let pix = scale / u.resolution.x;
    let glow0 = exp(-0.5 * r * r / (9.0 * pix * pix));
    rgb = rgb + u.accents[1] * (0.30 * glow0 * (0.7 + 0.5 * kick));

    rgb = rgb * (0.80 + 0.30 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
