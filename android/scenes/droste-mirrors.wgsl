// native/droste-mirrors: two mirrors face to face — an infinity of window
// frames, each reflection a double bounce dimmer than the last, the corridor
// bending where the mirrors are not quite parallel. Colored through the three
// accent colors; it drifts on irrational ratios and never repeats.
//
// The physics is real: each image is two reflections older, so its light is
// multiplied by the glass's reflectance twice over (the mirror's green is the
// iron in the glass: here the palette's cool accent plays it), and a small
// tilt between the mirrors walks the successive images off axis, curving the
// corridor away. The bass swells the reflectance; the mid sways the tilt.

const TAU: f32 = 6.283185307179586;
const NIMG: i32 = 12;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // a kick on the beat swells the light down the corridor
    let kick = exp(-6.0 * fract(u.beat));
    // the reflectance: how much light each double bounce keeps
    let refl = 0.88 + 0.07 * u.bass;
    // the tilt between the mirrors, swaying with the mid on a slow, irrational
    // ratio: the corridor bends and never repeats
    let sway = 0.030 * (1.0 + 0.6 * u.mid) * sin(u.time * 0.1618);
    let drift = 0.016 * (1.0 + u.mid) * sin(u.time * 0.1042 + 1.7);

    // the far wall's faint light, the deepest of the corridor
    var rgb = u.accents[0] * 0.05 + u.accents[1] * 0.02;

    // back to front: the farthest image first, each nearer one drawn over it
    for (var i: i32 = NIMG - 1; i >= 0; i = i - 1) {
        let fi = f32(i);
        // the nearest frame (fi = 0) keeps all its light; each image deeper
        // has bounced twice more
        let gain = pow(refl, 2.0 * fi);
        // each image a little smaller, turned a touch more, walked off axis
        let sc = pow(0.84, fi);
        let rot = fi * sway;
        let off = vec2<f32>(fi * drift, fi * fi * sway * 0.35);
        let q = mul(p - off, vec2<f32>(cos(-rot), sin(-rot))) / sc;

        // the window frame: a rectangle filling most of the screen, each
        // reflection nested inside the last
        let aq = abs(q);
        let hx = 0.46;
        let hy = 0.46 / aspect;
        let boxd = max(aq.x / hx, aq.y / hy);
        // the molding, a bright band around boxd = 1
        let band = exp(-abs(boxd - 1.0) / (0.016 + 0.005 * fi));
        // the glass inside: reveals the room behind it
        let glass = smoothstep(1.0, 0.05, boxd);
        // each bounce drinks more of the light, tinted deeper by the glass
        let tint = mix(vec3<f32>(1.0), u.accents[0], clamp(fi * 0.12, 0.0, 0.72));
        var img = u.accents[1] * (1.1 * band) + u.accents[2] * (0.10 * glass);
        img = img * tint;
        // behind the glass: the next room, already drawn (the deeper frames)
        let behind = mix(u.accents[0] * 0.06, u.accents[1] * 0.05, 1.0 - fi / f32(NIMG));
        rgb = mix(rgb, behind, glass * gain * 0.9);
        rgb = rgb + img * gain;
    }

    // the nearest molding is brightest; the far ones melt into the glass dark
    rgb = rgb * (0.78 + 0.36 * kick) + u.accents[1] * (0.12 * kick);
    rgb = rgb + u.accents[2] * (0.05 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
