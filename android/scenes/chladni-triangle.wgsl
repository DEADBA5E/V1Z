// native/chladni-triangle: the modes of the equilateral triangle's membrane,
// computed analytically: Lame's eigenfunctions, the antisymmetrized sum of
// the six plane waves a triangular lattice's symmetry group (D3) makes of
// one wavevector k = m b1 + n b2. Valid mode numbers are the lattice points
// m = n mod 3 or m + n = 0 mod 3; the pitch goes as m^2 + n^2 - m n.
//
// The nodal lines of these modes are the webs Chladni-figure triangles of
// sand draw: threefold, hexagon-adjacent, nothing like the square's. The
// scene walks the low lattice points ((1,1), (1,2), (2,2), (2,4), ...) on
// irrational drifts, two figures always fading through each other so it
// never steps. Drawn as the distance to the nodal line, |psi| / |grad psi|.
//
// The music: the kick tightens and brightens the web, the bass swells the
// field, the mids tilt the triangle's slow turn.

const PI: f32 = 3.141592653589793;
const SQ3: f32 = 1.7320508075688772;

// The reciprocal basis of the unit triangular lattice.
const B1: vec2<f32> = vec2<f32>(6.283185307179586, -3.6275987284684357);
const B2: vec2<f32> = vec2<f32>(0.0, 7.255197456936871);

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// psi and grad psi of the triangle mode (m, n) at p (in the triangle's
// frame): the antisymmetrized D3 sum of exp(i k p), real part (the imag
// part cancels). grad accumulates k-weighted.
fn tri(m: f32, n: f32, p: vec2<f32>) -> vec3<f32> {
    let k0 = m * B1 + n * B2;
    var psi = 0.0;
    var gr = vec2<f32>(0.0);
    // the rotation by 120 degrees and the reflection across the x axis make
    // the six wavevectors; rotations add, reflections subtract
    var k = k0;
    var sgn = 1.0;
    for (var i = 0; i < 6; i = i + 1) {
        if (i == 3) {
            k = vec2<f32>(k0.x, -k0.y);
            sgn = -1.0;
        }
        let ph = dot(k, p);
        psi = psi + sgn * cos(ph);
        gr = gr - sgn * sin(ph) * k;
        // rotate k by 120 degrees
        k = vec2<f32>(-0.5 * k.x - 0.8660254037844386 * k.y, 0.8660254037844386 * k.x - 0.5 * k.y);
    }
    return vec3<f32>(psi, gr);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var q = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // slow turn of the whole triangle, riding the mids
    let turn = u.time * (0.05 + 0.04 * u.mid);
    let ca = cos(turn);
    let sa = sin(turn);
    q = vec2<f32>(ca * q.x - sa * q.y, sa * q.x + ca * q.y);
    // the triangle's frame: side 1, centred on its centroid
    let p = q / 0.72 + vec2<f32>(0.5, 0.5 - 0.2886751345948129);

    // the walk through the low lattice points, on irrational drifts
    let t = u.time * 0.12;
    let m1 = 2.1 + 1.6 * sin(t * 1.41421356 + 0.9);
    let n1 = 2.0 + 1.5 * sin(t * 1.73205081 + 2.8);
    let m2 = 3.2 + 1.8 * sin(t * 1.15470054 + 4.6);
    let n2 = 2.6 + 1.4 * sin(t * 1.29099445 + 1.9);
    let blend = 0.5 + 0.5 * sin(u.time * 0.317 + 0.5);

    let a = tri(m1, n1, p);
    let b = tri(m2, n2, p);
    let psi = mix(a.x, b.x, blend);
    let gr = mix(a.yz, b.yz, blend);

    let dist = abs(psi) / (length(gr) + 1e-4);

    let kick = exp(-6.0 * fract(u.beat));
    let width = 0.030 * (1.0 - 0.35 * kick - 0.2 * u.bass);
    let line = exp(-dist * dist / (width * width));

    // the triangle's mask: three half-planes, softened to a one-pixel edge
    let e1 = p.y;
    let e2 = SQ3 * p.x - p.y;
    let e3 = SQ3 * (1.0 - p.x) - p.y;
    let inside = smoothstep(-0.004, 0.004, min(e1, min(e2, e3)) / 1.2);

    // the plate itself: a cool wash of the deep and mid accents, brighter at
    // the antinodes, the triangle lit a step above the ground around it
    let field = 0.5 + 0.5 * clamp(psi / 3.0, -1.0, 1.0);
    let wash = 0.5 + 0.5 * cos(p.x * 0.5 + p.y * 0.35 + turn);
    var rgb = mix(u.accents[0], u.accents[1], wash) * (0.30 + 0.15 * field);
    rgb = rgb * (0.25 + 0.75 * inside);
    // the nodal web glows hot in the light accent
    let halo = exp(-dist * dist / (width * width * 4.0));
    rgb = rgb + u.accents[2] * (halo * 0.7 + line * 0.9) * (0.9 + 0.4 * kick + 0.3 * u.bass) * (0.25 + 0.75 * inside);
    rgb = rgb + u.accents[1] * (0.10 * field * field * (0.3 + u.mid)) * inside;
    // the edges of the plate read as a faint rim
    let rim = (1.0 - inside) * smoothstep(0.02, 0.0, min(e1, min(e2, e3)) + 0.01);
    rgb = rgb + u.accents[1] * (rim * 0.3);

    return vec4<f32>(rgb * u.fade, u.fade);
}
