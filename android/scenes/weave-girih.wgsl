// native/weave-girih: Islamic star medallions in the ten-fold girih family,
// colored through the three accent colors.
//
// The girih decagon tile carries, in every workshop from Samarkand to
// Cordoba, the same ten-pointed star: the decagram {10/3}, one closed path
// that joins every third vertex of a decagon, with a small nave decagon at
// its heart. Here the stars sit on a rhombic lattice two deep — the second
// grid offset by the golden ratio fills the first grid's interstices, the
// way the girih's small stars fill the gaps between the great ones — and
// the straps of near neighbours touch.
//
// The stars are drawn by distance to the star polygon's ten edges and the
// nave's decagon, all exact. The shimmer is the music: a ring a beat wide
// runs outward from the centre on the kick and each star lights as it
// passes; the mid widens the straps; the lattice turns so slowly it never
// repeats. It never ends.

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

// The decagram {10/3} of radius r: ten edges joining every third vertex,
// and the nave decagon at the heart.
fn star(p: vec2<f32>) -> f32 {
    var d = 1e9;
    // the star polygon's edges: vertex m at 90 + 36m degrees of radius R
    let R = 0.34;
    var W: array<vec2<f32>, 10>;
    for (var m = 0; m < 10; m = m + 1) {
        let a = radians(90.0 + 36.0 * f32(m));
        W[m] = R * vec2<f32>(cos(a), sin(a));
    }
    for (var m = 0; m < 10; m = m + 1) {
        d = min(d, sd_seg(p, W[m], W[(m + 3) % 10]));
    }
    // the nave
    let rr = length(p);
    let ang = atan2(p.y, p.x);
    let sector = TAU / 10.0;
    let a10 = abs((ang - sector * floor(ang / sector)) - sector * 0.5);
    let nave = rr * cos(a10) - 0.14 * cos(sector * 0.5);
    d = min(d, abs(nave));
    return d;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));

    // the slow turn that never repeats
    let rot = 0.007 * t;
    let cr = cos(rot);
    let sr = sin(rot);
    p = vec2<f32>(cr * p.x - sr * p.y, sr * p.x + cr * p.y);
    p = p * (2.3 + 0.06 * sin(0.011 * t * TAU));

    // two rhombic grids of stars, the second offset by the golden ratio
    var dmin = 1e9;
    var best = 0.0;
    var best_c = vec2<f32>(0.0);
    for (var grid = 0; grid < 2; grid = grid + 1) {
        let off = select(vec2<f32>(0.0), vec2<f32>(0.618, 0.382), grid == 1);
        let q = p * 2.0 + off;
        let cell = floor(q);
        for (var di = -1; di <= 1; di = di + 1) {
            for (var dj = -1; dj <= 1; dj = dj + 1) {
                let c = cell + vec2<f32>(f32(di), f32(dj));
                let h = fract(sin(dot(c, vec2<f32>(127.1, 311.7))) * 43758.5453);
                let centre = (c + vec2<f32>(0.5)) / 2.0 - off;
                let local = (p - centre) * 2.0;
                if (dot(local, local) > 0.5 && dmin < 0.1) {
                    continue;
                }
                let d = star(local);
                if (d < dmin) {
                    dmin = d;
                    best = h;
                    best_c = centre;
                }
            }
        }
    }

    // the strap's width follows the mid
    let w = 0.016 + 0.007 * u.mid;
    let aa = 2.2 / u.resolution.y;
    let on = 1.0 - smoothstep(w - aa, w + aa, dmin);
    // the shimmer: a ring a beat wide runs outward on the kick; each star
    // lights as it passes
    let r = length(p);
    let ring = exp(-24.0 * abs(r - 1.4 * fract(u.beat * 0.25)));
    let hue = gradient(best * 2.7 + 0.010 * t + r * 0.2);
    var rgb = u.accents[2] * 0.04 + vec3<f32>(0.010);
    rgb = rgb + hue * (on * (0.30 + 0.60 * ring * (0.4 + 0.6 * kick)));
    // the strap's dark rim
    rgb = rgb * (1.0 - 0.20 * on * (1.0 - smoothstep(w * 0.3, w, dmin)));
    rgb = rgb * (0.82 + 0.28 * kick);
    rgb = rgb + u.accents[1] * (0.05 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
