// native/droste-tunnel: a colonnade without end — ring within ring of twelve
// arches, each opening onto the ring within. A zoom that never ends and never
// starts over, colored through the three accent colors.
//
// One annulus of the log-polar plane is one ring of the vault; magnify by the
// ring ratio and the picture is the same. So the picture repeats every ln 2.5
// e-folds with no turn, and u.zoom is kept inside that period: at the wrap
// nothing changes. Torches between the columns are lit in a running wave by
// the beat, one column on per step of the bar, and the rings sink into a warm
// dark at the vault's end.
//
// zoom-period: 0.9162907318741551

const LNR: f32 = 0.9162907318741551; // ln 2.5
const PERIOD: f32 = 0.9162907318741551;
const TURN: f32 = 0.0;
const WIDTH: f32 = 2.2;
const TAU: f32 = 6.283185307179586;
const NCOL: f32 = 12.0;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // how far through the period: 0 to 1
    let through = clamp(u.zoom / PERIOD, 0.0, 1.0);
    let turn = TURN * through;
    let scale = WIDTH * exp(-PERIOD * through);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let d = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale;

    let r = max(length(d), 1e-9);
    let uu0 = log(r) / LNR;
    let k = floor(uu0);
    let t = uu0 - k; // 0 at the inner cornice, 1 at the outer
    // physical depth, clean across the wrap
    let phys = uu0 + through;

    // the twelve arches around the ring
    let av = fract(atan2(d.y, d.x) / TAU) * NCOL;
    let j = floor(av);
    let fj = fract(av);
    let arch = 4.0 * fj * (1.0 - fj);       // 0 at a column, 1 mid-arch
    let arch_h = 0.22 + 0.58 * arch;         // the arch's rise against t
    let open_m = 1.0 - smoothstep(arch_h - 0.03, arch_h + 0.03, t);

    // stone: cool accent, lit toward the outer cornice
    var stone = u.accents[0] * (0.14 + 0.30 * t);
    // coffers: a grid pressed into the vault
    let cof = min(abs(fract(av * 1.0) - 0.5) * 1.2, abs(t - 0.72) * 3.0);
    stone = stone * (0.85 + 0.15 * smoothstep(0.0, 0.05, cof));

    // the running torch wave: one column alight per step around the ring
    let phase = fract(u.beat * (1.0 / 12.0) + j / NCOL);
    let wave = exp(-3.5 * phase);
    let tg = (t - 0.32) * (t - 0.32) * 3.0 + (fj - 0.5) * (fj - 0.5) * 0.7;
    let torch = exp(-16.0 * tg) * wave;

    // the kick swells every flame a little
    let kick = exp(-6.0 * fract(u.beat));

    // through each opening: the warmer ring within
    let depth_glow = u.accents[1] * (0.20 + 0.30 * (1.0 - t)) + u.accents[1] * (0.25 * torch);
    var rgb = mix(stone, depth_glow, open_m * 0.9);

    // columns: pale edges between the arches
    let col = exp(-fj * 10.0) + exp(-(1.0 - fj) * 10.0);
    rgb = rgb + u.accents[2] * (col * (0.28 + 0.20 * (1.0 - t)));
    // cornice moldings at the rings' edges
    let corn = exp(-t * 22.0) + exp(-(1.0 - t) * 22.0);
    rgb = rgb + u.accents[2] * (0.20 * corn);
    // the torches themselves
    rgb = rgb + u.accents[1] * (0.75 * torch) + u.accents[2] * (0.20 * torch);

    // depth: the rings sink, detail thinner than a few pixels melts away, and
    // the vault ends in one warm light
    let shade = clamp(exp(0.26 * min(phys, 1.5)), 0.0, 1.0);
    let melt = smoothstep(-9.0, -6.5, phys);
    rgb = mix(u.accents[0] * 0.10, rgb * shade, melt);
    let pix = scale / u.resolution.x;
    let glow0 = exp(-0.5 * r * r / (9.0 * pix * pix));
    rgb = rgb + u.accents[1] * (0.28 * glow0 * (0.7 + 0.5 * kick));

    rgb = rgb * (0.80 + 0.28 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
