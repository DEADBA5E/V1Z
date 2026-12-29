// native/droste-videofeedback: a camera turned on its own monitor — the
// Droste effect as physics. Each generation of the picture is the last,
// re-photographed: a little smaller, turned a touch off axis, dimmer by the
// loop's gain, so the screen blooms into moire petals that never repeat.
// Colored through the three accent colors.
//
// Three lights ride the bands (bass, mid, treble) inside the room the camera
// sees; the loop gain swells with the kick, which is what real autofeedback
// does — the auto-gain pumps. The drift rates are irrational multiples of each
// other, so the petals never close on themselves.

const NGEN: i32 = 9;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // a kick on the beat pumps the loop gain
    let kick = exp(-6.0 * fract(u.beat));
    let gain0 = 0.55 + 0.15 * kick;
    // the map one generation applies: shrink, and turn by a hair that rides
    // the bass — off-axis feedback is what makes the petals
    let shrink = 0.88 - 0.02 * u.bass;
    let turn = 0.35 + 0.25 * u.mid;
    let g = mat2x2<f32>(
        vec2<f32>(cos(turn), sin(turn)) * shrink,
        vec2<f32>(-sin(turn), cos(turn)) * shrink
    );
    let offs = vec2<f32>(0.012 * sin(u.time * 0.129), 0.012 * cos(u.time * 0.171));

    // three lights of the room: bass low and wide, mid centred, treble small
    // and quick; each rides its own band and its own irrational drift
    let bands = vec3<f32>(u.bass, u.mid, u.treb);
    var w = p;
    var rgb = u.accents[0] * 0.02;
    var gain = 1.0;
    for (var i: i32 = 0; i < NGEN; i = i + 1) {
        let fi = f32(i);
        // the lights, in this generation's own (shrunk, turned) screen
        let t = u.time;
        let pos_b = vec2<f32>(0.38 * cos(t * 0.21 + 1.3) + 0.08 * sin(t * 0.053), 0.30 * sin(t * 0.19));
        let pos_m = vec2<f32>(0.34 * cos(t * 0.37 + 2.1), 0.26 * sin(t * 0.31 + 0.8));
        let pos_t = vec2<f32>(0.30 * cos(t * 0.52 + 0.4), 0.20 * sin(t * 0.43 + 2.9));
        let lb = exp(-dot(w - pos_b, w - pos_b) * 180.0);
        let lm = exp(-dot(w - pos_m, w - pos_m) * 300.0);
        let lt = exp(-dot(w - pos_t, w - pos_t) * 450.0);
        rgb = rgb + u.accents[0] * (lb * gain * (0.28 + 0.50 * bands.x));
        rgb = rgb + u.accents[1] * (lm * gain * (0.28 + 0.50 * bands.y));
        rgb = rgb + u.accents[2] * (lt * gain * (0.28 + 0.50 * bands.z));
        // re-photograph: the next generation is this one through the map
        w = g * w + offs;
        gain = gain * gain0;
    }

    // the monitor's bezel: a dark frame holding the recursion, with a thin
    // lit rim; the glass vignette darkens the corners
    let aq = abs(p) - vec2<f32>(0.44, 0.30);
    let bez = length(max(aq, vec2<f32>(0.0))) - 0.06;
    let bezel = smoothstep(0.0, 0.02, bez);
    rgb = mix(rgb, u.accents[0] * 0.12, bezel * 0.9);
    let rim = smoothstep(0.02, 0.0, bez);
    rgb = rgb + u.accents[2] * (0.18 * rim * (0.4 + 0.6 * u.treb));
    rgb = rgb * (1.0 - 0.30 * dot(p, p));

    // overall level, lifted by the kick, never to white
    rgb = rgb * (0.72 + 0.30 * kick) + u.accents[1] * (0.05 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
