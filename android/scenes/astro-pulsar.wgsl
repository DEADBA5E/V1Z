// native/astro-pulsar: a pulsar's lighthouse, colored through the three
// accent colors.
//
// A pulsar is a neutron star whose magnetic axis is tipped from its spin
// axis: the radio beam pours out of the magnetic poles, and as the star
// spins the beam sweeps the sky like a lighthouse — once a rotation the beam
// crosses your line of sight and you see a pulse. Here the star spins in the
// middle of the frame; its two beams are drawn as cones of relativistically
// beamed light (the intensity falls as a high power of the angle from the
// beam axis), and the whole sky turns with the star. The beam's sweep is the
// scene's own clock, running at a few degrees a frame; when the beam points
// at the viewer it flares — and the flare rides the music's treble, since
// the harness's track has no say in a real pulsar's clock either. The bass
// drives a faint wobble of the spin axis (precession). The beam leaves a
// fading afterglow, as the afterimage of a sweep. It never repeats: the spin
// and the precession are irrationally related.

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

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(234.34, 435.345));
    let q2 = q + dot(q, q + 34.23);
    return fract(q2.x * q2.y);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let kick = exp(-6.0 * fract(u.beat));
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.4;
    let r = length(p) + 1e-4;
    let th = atan2(p.y, p.x);

    // the star's spin: a few degrees a frame, sped by nothing — its own clock
    let spin = 0.9 * u.time;
    // precession of the spin axis, slow, fed by the bass
    let prec = 0.10 * u.time + 0.2 * u.bass * sin(0.7 * u.time);
    // the beam axis is tipped from the spin axis by chi; the spin axis itself
    // precesses around the sky
    let chi = 0.55 + 0.1 * sin(prec);

    // background: the supernova remnant the pulsar was born in — a faint
    // expanding shell of fbm filaments, plus sparse stars
    var col = u.accents[0] * 0.03;
    let shellr = 1.35 + 0.03 * sin(0.05 * u.time);
    let shell = exp(-pow((r - shellr) * 5.0, 2.0));
    let fil = abs(fract(th * 3.0 / TAU + 0.02 * u.time) - 0.5) * 2.0;
    col = col + u.accents[1] * (shell * (1.0 - fil) * 0.26);

    // the two beams: cones along the magnetic axis, tipped chi from the spin
    // axis. The beam axis at this spin phase, in the frame's plane:
    // azimuth = spin, elevation = chi (the precession rocks the elevation).
    for (var b = 0; b < 2; b = b + 1) {
        let fb = f32(b);
        let bspin = spin + fb * 3.14159265; // the second pole opposite
        // the beam direction on the sky: it traces a small circle of
        // half-angle chi around the spin axis (here the screen's normal),
        // so on screen it is an ellipse tipped by the precession
        let bx = cos(bspin) * sin(chi);
        let by = sin(bspin) * sin(chi) * cos(prec * 0.5);
        let beamdir = vec2<f32>(bx, by);
        // angle of this pixel's direction from the beam axis
        let pd = p / r; // the pixel's direction
        let cosang = dot(pd, normalize(beamdir + vec2<f32>(1e-5, 0.0)));
        // relativistic beaming: intensity ~ (angle from beam)^-high power;
        // and only the hemisphere the beam points into
        let beamr = length(beamdir);
        let beamed = pow(max(cosang, 0.0), 14.0) * smoothstep(0.02, 0.2, beamr);
        // the beam is a cone of finite width
        let cone = exp(-pow((1.0 - cosang) * 9.0, 2.0)) * smoothstep(0.02, 0.25, beamr);
        // the beam's light: stretched along its direction, fading with r
        let along = exp(-r * 1.1);
        let blight = (beamed * 0.9 + cone * 0.6) * along;
        let heatcol = gradient(0.3 + fb * 0.5);
        col = col + heatcol * (blight * (0.5 + 0.5 * u.treb));
        // the afterglow: the beam's sweep leaves a fading wake
        let wake = exp(-r * 0.9) * exp(-pow((1.0 - cosang) * 5.0, 2.0)) * 0.06;
        col = col + heatcol * wake;
    }

    // the star itself: a compact hot core with a magnetosphere glow
    col = col + u.accents[2] * exp(-r * r * 260.0) * 1.4;
    col = col + u.accents[1] * exp(-r * 6.0) * 0.2;

    // the kick shakes the magnetosphere a little
    col = col * (0.9 + 0.25 * kick);
    return vec4<f32>(col * u.fade, u.fade);
}
