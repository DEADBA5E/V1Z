// native/quasi-pentagrid: the Ammann-bar pentagrid, the line grid of the
// Penrose tiling, drawn as five families of parallel lines in the five
// pentagon directions, drifting through its phasons.
//
// Decorate a Penrose tiling with Ammann bars and each bar family is a
// Fibonacci chain: parallel lines whose gaps are long or short in the golden
// ratio, the L's and S's spelling the Fibonacci word, never repeating. Five
// such families, one per pentagon direction, are the grid the tiling is dual
// to (de Bruijn's pentagrid, 1981): where two lines cross, the dual tiling
// has a vertex. The chain's points are x_n = (n + (1/tau) floor(n/tau + rho))
// / (1 + 1/tau^2) with tau = (1+sqrt5)/2, mean spacing one: consecutive gaps
// are long or short in the golden ratio, spelling the Fibonacci word.
//
// Shifting the phases rho_j is the quasicrystal's phason mode: the grid
// slides and the dual tiles flip locally. The mid band drives it here; the
// kick widens the lines. The grid turns and slides on irrational periods, so
// it never ends and never starts over: a drift, not a zoom.

const TAU5: f32 = 6.283185307179586;
const ITAU: f32 = 0.6180339887498949;  // 1/tau
// Mean chain spacings per screen height.
const CELLS: f32 = 5.5;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    let t = u.time;
    // drift forever on irrational periods
    let drift = vec2<f32>(
        0.55 * cos(TAU5 * t / 47.0) + 0.18 * cos(TAU5 * t / 15.1),
        0.55 * sin(TAU5 * t / 59.0) + 0.18 * sin(TAU5 * t / 19.7));
    let turn = TAU5 * t / 113.0;
    let cr = cos(turn);
    let sr = sin(turn);
    let q = vec2<f32>(cr * p.x - sr * p.y, sr * p.x + cr * p.y) + drift;
    // the phason: the m=2 mode of the five phases, ridden by the mid band
    let pa = 0.30 + 0.60 * u.mid;
    let ps = TAU5 * t / 67.0;
    // line widths in chain units: a bright core and a wide glow, both in
    // pixels, wider on the kick
    let kick = exp(-6.0 * fract(u.beat));
    let pxu = CELLS / u.resolution.y;  // one pixel in chain units
    let wcore = pxu * (5.5 + 2.0 * kick);
    let whalo = pxu * (30.0 + 10.0 * kick);

    var rgb = u.accents[0] * 0.10;
    var total = 0.0;
    var node = 0.0;
    for (var j = 0; j < 5; j = j + 1) {
        let a = TAU5 * f32(j) / 5.0;
        let n = vec2<f32>(cos(a), sin(a));
        // phason phase of this family
        let ph = pa * cos(2.0 * TAU5 * f32(j) / 5.0 + ps);
        // coordinate along the normal, in chain units (mean spacing one)
        let s = dot(n, q) * CELLS + ph;
        // nearest chain point: the chain is x_m = (m + (1/tau) floor(m/tau))
        // / (1 + 1/tau^2), monotonic with x_m - m in (-0.45, 0], so the
        // nearest line sits within one index of floor(s)
        let n0 = floor(s);
        var d = 10.0;
        for (var m = -1; m <= 2; m = m + 1) {
            let mm = n0 + f32(m);
            let x = (mm + ITAU * floor(mm * ITAU)) / (1.0 + ITAU * ITAU);
            d = min(d, abs(s - x));
        }
        let line = smoothstep(wcore, wcore * 0.35, d);
        let halo = smoothstep(whalo, wcore * 0.35, d);
        // family colour: five hues made from the three accents
        let fa = u.accents[j % 3];
        let fb = u.accents[(j + 2) % 3];
        let fcol = mix(fa, fb, f32(j % 2) * 0.45);
        rgb = rgb + fcol * (line * 0.80 + halo * 0.22);
        // crossings of two families are the dual tiling's vertices
        node = node + line * total;
        total = total + line;
    }
    // the vertices glow with the hot accent
    rgb = rgb + u.accents[1] * (0.55 * node);
    // a kick on the beat brightens and pushes toward the hot accent
    rgb = rgb * (0.85 + 0.35 * kick) + u.accents[1] * (0.16 * kick);
    // the treble adds a faint sparkle to the crossings
    rgb = rgb + u.accents[2] * (0.35 * u.treb * node);
    return vec4<f32>(rgb * u.fade, u.fade);
}
