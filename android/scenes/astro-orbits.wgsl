// native/astro-orbits: orbits and gravity assists — a heavy mass with a
// planet on a bound Kepler ellipse, and a stream of test bodies slingshot
// past it on hyperbolae, colored through the three accent colors.
//
// A test particle in a point-mass potential follows a conic. The bound ones
// are the ellipses: r = a(1-e^2) / (1 + e cos phi), the particle's place on
// one from Kepler's equation M = E - e sin E. The unbound ones are the
// gravity-assist hyperbolae: r = a(e^2-1) / (1 + e cos phi) with a negative,
// and the particle's place from the hyperbolic Kepler equation
// M = e sinh F - F. Each body comes in from its asymptote, whips around the
// focus, and leaves faster than it came — the swing that threw Voyager out.
//
// The hyperbolae are drawn as the real family of conics (one per incoming
// direction, so the frame fills with their geometry), and particles stream
// along them: each particle's mean anomaly advances with the music, the
// bass feeding the mean motion (the swarm surges on the kick), the mids
// swinging the incoming asymptotes. A single planet rides its ellipse as a
// steady anchor. The streams never repeat: the bodies' phases and motions
// are irrationally related.

const TAU: f32 = 6.283185307179586;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// Elliptic Kepler's equation M = E - e sin E, solved by Newton. Two steps
// are plenty for a planet drawn as a soft dot: the error is far below a pixel.
fn keplerE(M: f32, e: f32) -> f32 {
    var E = M;
    for (var i = 0; i < 2; i = i + 1) {
        E = E - (E - e * sin(E) - M) / (1.0 - e * cos(E));
    }
    return E;
}

// Hyperbolic Kepler's equation M = e sinh F - F, solved by Newton. Two steps
// from this starter already put the body within a small part of a pixel of
// its exact place, so the five it once took are wasted work for a soft dot.
// sinh and cosh are built from one exp(F) each step, so the pair costs one
// exponential, not two library calls.
fn keplerH(M: f32, e: f32) -> f32 {
    var F = log(2.0 * abs(M) / e + 1.8) * sign(M);
    for (var i = 0; i < 2; i = i + 1) {
        let ef = exp(F);
        let inv = 1.0 / ef;
        let s = 0.5 * (ef - inv);
        let c = 0.5 * (ef + inv);
        F = F - (e * s - F - M) / (e * c - 1.0);
    }
    return F;
}

