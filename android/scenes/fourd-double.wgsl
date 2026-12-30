// native/fourd-double: an isoclinic (double) rotation of the 3-sphere — a
// rotation in two planes at once — seen stereographically as a cloud of points
// each carried round its own circle, the circles linked into two families that
// turn independently.
//
// The 3-sphere is R^4's unit sphere; an isoclinic rotation turns the z1-plane
// and the z2-plane at once, (z1, z2) -> (z1 e^{i a1}, z2 e^{i a2}), the two
// rates incommensurate so nothing ever comes back. Sixty-four points are
// spread over the sphere (a Fibonacci distribution) and each is projected
// straight through the stereographic map — a point (x1,x2,x3,x4) goes to
// (x1, x2, x3) / (1 - x4) in R^3, and an orthographic camera takes the first
// two coordinates as the screen — so each point is a glowing node and the
// cloud's two turns read as one rotation in each of two planes.
//
// The music: the bass speeds the turn, the mids shift the cloud's color, the
// kick brightens the nodes, the treble sparks them.

const TAU: f32 = 6.283185307179586;

// A smooth color cycling through the three accents.
fn grad(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// 64 points on the unit 3-sphere (Fibonacci distribution).
const POINTS: array<vec4<f32>, 64> = array<vec4<f32>, 64>(
    vec4<f32>(0.14396120, 0.00000000, 0.98958333, 0.00000000),
    vec4<f32>(-0.18289638, -0.16754806, -0.83139693, 0.49724813),
    vec4<f32>(0.02784670, 0.31729884, 0.44843098, -0.83513811),
    vec4<f32>(0.22807653, -0.29748544, 0.04285299, 0.92609240),
    vec4<f32>(-0.41627991, 0.07363405, -0.50062108, -0.75542544),
    vec4<f32>(0.39217591, 0.24947021, 0.79860160, 0.38235867),
    vec4<f32>(-0.13044843, -0.48526165, -0.86088878, 0.07984262),
    vec4<f32>(-0.24738557, 0.47632585, 0.68103082, -0.49810750),
    vec4<f32>(0.53368675, -0.19490155, -0.32068038, 0.75786274),
    vec4<f32>(-0.55203038, -0.22787011, -0.11090832, -0.79437838),
    vec4<f32>(0.26457241, 0.56537587, 0.48986544, 0.60859133),
    vec4<f32>(0.19436557, -0.61966807, -0.71325217, -0.26363773),
    vec4<f32>(-0.58234338, 0.33747989, 0.72696875, -0.13601450),
    vec4<f32>(0.67905201, 0.14928768, -0.53847375, 0.47607519),
    vec4<f32>(-0.41189561, -0.58587911, 0.21145105, -0.66511362),
    vec4<f32>(-0.09457183, 0.72980431, 0.15515053, 0.65906764),
    vec4<f32>(0.57696095, -0.48626330, -0.45693849, -0.47103215),
    vec4<f32>(-0.77151006, -0.03190436, 0.61380266, 0.16431869),
    vec4<f32>(0.55916143, 0.55644031, -0.59108159, 0.16833070),
    vec4<f32>(-0.03716793, -0.80379070, 0.40660669, -0.43267778),
    vec4<f32>(-0.52513394, 0.62928597, -0.12241645, 0.55968537),
    vec4<f32>(0.82634271, -0.11118324, -0.17559404, -0.52341450),
    vec4<f32>(-0.69544358, -0.48387153, 0.40353532, 0.34552251),
    vec4<f32>(0.18873800, 0.83895935, -0.50313704, -0.08589702),
    vec4<f32>(0.43352010, -0.75655038, 0.45646620, -0.17700410),
    vec4<f32>(-0.84154295, 0.26847515, -0.28808859, 0.36977227),
    vec4<f32>(0.81163364, 0.37499533, 0.05488948, -0.44454076),
    vec4<f32>(-0.34908117, -0.83411160, 0.17264869, 0.39063103),
    vec4<f32>(-0.30926482, 0.85983499, -0.33166768, -0.23459671),
    vec4<f32>(0.81680204, -0.42928826, 0.38428611, 0.02949898),
    vec4<f32>(-0.90041420, -0.23734629, -0.32629653, 0.16263942),
    vec4<f32>(0.50787974, 0.78986968, 0.18532049, -0.28951749),
    vec4<f32>(0.16030225, -0.93275292, -0.00980641, 0.32276773),
    vec4<f32>(-0.75368646, 0.58369716, -0.14711131, -0.26384200),
    vec4<f32>(0.95635803, 0.07923231, 0.24363342, 0.14051447),
    vec4<f32>(-0.65564862, -0.70873694, -0.26038389, 0.00413187),
    vec4<f32>(0.00473620, 0.97086425, 0.20363724, -0.12622222),
    vec4<f32>(0.65561274, -0.72271736, -0.10041321, 0.19434184),
    vec4<f32>(-0.97603596, 0.09045879, -0.01228410, -0.19753508),
    vec4<f32>(0.78397051, 0.59500566, 0.10015226, 0.14604120),
    vec4<f32>(-0.17678522, -0.97176794, -0.14198254, -0.06523052),
    vec4<f32>(-0.52769963, 0.83856749, 0.13462261, -0.01464329),
    vec4<f32>(0.95808503, -0.26257139, -0.09140076, 0.06910312),
    vec4<f32>(-0.88576792, -0.45456147, 0.03515873, -0.08690757),
    vec4<f32>(0.34669148, 0.93514073, 0.01122711, 0.07204715),
    vec4<f32>(0.37653091, -0.92493881, -0.03329733, -0.04004949),
    vec4<f32>(-0.90321451, 0.42805021, 0.02947995, 0.01036799),
    vec4<f32>(0.95556091, 0.29460964, -0.01020731, 0.00207791),
    vec4<f32>(-0.50559492, -0.86270810, -0.00769351, 0.00702259),
    vec4<f32>(-0.20984984, 0.97723410, 0.00899425, -0.02992768),
    vec4<f32>(0.81414055, -0.57832731, 0.01273754, 0.05050177),
    vec4<f32>(-0.98968171, -0.12334213, -0.05159495, -0.05152477),
    vec4<f32>(0.64531480, 0.75814230, 0.09093431, 0.02280381),
    vec4<f32>(0.03620319, -0.99275374, -0.10968984, 0.03312824),
    vec4<f32>(-0.69544817, 0.70570119, 0.09115748, -0.10013984),
    vec4<f32>(0.98642895, -0.05043678, -0.03096024, 0.15315197),
    vec4<f32>(-0.75871670, -0.62688952, -0.05897929, -0.16697290),
    vec4<f32>(0.13544675, 0.97081572, 0.15236015, 0.12632257),
    vec4<f32>(0.55338555, -0.80368705, -0.21618710, -0.03338711),
    vec4<f32>(-0.94615186, 0.21770733, 0.22197463, -0.09015231),
    vec4<f32>(0.84004165, 0.47593402, -0.15676966, 0.20794258),
    vec4<f32>(-0.29612293, -0.91280318, 0.03003236, -0.27964195),
    vec4<f32>(-0.39560142, 0.86732069, 0.12648587, 0.27432766),
    vec4<f32>(0.87126112, -0.36963344, -0.26655877, -0.18226793),
);

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let scale = 0.85 * (1.0 + 0.06 * (u.bass - 0.5));
    let sx = (in.uv.x - 0.5) * 2.0 * aspect * scale;
    let sy = (in.uv.y - 0.5) * 2.0 * scale;
    let px_per_unit = u.resolution.y / (2.0 * scale);
    // the two planes, turning at incommensurate rates (bass speeds them)
    let a1 = TAU * fract(u.time * 0.031 + 0.2 * u.bass);
    let a2 = TAU * fract(u.time * 0.047 + 0.2 * u.bass);
    let ca1 = cos(a1); let sa1 = sin(a1);
    let ca2 = cos(a2); let sa2 = sin(a2);

    var best = 1e9;
    var hue = 0.0;
    let ox = sx * px_per_unit;
    let oy = sy * px_per_unit;
    for (var i = 0; i < 64; i = i + 1) {
        let q = POINTS[i];
        // rotate in the z1-plane and the z2-plane at once
        let x1 = q.x * ca1 - q.y * sa1;
        let x2 = q.x * sa1 + q.y * ca1;
        let x3 = q.z * ca2 - q.w * sa2;
        let x4 = q.z * sa2 + q.w * ca2;
        // stereographic projection, orthographic to the screen
        let d = 1.0 / (1.0 - x4);
        let dx = x1 * d * px_per_unit - ox;
        let dy = x2 * d * px_per_unit - oy;
        let dd = dx * dx + dy * dy;
        if (dd < best) {
            best = dd;
            hue = atan2(q.y, q.x) / TAU + f32(i) * 0.001;
        }
    }

    let gp = sqrt(best);
    let glow = exp(-gp * gp / 48.0);
    let halo = exp(-gp * gp / 360.0);
    var rgb = u.accents[0] * 0.05;
    rgb = rgb + grad(hue + u.mid * 0.3) * (0.95 * glow);
    rgb = rgb + grad(hue) * (0.3 * halo);
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.8 + 0.3 * kick);
    rgb = rgb + u.accents[2] * (0.16 * u.treb * glow);
    return vec4<f32>(rgb * u.fade, u.fade);
}
