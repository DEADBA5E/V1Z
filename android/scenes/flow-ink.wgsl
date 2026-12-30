// native/flow-ink: ink dropped in water. A heavier dyed fluid falls through a
// lighter one as Rayleigh-Taylor fingers — a mushroom cap at the leading edge
// and a stalk thinning behind it, with the small-scale instability roughening
// each cap's rim. The drops grow, sag, pinch off and are replaced, each on its
// own clock, so the water is never still. The kick brightens the fresh caps,
// the bass thickens the stalks, the treble lights the caps' rims.

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let uf = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, uf.x), mix(c, d, uf.x), uf.y);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // y grows downward (the water's surface is at the top)
    let py = p.y * aspect;

    // the water: a cool light, deepening downward
    var rgb = mix(u.accents[1] * 0.58, u.accents[1] * 0.32, smoothstep(-0.5, 0.5, py));

    var ink = 0.0;
    var rim = 0.0;
    // three drops, spaced so they never line up
    for (var i = 0; i < 3; i = i + 1) {
        let f = f32(i);
        // each drop has its own clock, so they do not fall together
        let phase = fract(u.time * 0.05 + f * 0.6180339887);
        // the drop drifts a little on an irrational ratio
        let cx = (f * 0.28 - 0.28) + 0.06 * sin(u.time * 0.11 + f * 2.4);
        // it deepens, saturates, then is replaced by a fresh one
        let depth = phase * phase * (3.0 - 2.0 * phase);
        let tip = -0.22 + 0.52 * depth;

        // the mushroom cap: a bold rounded head at the leading edge, swelled by the mids
        let capR = (0.14 + 0.03 * depth) * (1.0 + 0.3 * u.mid);
        let dd = length(vec2<f32>(p.x - cx, py - tip)) - capR;
        let cap = smoothstep(0.045, 0.015, abs(dd));
        // the bright rim where the cap's surface catches the light
        let rimRing = smoothstep(0.055, 0.03, abs(dd)) * (1.0 - smoothstep(0.014, 0.0, abs(dd)));

        // the stalk trails up behind the cap, thinning and fading; the bass thickens it
        let stalkWidth = 0.045 + 0.02 * (1.0 - depth) + 0.03 * u.bass;
        let up = 1.0 - smoothstep(tip - 0.42, tip, py);
        let stalk = smoothstep(1.0, 0.3, abs((p.x - cx) / stalkWidth)) * up
            * (1.0 - smoothstep(tip - 0.5, tip - 0.12, py));

        // the small-scale instability roughens the cap's rim
        let rough = noise(vec2<f32>(p.x * 34.0, py * 34.0) + f * 7.0 + u.time * 0.2);
        ink = max(ink, max(cap, stalk));
        rim = max(rim, rimRing * (0.5 + 0.5 * rough));
    }

    // the ink: near-black, tinted deep by the cool accent
    rgb = mix(rgb, u.accents[0] * 0.02, ink);
    // the caps' rims catch the light, and the treble lights them up
    rgb = rgb + gradient(py * 0.5 + 0.3) * (rim * (0.45 + 1.0 * u.treb));

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.94 + 0.22 * kick);

    return vec4<f32>(rgb * u.fade, u.fade);
}
