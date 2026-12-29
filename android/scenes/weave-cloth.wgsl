// native/weave-cloth: a bolt of woven cloth under tension, raymarched,
// colored through the three accent colors.
//
// The cloth is a height field: the plain weave's crimp, warp and weft each
// riding over the other,
//     h = C * sin(2 pi N x) sin(2 pi N y),
// plus two long travelling waves — the standing waves of a bolt of cloth
// under changing tension, driven by the bass. The camera hangs low over
// the cloth, so the weave is a landscape: each crimp a hill, each wave a
// slow swell running down the bolt. It is raymarched as a height field (a
// relaxed walk: the field is shallow and analytic) and lit by the field's
// gradient — a key light that swings slowly, and a thread sheen where the
// light grazes the threads.
//
// The kick tightens the tension for a beat: the swell sharpens. The cloth
// slides on the bias on irrational ratios and the waves never repeat, so
// it never ends and never starts over.

const TAU: f32 = 6.283185307179586;

// The cloth's height: the weave's crimp plus the two tension waves. slide
// is the bias drift; the waves' amplitude is the bass's; the kick's tug
// sharpens them.
fn cloth_h(p: vec2<f32>, slide: vec2<f32>, t: f32, bass: f32, kick: f32, fade_c: f32) -> f32 {
    let N = 22.0; // threads a unit
    let crimp = sin(TAU * N * (p.x + slide.x)) * sin(TAU * N * (p.y + slide.y));
    let w1 = sin(9.0 * (p.x * 0.83 + p.y * 0.55) - t * (1.1 + 1.3 * bass));
    let w2 = sin(13.0 * (p.x * 0.36 - p.y * 0.93) + t * 0.7);
    let amp = 0.016 * (0.35 + 0.65 * bass) * (1.0 + 0.6 * kick);
    return 0.012 * crimp * fade_c + amp * (w1 + 0.6 * w2);
}

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    return mix(u.accents[i % 3u], u.accents[(i + 1u) % 3u], smoothstep(0.0, 1.0, f));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let t = u.time;
    let bass = u.bass;
    let kick = exp(-6.0 * fract(u.beat));
    let slide = vec2<f32>(0.0161 * t, 0.0104 * t);

    // a pinhole camera hung low over the cloth, looking along it
    let eye = vec3<f32>(0.0, 1.25, 0.55);
    let fwd = normalize(vec3<f32>(0.0, -0.857, -0.514));
    let right = vec3<f32>(-1.0, 0.0, 0.0);
    let up = vec3<f32>(0.0, -0.514, 0.857);
    let dir = normalize(fwd + 0.55 * (p.x * right + p.y * up));

    // raymarch the height field: f(s) = z - h(x, y), relaxed walk
    var dist = 0.0;
    var hit = false;
    var q = vec3<f32>(0.0);
    var last_f = 0.6;
    var last_d = 0.0;
    for (var i = 0; i < 40; i = i + 1) {
        let r = eye + dir * dist;
        // the crimp fades with distance: below the pixel it is noise, so
        // the far field is smooth cloth (and faster to walk)
        let fade_c = clamp(2.2 / (dist * 22.0 * 2.2 / 1.0), 0.0, 1.0);
        let f = r.z - cloth_h(r.xy, slide, t, bass, kick, fade_c);
        if (f < 0.002) {
            let s = clamp(last_f / max(last_f - f, 1e-6), 0.0, 1.0);
            let dd = last_d + (dist - last_d) * s;
            q = eye + dir * dd;
            hit = true;
            break;
        }
        last_f = f;
        last_d = dist;
        dist = dist + max(f * 0.85, 0.006);
        if (dist > 5.0) {
            break;
        }
    }

    var rgb: vec3<f32>;
    if (hit) {
        let fade_c = clamp(2.2 / (dist * 22.0 * 2.2 / 1.0), 0.0, 1.0);
        let e = 0.0035;
        let hx = cloth_h(q.xy + vec2<f32>(e, 0.0), slide, t, bass, kick, fade_c)
               - cloth_h(q.xy - vec2<f32>(e, 0.0), slide, t, bass, kick, fade_c);
        let hy = cloth_h(q.xy + vec2<f32>(0.0, e), slide, t, bass, kick, fade_c)
               - cloth_h(q.xy - vec2<f32>(0.0, e), slide, t, bass, kick, fade_c);
        let n = normalize(vec3<f32>(-hx / (2.0 * e), -hy / (2.0 * e), 1.0));
        // the key light swings slowly, never repeating
        let ld = normalize(vec3<f32>(0.7 * sin(0.031 * t * TAU), 0.6 + 0.25 * sin(0.019 * t * TAU), 0.8));
        let diff = clamp(dot(n, ld), 0.0, 1.0);
        // which thread is on top: the crimp's sign
        let top = sin(TAU * 22.0 * (q.x + slide.x)) * sin(TAU * 22.0 * (q.y + slide.y));
        let hue = gradient(top * 0.5 + 0.5 + 0.010 * t + q.y * 0.15);
        // thread sheen: bright where the light grazes the threads
        let sheen = pow(clamp(dot(reflect(-ld, n), -dir), 0.0, 1.0), 6.0);
        rgb = hue * (0.20 + 0.80 * diff) + u.accents[1] * (0.30 * sheen);
        // fog: the far cloth sinks toward the dark
        rgb = mix(u.accents[2] * 0.05 + vec3<f32>(0.008), rgb, clamp(1.6 - dist * 0.55, 0.0, 1.0));
    } else {
        // off the cloth's edge: the dark behind, warmed a little
        rgb = u.accents[2] * 0.03 + vec3<f32>(0.008);
    }
    rgb = rgb * (0.80 + 0.30 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
