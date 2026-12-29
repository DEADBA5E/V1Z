// native/astro-reconnect: magnetic reconnection in a solar flare, colored
// through the three accent colors.
//
// When two regions of opposite magnetic field are pressed together, the
// field breaks and rejoins across a thin current sheet: an X-point. The
// reconnected field lines are sharply bent, and the magnetic tension
// snaps them away from the X like cut rubber bands — that snap is what
// flings the plasma out in two jets along the sheet, and it is the energy
// release of a solar flare. Here an X-point sits mid-frame: the field is
// the gradient of the flux function psi = y^2 - (x/a(t))^2 (a hyperbola;
// a(t) slowly breathing so the X opens and closes), the field lines are
// psi's level sets, and the separatrices (psi = 0) cross at the X. Field
// lines are drawn as moving dashes streaming toward the X, through it, and
// out along the sheet — the reconnection flow. The current sheet itself is
// the thin bright layer along the outgoing direction, heated by the
// reconnection: the kick flares it, and the outflow jets brighten with the
// bass. It never repeats: the breathing and the streaming drift apart.

const TAU: f32 = 6.283185307179586;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let kick = exp(-6.0 * fract(u.beat));
    // the X-point at the origin; the sheet runs along x
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.4;
    // a slow rotation of the whole region so the field never sits still
    let rot = 0.04 * u.time;
    p = mul(p, vec2<f32>(cos(rot), sin(rot)));
    let t = u.time;

    // the flux function's aspect: a(t) breathes, opening and closing the X
    let a = 1.0 + 0.25 * sin(0.11 * t) + 0.1 * u.mid;
    // psi = y^2 - (x/a)^2 ; the separatrices are psi = 0 (the lines y = +-x/a)
    let psi = p.y * p.y - (p.x / a) * (p.x / a);

    // the field lines: level sets of psi. Draw a set of them, as dashes
    // streaming: the dash phase runs along the line toward the X and out.
    // Along a level set the arc-length parameter ~ atan2(y, x/a); use the
    // hyperbolic angle as the stream coordinate.
    var col = u.accents[0] * 0.03;
    let nl = 12.0;
    for (var L = 0; L < 12; L = L + 1) {
        let fl = f32(L);
        // the level values: denser near the separatrix
        let psi0 = (fl - nl * 0.5) * 0.09;
        let dpsi = abs(psi - psi0);
        // the line's glow: thin, brighter near the separatrices
        let lineglow = exp(-dpsi * dpsi * 900.0) * (0.4 + 0.6 / (1.0 + abs(psi0) * 8.0));
        // the stream coordinate: the hyperbolic angle; the flow runs toward
        // the X on the incoming sides and away on the outgoing
        let s = atan2(p.y, p.x / a + sign(p.x * p.y) * 0.001);
        // flow speed: faster near the X (the field's tension)
        let speed = 0.8 / (0.2 + abs(psi0));
        let dirn = -sign(psi0); // toward psi = 0
        let dashphase = fract(s * 3.0 / TAU - dirn * speed * t * 0.4);
        let dash = smoothstep(0.5, 0.2, abs(dashphase - 0.5));
        // the incoming lines (top and bottom) in one accent family, the
        // outgoing (along the sheet) in the hot accent
        let ingoing = abs(p.y) > abs(p.x / a);
        let linecol = select(u.accents[2], u.accents[1], ingoing);
        col = col + linecol * (lineglow * dash * 0.30);
    }

    // the current sheet along the outgoing direction (the x axis): a thin
    // bright layer, heated by reconnection
    let sheetw = 0.03 + 0.02 * u.bass;
    let sheet = exp(-p.y * p.y / (sheetw * sheetw));
    // the sheet's brightness falls with distance from the X; the jets carry
    // it out. The outflow brightens with the bass.
    let jet = exp(-abs(p.x) * 0.9) * (0.6 + 0.6 * u.bass);
    col = col + u.accents[2] * (sheet * jet * (0.7 + 0.8 * kick));

    // the X-point itself: a hot compact flare, flaring hard on the kick
    let xx = length(p);
    col = col + u.accents[2] * (exp(-xx * xx * 40.0) * (0.5 + 1.1 * kick));

    // the separatrices: the four arms of psi = 0, faint
    let sep = exp(-psi * psi * 300.0) * 0.10;
    col = col + u.accents[1] * sep;

    col = col * (0.9 + 0.3 * kick);
    return vec4<f32>(col * u.fade, u.fade);
}
