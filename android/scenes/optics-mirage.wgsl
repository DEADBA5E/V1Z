// native/optics-mirage: the inferior mirage over a sun-struck road — the sky
// bent down onto the asphalt by the hot air's gradient of refractive index.
//
// The physics: hot air near the road is thinner, its n lower; a ray passing
// through the gradient bends toward the denser air, so light from the sky
// arrives from below the horizon line — the road looks wet, and a low sun
// draws its own inverted image under itself, stretched: the omega sun of a
// real sunset over water. Here the bend is modelled as it acts: pixels under
// the horizon sample the sky mirrored about the horizon line, stretched by
// the gradient's strength, and the whole band shimmers as the heated layer
// breathes — the shimmer a sum of incommensurate waves in height and time.
//
// The music is the heat: the bass is the gradient's strength (the stretch
// deepens and the mirrored sun lengthens), the kick sends a ripple of
// shimmer down the band, the treble is the fine boil at the band's edge.
//
// It drifts forever on irrational ratios; there is no loop to wrap.


// The sun's slow wander, incommensurate.
fn sun_p(t: f32) -> vec2<f32> {
    return vec2<f32>(0.34 * sin(t * 0.021) + 0.10 * sin(t * 0.009),
        0.30 + 0.09 * sin(t * 0.016) + 0.04 * sin(t * 0.007));
}

// The sky above the horizon, with the sun in it: sampled both straight (the
// real sky) and mirrored-and-stretched (the mirage).
fn sky(q: vec2<f32>, sun: vec2<f32>) -> vec3<f32> {
    // gradient: hot and bright at the horizon, deep above
    let g = clamp((q.y + 0.05) / 0.85, 0.0, 1.0);
    var col = mix(u.accents[2] * 0.42 + u.accents[1] * 0.30, u.accents[0] * 0.10, g);
    // the sun: hot core, wide halo, in the palette's hot band
    let sd = length(q - sun);
    col = col + u.accents[2] * (0.030 / (sd * sd + 0.0045));
    col = col + u.accents[1] * (0.010 / (sd + 0.02));
    return col;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.0;
    let t = u.time;
    let hy = -0.08; // the horizon line
    let sun = sun_p(t);

    // the heat: the bass is the gradient's strength
    let kick = exp(-4.0 * fract(u.beat));
    let heat = 1.0 + 0.45 * u.bass + 0.25 * kick;

    var rgb: vec3<f32>;
    if (p.y > hy) {
        // the true sky
        rgb = sky(p, sun);
    } else {
        // under the horizon: the mirage samples the sky mirrored and
        // stretched, shimmering as the layer boils
        let depth = hy - p.y;
        // incommensurate shimmer waves in height and time; the kick's ripple
        // runs down the band
        let rip = 0.016 * sin(depth * 21.0 - t * 2.1)
            + 0.011 * sin(depth * 34.0 + t * 1.37 + p.x * 3.1)
            + 0.020 * kick * sin(depth * 9.0 - fract(u.beat) * 12.0);
        let stretch = (1.7 + 0.5 * sin(t * 0.011)) * heat;
        let app = vec2<f32>(p.x + rip * 0.4, hy + depth * stretch + rip);
        var mir = sky(app, sun);
        // the band's lower edge frays into the dark road; the shimmer fades
        let fade_band = 1.0 - smoothstep(0.10, 0.5, depth);
        let road = u.accents[0] * 0.06;
        rgb = mix(road, mir, fade_band * (0.75 + 0.25 * heat));
        // the horizon line itself burns faintly: the grazing rays
        let hz = exp(-depth * depth / 0.0012);
        rgb = rgb + u.accents[1] * (0.18 * hz) + u.accents[2] * (0.10 * hz * u.treb);
    }

    return vec4<f32>(rgb * u.fade, u.fade);
}
