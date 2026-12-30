// native/number-ford: the Ford circles — one tangent circle for every reduced
// fraction p/q, sitting on the line y = 0 with radius 1/(2 q^2) (Lester Ford,
// 1938; the same data as the Farey sequence). Each circle touches the line and
// its neighbours, and circles for coprime p and q nest forever. The field turns
// slowly; the kick swells the circles' light.
//
// A pixel belongs to the circle of the reduced fraction nearest its x, found
// exactly by the Stern-Brocot search for the Farey neighbours with denominator
// up to 1/sqrt(y) — the largest circle that can reach that height.

const QMAX: f32 = 48.0;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The colour and light of the Ford circle p/q at the point (x, y), y > 0.
fn circle_at(p: i32, q: i32, x: f32, y: f32) -> vec4<f32> {
    let qf = f32(q);
    let dx = x - f32(p) / qf;
    let cy = 1.0 / (2.0 * qf * qf);
    let dy = y - cy;
    let h = sqrt(dx * dx + dy * dy) / cy; // 0 at centre, 1 at the rim
    let fill = 1.0 - smoothstep(0.8, 1.0, h);
    let rim = exp(-(h - 1.0) * (h - 1.0) * 4000.0);
    // the denominator colours the circle; the rim picks up the hot accent
    let base = gradient(log2(qf) * 0.7) * (0.25 + 0.75 * fill);
    return vec4<f32>(base + u.accents[1] * (0.85 * rim), fill + rim);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // the classic frame: x in [0,1], the circles rising from y = 0
    var x = p.x + 0.5;
    var y = -p.y * 1.0 + 0.3;
    // a slow turn around the middle of the frame: the field swings, never loops
    let ca = cos(u.time * 0.04);
    let sa = sin(u.time * 0.04);
    let c = vec2<f32>(x - 0.5, y - 0.3);
    x = ca * c.x + sa * c.y + 0.5;
    y = -sa * c.x + ca * c.y + 0.3;

    // the line and the empty half below it: dark, tinted by the cool accent
    var rgb = u.accents[0] * 0.04;
    let line = exp(-abs(y) * 140.0);
    rgb = rgb + u.accents[0] * (0.16 * line);

    if (y > 0.0) {
        // the largest denominator that can reach this height
        let qlim = min(floor(1.0 / sqrt(y)), QMAX);
        if (qlim >= 1.0) {
            let fx = fract(x);
            // Stern-Brocot: the Farey neighbours of fx with denominators <= qlim
            var la: i32 = 0;
            var lb: i32 = 1;
            var ua: i32 = 1;
            var ub: i32 = 1;
            for (var g: i32 = 0; g < 256; g = g + 1) {
                let na = la + ua;
                let nb = lb + ub;
                if (f32(nb) > qlim) {
                    break;
                }
                let med = f32(na) / f32(nb);
                if (fx < med) {
                    ua = na;
                    ub = nb;
                } else {
                    la = na;
                    lb = nb;
                }
            }
            // the two neighbours' circles: at most one holds the point
            let a = circle_at(la, lb, fx, y);
            let b = circle_at(ua, ub, fx, y);
            let use_b = b.a > a.a;
            let top = select(a, b, use_b);
            rgb = mix(rgb, top.rgb, clamp(top.a, 0.0, 1.0));
        }
    }

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
