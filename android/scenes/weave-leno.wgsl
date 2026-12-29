// native/weave-leno: the leno weave — gauze — colored through the three
// accent colors.
//
// Leno is the weaver's answer to cloth that must not slip: the warp
// threads are paired, and the two threads of a pair are twisted a full
// turn around each other at every pick, trapping the weft in the twist.
// The crossing makes the cloth's open hexagonal holes — the lace of a
// mosquito net, a maraca shirt, a surgical gauze. Each pair's two warps
// are drawn as what they are: two strands winding around each other
// (x = +-a sin(pi y / P) per pick), crossing at each weft, one over and
// one under in turn.
//
// The cloth sways as gauze does (the pick rows ride a slow wave), the
// bass pulls the weave open and closed, and the kick tightens each twist
// for a beat. It slides on the bias on irrational ratios and never ends.

const TAU: f32 = 6.283185307179586;
const PI: f32 = 3.141592653589793;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    return mix(u.accents[i % 3u], u.accents[(i + 1u) % 3u], smoothstep(0.0, 1.0, f));
}

fn sd_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-9), 0.0, 1.0);
    return length(pa - ba * h);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let t = u.time;
    let bass = u.bass;
    let kick = exp(-6.0 * fract(u.beat));

    // the bias slide, irrational
    p = p + vec2<f32>(0.0149 * t, 0.0109 * t);

    // the gauge: warp pairs across the height
    let N = 9.0 + 1.5 * u.treb;
    let g = p * N;
    // the rows sway
    let sway = 0.06 * sin(0.8 * t + floor(g.y) * 0.9) * (0.4 + 0.6 * bass);
    let gx = g.x + sway;
    let pair = floor(gx);
    let pick = floor(g.y);
    let f = vec2<f32>(gx - pair, g.y - pick);

    // the twist: how open the gauze is; the bass pulls it open, the kick
    // snugs it for a beat
    let a = 0.30 * (0.55 + 0.45 * bass) * (1.0 - 0.25 * kick);
    // the two warps of the pair, winding through this pick: phase runs
    // 0..pi per pick, so they cross at the pick's ends
    let th = PI * f.y;
    let x1 = 0.5 + a * sin(th);          // strand 1
    let x2 = 0.5 - a * sin(th);          // strand 2
    // distance to each strand: the sine arc is bowed; approximate it by
    // two chords for a fair distance
    var d1 = sd_seg(f, vec2<f32>(0.5, 0.0), vec2<f32>(0.5 + a, 0.5));
    d1 = min(d1, sd_seg(f, vec2<f32>(0.5 + a, 0.5), vec2<f32>(0.5, 1.0)));
    var d2 = sd_seg(f, vec2<f32>(0.5, 0.0), vec2<f32>(0.5 - a, 0.5));
    d2 = min(d2, sd_seg(f, vec2<f32>(0.5 - a, 0.5), vec2<f32>(0.5, 1.0)));
    // the weft, trapped in the twist at the pick's ends
    let dw = min(sd_seg(f, vec2<f32>(-0.1, 0.0), vec2<f32>(1.1, 0.0)),
                 sd_seg(f, vec2<f32>(-0.1, 1.0), vec2<f32>(1.1, 1.0)));

    // which warp is over at this pick: the twist alternates down the row
    let over1 = ((i32(pick) + i32(pair)) % 2 + 2) % 2 == 0;
    // the twist's crossing: near the pick ends one strand must win
    let w = 0.075 + 0.015 * u.mid; // yarn half-width, in cell units
    let dd1 = d1 - w;
    let dd2 = d2 - w;
    let ddw = dw - w * 0.8;
    // over-under: at the crossing (f.y near 0 or 1) the weft is between
    // the warps; the warp over the weft alternates
    var d = min(min(dd1, dd2), ddw);

    // colours: the two warps are two accents, the weft the third, dim
    let hue1 = gradient(pair * 0.11 + 0.010 * t);
    let hue2 = gradient(pair * 0.11 + 0.45 + 0.010 * t);
    let huew = u.accents[2];

    let aa = 1.8 / u.resolution.y * N;
    var rgb = u.accents[2] * 0.035 + vec3<f32>(0.008);
    // draw under first: weft, then the under warp, then the over warp
    let onw = 1.0 - smoothstep(w * 0.8 - aa, w * 0.8 + aa, dw);
    rgb = mix(rgb, huew * 0.55, onw * 0.9);
    let on_under = 1.0 - smoothstep(w - aa, w + aa, select(dd2, dd1, over1));
    let hue_under = select(hue2, hue1, over1);
    let crown_u = sqrt(clamp(1.0 - pow(select(d2, d1, over1) / w, 2.0), 0.0, 1.0));
    rgb = mix(rgb, hue_under * (0.30 + 0.70 * crown_u), on_under);
    // the over warp shadows the crossing first
    let cross = 1.0 - smoothstep(0.0, 0.18, min(f.y, 1.0 - f.y));
    let on_over = 1.0 - smoothstep(w - aa, w + aa, select(dd1, dd2, over1));
    let hue_over = select(hue1, hue2, over1);
    let crown_o = sqrt(clamp(1.0 - pow(select(d1, d2, over1) / w, 2.0), 0.0, 1.0));
    rgb = rgb * (1.0 - 0.35 * on_over * cross);
    rgb = mix(rgb, hue_over * (0.35 + 0.75 * crown_o), on_over);

    rgb = rgb * (0.80 + 0.30 * kick);
    rgb = rgb + u.accents[1] * (0.05 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
