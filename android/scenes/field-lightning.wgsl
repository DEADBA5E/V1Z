// native/field-lightning: a lightning bolt standing in a storm. The bolt is a
// jagged channel built from a few octaves of value noise (the stepped leader
// wanders as it descends), so its path is the usual fractal 1/f shape, with
// two or three side branches that peel off as it nears the ground. The bolt is
// a distance field: a pixel is lit by how close its column is to the channel
// at its height, with a hot white core and a wide colored glow. The whole bolt
// re-strikes every couple of seconds — the path re-randomizes with a bright
// flash, a new bolt every strike, seeded by the strike's own number — and it
// flickers with the treble; the kick lands as a bright pulse.

fn hash11(n: f32) -> f32 {
    return fract(sin(n) * 43758.5453);
}

fn vnoise(x: f32) -> f32 {
    let i = floor(x);
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(hash11(i), hash11(i + 1.0), u);
}

// The bolt's x at height y (y in -1..1), seeded by s in 0..1.
fn bolt_x(y: f32, s: f32) -> f32 {
    var x = 0.0;
    var amp = 1.0;
    var f = 1.1;
    for (var o = 0; o < 4; o = o + 1) {
        x = x + (vnoise(y * f + s * 13.7) - 0.5) * amp;
        amp = amp * 0.5;
        f = f * 2.17;
    }
    return x * 0.55;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let xc = (in.uv.x - 0.5) * 2.0 / aspect;
    let yc = (in.uv.y - 0.5) * 2.0;

    // a re-strike every 2.6 s, each its own seed
    let period = 2.6;
    let ph = fract(u.time / period);
    let idx = floor(u.time / period);
    let seed = fract(sin(idx * 91.7) * 43758.5);
    // the flash at the instant the bolt re-randomizes
    let restrike = exp(-ph * 6.0);

    // the main channel and two branches peeling off it lower down
    let bx = bolt_x(yc, seed);
    let b1 = bolt_x(yc * 1.5 + 0.9, seed + 0.31);
    let b2 = bolt_x(yc * 1.4 - 0.6, seed + 0.62);
    // branches join the main channel high up and swing away as they descend
    let j1 = smoothstep(0.5, -0.7, yc);
    let j2 = smoothstep(0.2, -0.9, yc);
    let bx1 = bx * (1.0 - j1) + (bx * 0.25 + b1 * 0.35) * j1;
    let bx2 = bx * (1.0 - j2) + (bx * 0.15 + b2 * 0.4) * j2;

    let d = min(min(abs(xc - bx), abs(xc - bx1)), abs(xc - bx2));
    let core = exp(-d * d / (0.003 * 0.003));
    let glow = exp(-d * d / (0.075 * 0.075));

    // the ground strike burns hottest, and the bolt flickers with the treble
    let tip = exp(-(yc + 1.0) * (yc + 1.0) / 0.02);
    let flick = 0.65 + 0.35 * sin(u.time * 42.0 + seed * 30.0) * (0.4 + 0.6 * u.treb);

    let white = (u.accents[0] + u.accents[1] + u.accents[2]) * 0.333;
    var rgb = u.accents[0] * 0.045; // the dark storm
    // faint storm clouds from two low octaves
    let cloud = vnoise(yc * 2.0 + seed * 5.0) * 0.5 + vnoise(yc * 4.0 - xc * 3.0 + seed * 9.0) * 0.5;
    rgb += u.accents[0] * (0.10 * cloud);

    let lit = flick + restrike * 1.4;
    rgb += white * core * (1.5 + 1.5 * tip) * lit;
    rgb += u.accents[2] * glow * 0.9 * lit;
    rgb += u.accents[1] * glow * 0.45 * lit;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.8 + 0.3 * kick) + u.accents[1] * (0.1 * kick);
    rgb = rgb + u.accents[2] * (0.05 * u.treb);

    return vec4<f32>(rgb * u.fade, u.fade);
}