// The point on a hyperbola of semi-major a (negative) and eccentricity e at
// mean anomaly M, in the frame whose x axis points at periapsis.
fn hyperbola(a: f32, e: f32, M: f32) -> vec2<f32> {
    let F = keplerH(M, e);
    let ef = exp(F);
    let ch = 0.5 * (ef + 1.0 / ef);
    let sh = 0.5 * (ef - 1.0 / ef);
    let x = a * (e - ch);
    let y = a * sqrt(e * e - 1.0) * sh;
    return vec2<f32>(x, y);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let kick = exp(-6.0 * fract(u.beat));
    // the central mass at the origin; the whole scene turns slowly
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.6;
    let turn = 0.05 * u.time;
    p = mul(p, vec2<f32>(cos(turn), -sin(turn)));

    // time is fed by the beat: the swarm surges with the kick, and the
    // mids swing the asymptotes
    let tt = u.time * (0.7 + 0.5 * u.bass);

    // the central mass: a compact bright body with a glow
    let mr = length(p);
    var col = u.accents[0] * 0.025;
    col = col + u.accents[2] * (0.85 * exp(-mr * mr * 24.0));
    col = col + u.accents[1] * (0.22 * exp(-mr * 3.0));

    // --- the bound planet: one Kepler ellipse, steady and repeating
    let aell = 0.62;
    let eell = 0.44;
    let well = 0.4;
    let nell = 0.34;
    let pfe = mul(p, vec2<f32>(cos(well), -sin(well)));
    let phe = atan2(pfe.y, pfe.x);
    let rell = aell * (1.0 - eell * eell) / (1.0 + eell * cos(phe));
    let dell = abs(length(pfe) - rell);
    col = col + u.accents[1] * (exp(-dell * dell * 600.0) * 0.16);
    let Mell = nell * tt;
    let Eell = keplerE(Mell, eell);
    let xell = aell * (cos(Eell) - eell);
    let yell = aell * sqrt(1.0 - eell * eell) * sin(Eell);
    let planet = mul(vec2<f32>(xell, yell), vec2<f32>(cos(well), sin(well)));
    let pld = length(p - planet);
    col = col + u.accents[2] * (exp(-pld * pld * 900.0) * 1.1);
    col = col + u.accents[1] * (exp(-pld * 8.0) * 0.12);

    // --- the slingshot stream: a family of hyperbolae, one per incoming
    // direction, each carrying a particle that streams past the mass.
    let ntraj = 6;
    let Mwin = 2.9;
    for (var i = 0; i < ntraj; i = i + 1) {
        let fi = f32(i);
        // periapsis and eccentricity hashed from the index; orientation by
        // the golden angle so the fan never repeats
        let q = 0.16 + 0.26 * fract(sin(fi * 91.7) * 400.0);
        let e = 1.35 + 1.25 * fract(sin(fi * 53.3) * 200.0);
        // the mids swing the incoming asymptotes
        let w = fi * 2.3999632297 + 0.14 * u.mid * sin(0.23 * u.time + fi * 1.7);
        let a = -q / (e - 1.0);
        let cw = vec2<f32>(cos(w), sin(w));

        // the trajectory as a curve: r = q(1+e)/(1+e cos phi) in the frame
        // whose x axis points at periapsis (the near branch, 1+e cos phi>0)
        let pf = mul(p, vec2<f32>(cos(w), -sin(w)));
        let phi = atan2(pf.y, pf.x);
        let denom = max(1.0 + e * cos(phi), 1e-4);
        let near = step(0.02, denom);
        let rcurve = q * (1.0 + e) / denom;
        let dcurve = length(pf) - rcurve;
        col = col + gradient(0.3 + fi * 0.11) * (exp(-dcurve * dcurve * 900.0) * near * 0.16);

        // the particle streaming along this curve, wrapped through a window
        // about periapsis so the stream never empties and never restarts
        let Mr = fract((0.5 + 0.21 * fi + (0.16 + 0.13 * fract(fi * 0.37)) * tt) * (0.5 / Mwin)) * (2.0 * Mwin) - Mwin;
        let fade = 1.0 - smoothstep(0.55 * Mwin, Mwin, abs(Mr));
        // the particle's trail, fading behind it
        for (var j = 0; j < 6; j = j + 1) {
            let fj = f32(j);
            let Mj = Mr - fj * 0.27;
            let afade = 1.0 - smoothstep(0.55 * Mwin, Mwin, abs(Mj));
            let tfade = fade * afade * (1.0 - fj / 7.0);
            let pos = mul(hyperbola(a, e, Mj), cw);
            let d = length(p - pos);
            let heat = 1.0 - fj * 0.10;
            col = col + gradient(0.3 + fi * 0.11 + fj * 0.03) * (exp(-d * d * 480.0) * tfade * heat * 0.55);
        }
        // the particle's head: brightest at periapsis
        let head = mul(hyperbola(a, e, Mr), cw);
        let hd = length(p - head);
        col = col + gradient(0.3 + fi * 0.11) * (exp(-hd * hd * 1300.0) * fade * (1.1 + 0.5 * kick));
    }

    // faint periapsis rings: the closest approaches, where the streams swing
    // hardest
    let r34 = (mr - 0.34) * 10.0;
    col = col + u.accents[1] * (exp(-r34 * r34) * 0.10);

    col = col * (0.9 + 0.28 * kick);
    return vec4<f32>(col * u.fade, u.fade);
}
