// native/complex-grid: a conformal map of a grid — the image of the integer grid of the
// z-plane under f(z) = z^2. The vertical lines Re z = m become confocal parabolas, the
// horizontal lines Im z = n become the orthogonal family, so the frame is a woven net of
// parabolas, each line colored by its index through the accent wheel. The source grid drifts on
// two incommensurable speeds and the picture turns, so the net flows forever without repeating;
// the treble sharpens the lines and the kick brightens them. Both square roots are folded in, so
// the full grid (both signs of the index) shows through the branch.

const TAU: f32 = 6.283185307179586;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let x = (in.uv.x - 0.5) * aspect;
    let y = 0.5 - in.uv.y;
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));

    let uu = x * 2.4;
    let vv = y * 2.4;
    let rot = 0.09 * t;
    let cr = cos(rot);
    let sr = sin(rot);
    let wr = uu * cr - vv * sr;
    let wi = uu * sr + vv * cr;
    // z = sqrt(w), principal branch (polar)
    let mag = length(vec2<f32>(wr, wi));
    let r = sqrt(mag);
    let a = 0.5 * atan2(wi, wr);
    let zr = r * cos(a);
    let zi = r * sin(a);

    let gx = 0.18 * t;
    let gy = 0.13 * t;
    // a dense grid (lines every SP in the z-plane) so the conformal image weaves the frame
    let sp = 0.4;
    let wdt = 0.055 + 0.02 * u.treb;
    let ws2 = (wdt / sp) * (wdt / sp);

    // sheet z
    let fx1 = (zr - gx) / sp;
    let fy1 = (zi - gy) / sp;
    let mx1 = fx1 - round(fx1);
    let my1 = fy1 - round(fy1);
    let v1 = exp(-(mx1 * mx1) / ws2);
    let h1 = exp(-(my1 * my1) / ws2);
    let cv1 = gradient(round(fx1) * 0.14 + 0.5);
    let ch1 = gradient(round(fy1) * 0.14 + 0.83);
    // sheet -z
    let fx2 = (-zr - gx) / sp;
    let fy2 = (-zi - gy) / sp;
    let mx2 = fx2 - round(fx2);
    let my2 = fy2 - round(fy2);
    let v2 = exp(-(mx2 * mx2) / ws2);
    let h2 = exp(-(my2 * my2) / ws2);
    let cv2 = gradient(round(fx2) * 0.14 + 0.5);
    let ch2 = gradient(round(fy2) * 0.14 + 0.83);

    let vline = max(v1, v2);
    let hline = max(h1, h2);
    let cv = select(cv2, cv1, v1 >= v2);
    let ch = select(ch2, ch1, h1 >= h2);

    // dark accent-tinted background with a soft radial glow
    let rad = length(vec2<f32>(uu, vv));
    let glow = 0.15 + 0.08 * (1.0 - smoothstep(0.0, 1.4, rad));
    var rgb = vec3<f32>(u.accents[0].x * glow, u.accents[0].y * glow, u.accents[0].z * glow);
    rgb = rgb + cv * (vline * 1.05) + ch * (hline * 0.95);
    rgb = rgb * (0.7 + 0.5 * kick) + u.accents[2] * (0.08 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
