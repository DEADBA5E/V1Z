// native/field-plasma: a solar prominence — a loop of plasma held up by a
// twisted magnetic flux rope, arcing over the surface. The field lines wind
// helically around the loop, so the loop shows diagonal filaments that stream
// along it as the plasma flows, a rope of light rather than a plain arch. The
// loop rises and falls with the bass and its twist tightens with the treble;
// the flow never stops, so the picture never rests.
//
// The loop is a circle centred just under the surface, clipped where it dips
// below. A pixel's place on the loop is its angle theta around the centre and
// its signed distance d across the tube; the field-line phase is
//     theta * k + (d / tube) * twist,
// so a field line is a helix seen side-on, a diagonal stripe that slides along
// the loop as time advances.

const TAU: f32 = 6.283185307179586;

fn band(t: f32, w: f32) -> f32 {
    let dd = 0.5 - abs(fract(t) - 0.5);
    return exp(-dd * dd / (w * w));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let xc = (in.uv.x - 0.5) * 2.0 / aspect;
    let yc = (in.uv.y - 0.5) * 2.0;

    let surface = -0.9;
    // the loop rises with the bass
    let cy = -0.46 - 0.10 * u.bass;
    let radius = 0.86;

    let o = vec2<f32>(xc, yc - cy);
    let rr = length(o);
    let theta = atan2(o.y, o.x);
    let d = rr - radius; // signed distance from the loop centreline
    let tube = 0.105;

    // the twist: how many helical turns the field lines make round the loop
    let twist = 2.2 + 2.0 * u.treb;

    // field-line phase: along the loop plus across the tube, flowing with time
    let phase = theta * 3.0 + (d / tube) * twist - u.time * 0.35;
    let fil = band(phase, 0.10);
    // plasma is densest at the core, thinning toward the edge
    let across = clamp(d / tube, -1.0, 1.0);
    let profile = exp(-across * across * 1.6);

    // the loop's plasma: bright filaments on a cooler body
    let inside = exp(-d * d / (tube * tube * 0.6));
    let white = (u.accents[0] + u.accents[1] + u.accents[2]) * 0.333;
    var body = u.accents[0] * inside * 0.35;
    body += u.accents[1] * inside * fil * profile * 1.3;
    body += white * inside * fil * profile * 0.6;
    // a soft glow spilling around the tube
    let halo = exp(-d * d / (tube * tube * 2.6));
    body += u.accents[2] * halo * 0.4;

    // the surface below, a band of hot light at the horizon
    var rgb = u.accents[0] * 0.04;
    let horizon = exp(-(yc - surface) * (yc - surface) / 0.02) * step(yc, surface);
    rgb += u.accents[1] * horizon * 0.8;
    rgb += u.accents[2] * horizon * 0.3;
    // the limb just above the surface
    rgb += u.accents[1] * exp(-(yc - surface) * (yc - surface) / 0.004) * 0.6 * step(yc, surface);

    // fade the loop out where it dips below the surface
    let above = smoothstep(surface, surface + 0.06, yc);
    rgb += body * above;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.75 + 0.4 * kick) + u.accents[1] * (0.12 * kick);
    rgb = rgb + u.accents[2] * (0.05 * u.treb);

    return vec4<f32>(rgb * u.fade, u.fade);
}
