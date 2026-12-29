//! cymatics — the plate, the sand on it, and the landscape, ported to Rust
//! from `sync-the-cuts/public/kit/cymatics.js` (which re-exports the pinned
//! copies of `vendor/cymatics/plate.js`, `sand.js`, and `landscape.js`).
//!
//! - [`plate`] is the physics of a thin Chladni plate: its modes and the
//!   driven acceleration field, and the grains that hop on it.
//! - [`sand`] is that plate kept as one state a caller holds, steps and draws.
//! - [`landscape`] is a track's reading section read back: the energy against
//!   time and pitch, its peaks, and the helix.
//!
//! Everything is pure and deterministic: the same state stepped through the
//! same fields gives the same grains, to the bit.

pub mod plate {
    use std::f64::consts::{PI, SQRT_2};

    /// The numbers the instrument is tuned by.
    pub struct Model {
        pub q: f64,
        pub force: f64,
        pub gref: f64,
        pub hop: f64,
        pub floor: f64,
    }

    pub const MODEL: Model = Model {
        q: 150.0,
        force: 0.02,
        gref: 30.0,
        hop: 1.0,
        floor: 0.2,
    };

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Material {
        pub e: f64,
        pub rho: f64,
        pub nu: f64,
    }

    pub fn material(name: &str) -> Material {
        match name {
            "brass" => Material {
                e: 100e9,
                rho: 8500.0,
                nu: 0.34,
            },
            "steel" => Material {
                e: 200e9,
                rho: 7850.0,
                nu: 0.29,
            },
            "glass" => Material {
                e: 70e9,
                rho: 2500.0,
                nu: 0.22,
            },
            _ => Material {
                e: 69e9,
                rho: 2700.0,
                nu: 0.33,
            }, // aluminium
        }
    }

    /// `K = sqrt(D / ρh) / L²` in Hz, for a plate of side or diameter `l` (m)
    /// and thickness `h` (m).
    pub fn stiffness(mat: Material, l: f64, h: f64) -> f64 {
        h / (l * l) * (mat.e / (12.0 * mat.rho * (1.0 - mat.nu * mat.nu))).sqrt()
    }

    // ---- Bessel functions of integer order, by Miller's backward recurrence ----

    fn miller(nmax: usize, x: f64, sign: f64) -> Vec<f64> {
        let mut out = vec![0.0; nmax + 1];
        if x < 1e-9 {
            out[0] = 1.0;
            return out;
        }
        let big = (nmax as f64).max(x);
        let m = 2 * (((big + 14.0 + (60.0 * big).sqrt()) / 2.0).ceil() as usize);
        let (mut bp, mut b, mut sum) = (0.0, 1e-250, 0.0);
        let mut k = m;
        while k >= 1 {
            if sign > 0.0 || k.is_multiple_of(2) {
                sum += 2.0 * b;
            }
            if k <= nmax {
                out[k] = b;
            }
            let t = (2.0 * k as f64 / x) * b + sign * bp;
            bp = b;
            b = t;
            if b.abs() > 1e200 {
                b *= 1e-200;
                bp *= 1e-200;
                sum *= 1e-200;
                for o in out[k..=nmax].iter_mut() {
                    *o *= 1e-200;
                }
            }
            if k == 0 {
                break;
            }
            k -= 1;
        }
        out[0] = b;
        sum += b;
        for o in out.iter_mut() {
            *o /= sum;
        }
        out
    }

    /// `J_k(x)` for k = 0..nmax.
    pub fn bessel_j(nmax: usize, x: f64) -> Vec<f64> {
        miller(nmax, x, -1.0)
    }

    /// `exp(-x) I_k(x)` for k = 0..nmax.
    pub fn bessel_ie(nmax: usize, x: f64) -> Vec<f64> {
        miller(nmax, x, 1.0)
    }

    // ---- the resonance curve of one mode ----

    /// The acceleration per unit force as a complex number (re, im).
    pub fn resonance(f: f64, fk: f64, q: f64) -> (f64, f64) {
        let a = fk * fk - f * f;
        let b = f * fk / q;
        (f * f * a / (a * a + b * b), -f * f * b / (a * a + b * b))
    }

    /// A mode of a plate: its frequency `omega` and a label.
    #[derive(Debug, Clone, Copy)]
    pub struct Mode {
        pub omega: f64,
        pub m: usize,
        pub n: usize,
        pub s: usize,
        pub lambda: f64,
        pub c: f64,
        pub rigid: bool,
    }

    // ---- the square plate ----

    pub const SQUARE_M: usize = 24;

    /// A square plate: cos modes (free, m,n = 0..M−1) or sin modes (supported,
    /// m,n = 1..M).
    #[derive(Debug, Clone)]
    pub struct Square {
        pub edge: &'static str,
        pub m: usize,
        pub first: usize,
        pub modes: Vec<Mode>,
    }

    impl Square {
        pub fn new(edge: &str) -> Self {
            let m = SQUARE_M;
            let free = edge != "supported";
            let first = if free { 0 } else { 1 };
            let mut modes = Vec::with_capacity(m * m);
            for mm in 0..m {
                for nn in 0..m {
                    let a = mm + first;
                    let b = nn + first;
                    modes.push(Mode {
                        omega: PI / 2.0 * (a * a + b * b) as f64,
                        m: a,
                        n: b,
                        s: 0,
                        lambda: 0.0,
                        c: 0.0,
                        rigid: false,
                    });
                }
            }
            Square {
                edge: if free { "free" } else { "supported" },
                m,
                first,
                modes,
            }
        }

        /// One axis of a mode, normalised so its mean square over the side is 1.
        pub fn axis(&self, m: usize, x: f64) -> f64 {
            if self.edge == "free" {
                if m == 0 {
                    1.0
                } else {
                    SQRT_2 * (m as f64 * PI * x).cos()
                }
            } else {
                SQRT_2 * (m as f64 * PI * x).sin()
            }
        }

        pub fn mode(&self, k: usize, x: f64, y: f64) -> f64 {
            let md = &self.modes[k];
            self.axis(md.m, x) * self.axis(md.n, y)
        }

        pub fn inside(&self, x: f64, y: f64) -> bool {
            (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)
        }

        /// How hard a unit force at (x0, y0) drives each mode: `φ_k(x0, y0)`.
        pub fn drive(&self, x0: f64, y0: f64) -> Vec<f64> {
            (0..self.modes.len())
                .map(|k| self.mode(k, x0, y0))
                .collect()
        }

        /// The driven field on a (g+1)² grid of nodes, in units of g. Returns
        /// the peak acceleration.
        #[allow(clippy::too_many_arguments)]
        pub fn field(
            &self,
            f: f64,
            k: f64,
            q: f64,
            x0: f64,
            y0: f64,
            force: f64,
            buf: &mut FieldBuf,
        ) -> f32 {
            let g1 = buf.g + 1;
            let m = self.m;
            let first = self.first;
            // basis[m][i] = axis(m + first, i / g)
            let mut basis = vec![0.0_f32; m * g1];
            for mm in 0..m {
                for i in 0..g1 {
                    basis[mm * g1 + i] = self.axis(mm + first, i as f64 / buf.g as f64) as f32;
                }
            }
            let mut bre = vec![0.0_f32; m * g1];
            let mut bim = vec![0.0_f32; m * g1];
            for mm in 0..m {
                let ax = self.axis(mm + first, x0);
                if ax.abs() < 1e-12 {
                    continue;
                }
                let mo = mm * g1;
                for nn in 0..m {
                    let w = ax * self.axis(nn + first, y0);
                    if w.abs() < 1e-12 {
                        continue;
                    }
                    let fk = k * self.modes[mm * m + nn].omega;
                    let (hr, hi) = resonance(f, fk, q);
                    let (wr, wi) = (w * hr, w * hi);
                    let no = nn * g1;
                    for j in 0..g1 {
                        let bn = basis[no + j];
                        bre[mo + j] += wr as f32 * bn;
                        bim[mo + j] += wi as f32 * bn;
                    }
                }
            }
            let mut peak = 0.0_f32;
            let mut re = vec![0.0_f32; g1];
            let mut im = vec![0.0_f32; g1];
            for j in 0..g1 {
                re.fill(0.0);
                im.fill(0.0);
                for mm in 0..m {
                    let br = bre[mm * g1 + j];
                    let bi = bim[mm * g1 + j];
                    let o = mm * g1;
                    if br == 0.0 && bi == 0.0 {
                        continue;
                    }
                    for i in 0..g1 {
                        let bm = basis[o + i];
                        re[i] += br * bm;
                        im[i] += bi * bm;
                    }
                }
                let o = j * g1;
                for i in 0..g1 {
                    let a = force * ((re[i] * re[i] + im[i] * im[i]) as f64).sqrt();
                    buf.re[o + i] = force as f32 * re[i];
                    buf.im[o + i] = force as f32 * im[i];
                    buf.amp[o + i] = a as f32;
                    if a as f32 > peak {
                        peak = a as f32;
                    }
                }
            }
            peak
        }

        pub fn label(&self, k: usize) -> String {
            let md = &self.modes[k];
            format!("{},{}", md.m, md.n)
        }
    }

    // ---- the circular plate ----

    pub const CIRCLE_LMAX: usize = 36;
    pub const CIRCLE_NR: usize = 256;

    fn edge_eq(clamped: bool, nu: f64, n: usize, lam: f64, j: f64, jp: f64, ip: f64) -> (f64, f64) {
        if clamped {
            return (jp - j * ip, -j);
        }
        let u = 1.0 - nu;
        let n2 = (n * n) as f64;
        let l2 = lam * lam;
        let l3 = l2 * lam;
        let a1 = l2 * j + u * (lam * jp - n2 * j);
        let b1 = l2 - u * (lam * ip - n2);
        let a2 = l3 * jp + u * n2 * (lam * jp - j);
        let b2 = l3 * ip - u * n2 * (lam * ip - 1.0);
        (
            a1 * b2 - a2 * b1,
            if b1.abs() > b2.abs() * 1e-3 {
                a1 / b1
            } else {
                a2 / b2
            },
        )
    }

    /// A circular plate (clamped or free), the disc of diameter 1.
    #[derive(Debug, Clone)]
    pub struct Circle {
        pub edge: &'static str,
        pub nu: f64,
        pub modes: Vec<Mode>,
        pub nmax: usize,
        pub nr: usize,
        pub radial: Vec<f32>,
    }

    impl Circle {
        pub fn new(edge: &str, nu: f64) -> Self {
            let clamped = edge == "clamped";
            let lmax = CIRCLE_LMAX;
            let nr = CIRCLE_NR;
            let nmax0 = lmax + 2;

            // scan λ once for all orders, then bisect each sign change
            let det_at = |n: usize, lam: f64| -> (f64, f64) {
                let j = bessel_j(n + 1, lam);
                let i = bessel_ie(n + 1, lam);
                edge_eq(
                    clamped,
                    nu,
                    n,
                    lam,
                    j[n],
                    n as f64 / lam * j[n] - j[n + 1],
                    n as f64 / lam + i[n + 1] / i[n],
                )
            };

            let step = 0.02;
            let mut roots: Vec<(usize, f64, f64)> = Vec::new();
            let mut prev = vec![0.0_f64; nmax0 + 1];
            let mut first = true;
            let mut lam = 0.8;
            while lam < lmax as f64 + step {
                let j = bessel_j(nmax0 + 1, lam);
                let i = bessel_ie(nmax0 + 1, lam);
                for n in 0..=nmax0 {
                    if lam < 0.5 * n as f64 {
                        prev[n] = 0.0;
                        continue;
                    }
                    let d = edge_eq(
                        clamped,
                        nu,
                        n,
                        lam,
                        j[n],
                        n as f64 / lam * j[n] - j[n + 1],
                        n as f64 / lam + i[n + 1] / i[n],
                    )
                    .0;
                    if !first && prev[n] != 0.0 && d * prev[n] < 0.0 {
                        roots.push((n, lam - step, lam));
                    }
                    prev[n] = d;
                }
                first = false;
                lam += step;
            }

            let mut modes = Vec::new();
            let mut count: std::collections::HashMap<usize, usize> =
                std::collections::HashMap::new();
            if !clamped {
                modes.push(Mode {
                    n: 0,
                    s: 0,
                    lambda: 0.0,
                    omega: 0.0,
                    c: 0.0,
                    m: 0,
                    rigid: true,
                });
                modes.push(Mode {
                    n: 1,
                    s: 0,
                    lambda: 0.0,
                    omega: 0.0,
                    c: 0.0,
                    m: 0,
                    rigid: true,
                });
            }
            for (n, lo, hi) in &roots {
                let (mut lo, mut hi) = (*lo, *hi);
                let mut dlo = det_at(*n, lo).0;
                for _ in 0..60 {
                    let mid = 0.5 * (lo + hi);
                    let dm = det_at(*n, mid).0;
                    if dm * dlo <= 0.0 {
                        hi = mid;
                    } else {
                        lo = mid;
                        dlo = dm;
                    }
                }
                let lam = 0.5 * (lo + hi);
                if lam >= lmax as f64 {
                    continue;
                }
                let e = count.entry(*n).or_insert(0);
                *e += 1;
                let s = *e - 1 + if !clamped && *n < 2 { 1 } else { 0 };
                let c = det_at(*n, lam).1;
                modes.push(Mode {
                    n: *n,
                    s,
                    lambda: lam,
                    omega: 2.0 / PI * lam * lam,
                    c,
                    m: 0,
                    rigid: false,
                });
            }
            modes.sort_by(|a, b| a.omega.partial_cmp(&b.omega).unwrap().then(a.n.cmp(&b.n)));

            let mut nmax = 0;
            for md in &modes {
                nmax = nmax.max(md.n);
            }

            // radial tables, normalised so the mode's mean square over the disc is 1
            let mut r = vec![0.0_f32; modes.len() * (nr + 1)];
            let mut tmp = vec![0.0_f64; nr + 1];
            for (q, md) in modes.iter().enumerate() {
                let edge_i = if md.rigid {
                    1.0
                } else {
                    bessel_ie(md.n, md.lambda)[md.n]
                };
                for (i, t) in tmp.iter_mut().enumerate() {
                    let rr = i as f64 / nr as f64;
                    if md.rigid {
                        *t = if md.n == 0 { 1.0 } else { rr };
                        continue;
                    }
                    let j = bessel_j(md.n, md.lambda * rr);
                    let ie = bessel_ie(md.n, md.lambda * rr);
                    *t = j[md.n] + md.c * (ie[md.n] / edge_i) * (-md.lambda * (1.0 - rr)).exp();
                }
                let mut acc = 0.0;
                for (i, &tv) in tmp.iter().enumerate() {
                    let w = if i == 0 || i == nr {
                        1
                    } else if !i.is_multiple_of(2) {
                        4
                    } else {
                        2
                    };
                    acc += w as f64 * tv * tv * (i as f64 / nr as f64);
                }
                acc /= 3.0 * nr as f64;
                let norm = 1.0 / (acc * if md.n == 0 { 2.0 } else { 1.0 }).sqrt();
                for i in 0..=nr {
                    r[q * (nr + 1) + i] = (tmp[i] * norm) as f32;
                }
            }

            Circle {
                edge: if clamped { "clamped" } else { "free" },
                nu,
                modes,
                nmax,
                nr,
                radial: r,
            }
        }

        /// Radial part of mode `k` at `r` (in radii), by linear interpolation.
        pub fn radial(&self, k: usize, r: f64) -> f64 {
            let t = r.clamp(0.0, 1.0) * self.nr as f64;
            let i = (t.floor() as usize).min(self.nr - 1);
            let o = k * (self.nr + 1) + i;
            self.radial[o] as f64
                + (t - i as f64) * (self.radial[o + 1] as f64 - self.radial[o] as f64)
        }

        /// Mode `k` at (x, y), its angular pattern turned to `th0`.
        pub fn mode(&self, k: usize, x: f64, y: f64, th0: f64) -> f64 {
            let dx = 2.0 * x - 1.0;
            let dy = 2.0 * y - 1.0;
            let r = (dx * dx + dy * dy).sqrt();
            let n = self.modes[k].n;
            if n == 0 {
                self.radial(k, r)
            } else {
                self.radial(k, r) * (n as f64 * (dy.atan2(dx) - th0)).cos()
            }
        }

        pub fn inside(&self, x: f64, y: f64) -> bool {
            let dx = 2.0 * x - 1.0;
            let dy = 2.0 * y - 1.0;
            dx * dx + dy * dy <= 1.0
        }

        /// The weight is the radial part at the drive's radius.
        pub fn drive(&self, x0: f64, y0: f64) -> Vec<f64> {
            let dx = 2.0 * x0 - 1.0;
            let dy = 2.0 * y0 - 1.0;
            let r0 = (dx * dx + dy * dy).sqrt();
            (0..self.modes.len()).map(|k| self.radial(k, r0)).collect()
        }

        /// The driven field, in units of g. Returns the peak.
        #[allow(clippy::too_many_arguments)]
        pub fn field(
            &self,
            f: f64,
            k: f64,
            q: f64,
            x0: f64,
            y0: f64,
            force: f64,
            buf: &mut FieldBuf,
        ) -> f32 {
            let g1 = buf.g + 1;
            let nr1 = self.nr + 1;
            let n1 = self.nmax + 1;
            let dx0 = 2.0 * x0 - 1.0;
            let dy0 = 2.0 * y0 - 1.0;
            let r0 = (dx0 * dx0 + dy0 * dy0).sqrt();
            let c0 = if r0 > 1e-9 { dx0 / r0 } else { 1.0 };
            let s0 = if r0 > 1e-9 { dy0 / r0 } else { 0.0 };

            let mut pre = vec![0.0_f32; n1 * nr1];
            let mut pim = vec![0.0_f32; n1 * nr1];
            let mut live = vec![0_u8; n1];
            for (km, md) in self.modes.iter().enumerate() {
                let w = self.radial(km, r0);
                if w.abs() < 1e-9 {
                    continue;
                }
                let fk = k * md.omega;
                let (hr, hi) = resonance(f, fk, q);
                let (wr, wi) = (w * hr, w * hi);
                let n = md.n;
                live[n] = 1;
                let o = n * nr1;
                let ro = km * nr1;
                for i in 0..nr1 {
                    let rv = self.radial[ro + i];
                    pre[o + i] += wr as f32 * rv;
                    pim[o + i] += wi as f32 * rv;
                }
            }
            let mut top = 0;
            for (n, &l) in live.iter().enumerate() {
                if l == 1 {
                    top = n;
                }
            }

            // (r, cos, sin) at each node, nodes outside the disc take the edge's value
            let mut ri = vec![0_u16; g1 * g1];
            let mut cs = vec![0.0_f32; g1 * g1];
            let mut sn = vec![0.0_f32; g1 * g1];
            for j in 0..g1 {
                for i in 0..g1 {
                    let dx = 2.0 * i as f64 / buf.g as f64 - 1.0;
                    let dy = 2.0 * j as f64 / buf.g as f64 - 1.0;
                    let r = (dx * dx + dy * dy).sqrt();
                    let o = j * g1 + i;
                    ri[o] = ((r * self.nr as f64).round() as usize).min(self.nr) as u16;
                    cs[o] = if r > 0.0 { dx / r } else { 1.0 } as f32;
                    sn[o] = if r > 0.0 { dy / r } else { 0.0 } as f32;
                }
            }

            let mut peak = 0.0_f32;
            for p in 0..g1 * g1 {
                let rr = ri[p] as usize;
                let (mut re, mut im) = (pre[rr] as f64, pim[rr] as f64);
                if top > 0 {
                    let c = cs[p] as f64 * c0 + sn[p] as f64 * s0;
                    let (mut cm, mut cn) = (1.0_f64, c);
                    for (n, &l) in live.iter().enumerate().skip(1).take(top) {
                        if l == 1 {
                            let o = n * nr1 + rr;
                            re += pre[o] as f64 * cn;
                            im += pim[o] as f64 * cn;
                        }
                        let t = 2.0 * c * cn - cm;
                        cm = cn;
                        cn = t;
                    }
                }
                let a = force * (re * re + im * im).sqrt();
                buf.re[p] = force as f32 * re as f32;
                buf.im[p] = force as f32 * im as f32;
                buf.amp[p] = a as f32;
                if a as f32 > peak && rr < self.nr {
                    peak = a as f32;
                }
            }
            peak
        }

        pub fn label(&self, k: usize) -> String {
            let md = &self.modes[k];
            format!("{},{}", md.n, md.s)
        }
    }

    /// A plate: square or circle.
    #[derive(Debug, Clone)]
    pub enum Plate {
        Square(Square),
        Circle(Circle),
    }

    impl Plate {
        pub fn new(shape: &str, edge: &str, nu: f64) -> Plate {
            if shape == "circle" {
                Plate::Circle(Circle::new(edge, nu))
            } else {
                Plate::Square(Square::new(edge))
            }
        }

        pub fn inside(&self, x: f64, y: f64) -> bool {
            match self {
                Plate::Square(s) => s.inside(x, y),
                Plate::Circle(c) => c.inside(x, y),
            }
        }

        pub fn modes(&self) -> &[Mode] {
            match self {
                Plate::Square(s) => &s.modes,
                Plate::Circle(c) => &c.modes,
            }
        }

        pub fn drive(&self, x0: f64, y0: f64) -> Vec<f64> {
            match self {
                Plate::Square(s) => s.drive(x0, y0),
                Plate::Circle(c) => c.drive(x0, y0),
            }
        }

        #[allow(clippy::too_many_arguments)]
        pub fn field(
            &self,
            f: f64,
            k: f64,
            q: f64,
            x0: f64,
            y0: f64,
            force: f64,
            buf: &mut FieldBuf,
        ) -> f32 {
            match self {
                Plate::Square(s) => s.field(f, k, q, x0, y0, force, buf),
                Plate::Circle(c) => c.field(f, k, q, x0, y0, force, buf),
            }
        }

        pub fn label(&self, k: usize) -> String {
            match self {
                Plate::Square(s) => s.label(k),
                Plate::Circle(c) => c.label(k),
            }
        }
    }

    /// A driven field's grid: what `plate.field` fills.
    #[derive(Debug, Clone)]
    pub struct FieldBuf {
        pub g: usize,
        pub re: Vec<f32>,
        pub im: Vec<f32>,
        pub amp: Vec<f32>,
        /// The drive frequency (Hz).
        pub f: f64,
        /// How far the tone throws a grain.
        pub hop: f64,
        /// The peak acceleration on the plate.
        pub peak: f32,
    }

    impl FieldBuf {
        pub fn new(g: usize) -> Self {
            let n = (g + 1) * (g + 1);
            FieldBuf {
                g,
                re: vec![0.0; n],
                im: vec![0.0; n],
                amp: vec![0.0; n],
                f: 0.0,
                hop: 0.0,
                peak: 0.0,
            }
        }
    }

    /// RMS over the plate of the driven acceleration, per unit force.
    pub fn rms(plate: &Plate, drive: &[f64], f: f64, k: f64, q: f64) -> f64 {
        let mut s = 0.0;
        for (i, md) in plate.modes().iter().enumerate() {
            let w = drive[i];
            if w == 0.0 {
                continue;
            }
            let fk = k * md.omega;
            let a = fk * fk - f * f;
            let b = f * fk / q;
            s += w * w * f * f * f * f / (a * a + b * b);
        }
        s.sqrt()
    }

    /// The resonances a drive point excites, lowest first: `(omega, f, strength,
    /// modes)`.
    pub fn resonances(plate: &Plate, drive: &[f64], k: f64) -> Vec<(f64, f64, f64, Vec<usize>)> {
        let mut order: Vec<usize> = plate
            .modes()
            .iter()
            .enumerate()
            .filter(|(_, m)| m.omega > 0.0)
            .map(|(i, _)| i)
            .collect();
        order.sort_by(|&a, &b| {
            plate.modes()[a]
                .omega
                .partial_cmp(&plate.modes()[b].omega)
                .unwrap()
        });
        let mut out: Vec<(f64, f64, f64, Vec<usize>)> = Vec::new();
        for kk in order {
            let omega = plate.modes()[kk].omega;
            match out.last_mut() {
                Some((o, _, strength, modes)) if omega - *o <= 1e-6 * *o => {
                    modes.push(kk);
                    *strength += drive[kk] * drive[kk];
                }
                _ => out.push((omega, k * omega, drive[kk] * drive[kk], vec![kk])),
            }
        }
        for (_, _, strength, _) in out.iter_mut() {
            *strength = strength.sqrt();
        }
        out
    }

    /// The plate's wavelength at f, over 2π, in units of L.
    pub fn reach(f: f64, k: f64) -> f64 {
        1.0 / (2.0 * PI * f / k).sqrt()
    }

    // ---- grains ----

    const DIRS: usize = 1024;

    fn dir_table() -> (Vec<f32>, Vec<f32>) {
        let mut c = vec![0.0_f32; DIRS];
        let mut s = vec![0.0_f32; DIRS];
        for i in 0..DIRS {
            c[i] = (2.0 * PI * i as f64 / DIRS as f64).cos() as f32;
            s[i] = (2.0 * PI * i as f64 / DIRS as f64).sin() as f32;
        }
        (c, s)
    }

    /// The grains on a plate: n positions and the random stream's seed.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Grains {
        pub n: usize,
        pub x: Vec<f32>,
        pub y: Vec<f32>,
        pub seed: u32,
        pub moved: usize,
    }

    pub fn grains(n: usize, seed: u32) -> Grains {
        Grains {
            n,
            x: vec![0.0; n],
            y: vec![0.0; n],
            seed: if seed == 0 { 0x9e37_79b9 } else { seed },
            moved: 0,
        }
    }

    fn rnd(seed: &mut u32) -> u32 {
        let mut s = *seed;
        s ^= s << 13;
        s = s.wrapping_shr(17) ^ s;
        s ^= s << 5;
        *seed = s;
        s
    }

    /// Fresh sand, uniform over the plate.
    pub fn scatter(g: &mut Grains, plate: &Plate) {
        for i in 0..g.n {
            let (mut x, mut y);
            loop {
                x = rnd(&mut g.seed) as f64 / 4294967296.0;
                y = rnd(&mut g.seed) as f64 / 4294967296.0;
                if plate.inside(x, y) {
                    break;
                }
            }
            g.x[i] = x as f32;
            g.y[i] = y as f32;
        }
    }

    /// The peak acceleration at a point (the two parts interpolated between the
    /// grid's nodes, then sized).
    pub fn sample(buf: &FieldBuf, x: f64, y: f64) -> f64 {
        let g = buf.g as f64;
        let g1 = buf.g + 1;
        let (gx, gy) = (x * g, y * g);
        let (mut i, mut j) = (gx as usize, gy as usize);
        if i >= buf.g {
            i = buf.g - 1;
        }
        if j >= buf.g {
            j = buf.g - 1;
        }
        let fx = gx - i as f64;
        let fy = gy - j as f64;
        let o = j * g1 + i;
        let a = buf.re[o] as f64 + fx * (buf.re[o + 1] as f64 - buf.re[o] as f64);
        let b = buf.re[o + g1] as f64 + fx * (buf.re[o + g1 + 1] as f64 - buf.re[o + g1] as f64);
        let c = buf.im[o] as f64 + fx * (buf.im[o + 1] as f64 - buf.im[o] as f64);
        let d = buf.im[o + g1] as f64 + fx * (buf.im[o + g1 + 1] as f64 - buf.im[o + g1] as f64);
        let a = a + fy * (b - a);
        let c = c + fy * (d - c);
        (a * a + c * c).sqrt()
    }

    /// One step: each grain where the acceleration exceeds 1 g hops. Returns
    /// how many moved.
    pub fn step(
        g: &mut Grains,
        buf: &FieldBuf,
        circle: bool,
        hop: f64,
        gref: f64,
        floor: f64,
    ) -> usize {
        let (dcos, dsin) = dir_table();
        let lo = floor;
        let rise = (1.0 - lo) / gref;
        let mut moved = 0;
        for p in 0..g.n {
            let (x, y) = (g.x[p] as f64, g.y[p] as f64);
            let (gx, gy) = (x * buf.g as f64, y * buf.g as f64);
            let (mut i, mut j) = (gx as usize, gy as usize);
            if i >= buf.g {
                i = buf.g - 1;
            }
            if j >= buf.g {
                j = buf.g - 1;
            }
            let fx = gx - i as f64;
            let fy = gy - j as f64;
            let o = j * (buf.g + 1) + i;
            let mut a = buf.re[o] as f64 + fx * (buf.re[o + 1] as f64 - buf.re[o] as f64);
            let b = buf.re[o + buf.g + 1] as f64
                + fx * (buf.re[o + buf.g + 2] as f64 - buf.re[o + buf.g + 1] as f64);
            let mut c = buf.im[o] as f64 + fx * (buf.im[o + 1] as f64 - buf.im[o] as f64);
            let d = buf.im[o + buf.g + 1] as f64
                + fx * (buf.im[o + buf.g + 2] as f64 - buf.im[o + buf.g + 1] as f64);
            a += fy * (b - a);
            c += fy * (d - c);
            a = a * a + c * c;
            if a <= 1.0 {
                continue;
            }
            moved += 1;
            let s = rnd(&mut g.seed);
            a = a.sqrt();
            if a > gref {
                a = gref;
            }
            let d_hop = hop * (lo + rise * a) * (0.5 + ((s >> 10) & 1023) as f64 / 1023.0);
            let di = (s >> 22) as usize;
            let (mut x, mut y) = (x + d_hop * dcos[di] as f64, y + d_hop * dsin[di] as f64);
            if circle {
                let dx = x - 0.5;
                let dy = y - 0.5;
                let r = (dx * dx + dy * dy).sqrt();
                if r > 0.5 {
                    let k = if (1.0 - r) / r < 0.0 {
                        0.0
                    } else {
                        (1.0 - r) / r
                    };
                    x = 0.5 + dx * k;
                    y = 0.5 + dy * k;
                }
            } else {
                if x < 0.0 {
                    x = -x;
                } else if x > 1.0 {
                    x = 2.0 - x;
                }
                if y < 0.0 {
                    y = -y;
                } else if y > 1.0 {
                    y = 2.0 - y;
                }
                if !(0.0..=1.0).contains(&x) {
                    x = 0.5;
                }
                if !(0.0..=1.0).contains(&y) {
                    y = 0.5;
                }
            }
            g.x[p] = x as f32;
            g.y[p] = y as f32;
        }
        g.moved = moved;
        moved
    }

    /// Equal temperament, A4 = 440: the note nearest f and how far off in cents.
    pub fn pitch(f: f64) -> (String, i32) {
        let notes = [
            "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
        ];
        let semis = 12.0 * (f / 440.0).log2();
        let near = semis.round();
        let midi = near + 69.0;
        let idx = ((midi as i32 % 12) + 12) % 12;
        let octave = (midi / 12.0).floor() as i32 - 1;
        (
            format!("{}{}", notes[idx as usize], octave),
            (100.0 * (semis - near)).round() as i32,
        )
    }
}

pub mod sand {
    use super::plate::{self, FieldBuf, Grains, Plate, MODEL};

    pub const SCHEMA: &str = "cymatics/sand/1";
    pub const RATE: f64 = 60.0;

    /// The plate frequency.html opens on: a square of aluminium 320 mm across
    /// and 1 mm thick, free at its edges, driven at its centre.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Defaults {
        pub shape: String,
        pub edge: String,
        pub material: String,
        pub size: f64,
        pub thick: f64,
        pub x: f64,
        pub y: f64,
        pub grains: usize,
        pub seed: u32,
        pub grid: usize,
    }

    impl Default for Defaults {
        fn default() -> Self {
            Defaults {
                shape: "square".to_string(),
                edge: "free".to_string(),
                material: "aluminium".to_string(),
                size: 320.0,
                thick: 1.0,
                x: 0.5,
                y: 0.5,
                grains: 40000,
                seed: 0x9e37_79b9,
                grid: 128,
            }
        }
    }

    fn edge_for(shape: &str, edge: &str) -> &'static str {
        if edge == "clamped" && shape == "circle" {
            return "clamped";
        }
        if edge == "supported" && shape != "circle" {
            return "supported";
        }
        "free"
    }

    /// The plate and grains as one state.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Sand {
        pub shape: String,
        pub edge: String,
        pub material: String,
        pub size: f64,
        pub thick: f64,
        pub x: f64,
        pub y: f64,
        pub grains: Grains,
        pub grid: usize,
        pub owed: f64,
        pub steps: usize,
        pub moved: usize,
    }

    fn settle(s: &mut Sand) {
        if !matches!(
            s.material.as_str(),
            "aluminium" | "brass" | "steel" | "glass"
        ) {
            s.material = "aluminium".to_string();
        }
        s.shape = if s.shape == "circle" {
            "circle".to_string()
        } else {
            "square".to_string()
        };
        s.edge = edge_for(&s.shape, &s.edge).to_string();
        if s.grid == 0 {
            s.grid = 128;
        }
        s.grid = s.grid.clamp(16, 512);
    }

    impl Sand {
        /// A fresh state: a plate and its grains, scattered uniform over it.
        pub fn init(params: &Defaults) -> Self {
            let mut s = Sand {
                shape: params.shape.clone(),
                edge: params.edge.clone(),
                material: params.material.clone(),
                size: params.size,
                thick: params.thick,
                x: params.x,
                y: params.y,
                grains: Grains {
                    n: params.grains,
                    x: vec![0.0; params.grains],
                    y: vec![0.0; params.grains],
                    seed: params.seed,
                    moved: 0,
                },
                grid: params.grid,
                owed: 0.0,
                steps: 0,
                moved: 0,
            };
            settle(&mut s);
            let pl = s.plate();
            plate::scatter(&mut s.grains, &pl);
            s
        }

        /// The plate this state is.
        pub fn plate(&self) -> Plate {
            let mat = plate::material(&self.material);
            Plate::new(&self.shape, &self.edge, mat.nu)
        }

        /// The plate's stiffness K (Hz).
        pub fn stiffness(&self) -> f64 {
            let mat = plate::material(&self.material);
            plate::stiffness(mat, self.size / 1000.0, self.thick / 1000.0)
        }

        /// The plate's peak acceleration field, in g, driven at `f` Hz. With a
        /// `peak`, the field is levelled so its strongest point moves at peak g.
        pub fn field(&self, f: f64, peak: Option<f64>) -> FieldBuf {
            let mut buf = FieldBuf::new(self.grid);
            let pl = self.plate();
            let k = self.stiffness();
            let force = if peak.is_some() { 1.0 } else { MODEL.force };
            let p = pl.field(f, k, MODEL.q, self.x, self.y, force, &mut buf);
            if let Some(peak) = peak {
                let kk = if p > 0.0 { peak / p as f64 } else { 0.0 };
                for i in 0..buf.re.len() {
                    buf.re[i] *= kk as f32;
                    buf.im[i] *= kk as f32;
                    buf.amp[i] *= kk as f32;
                }
                buf.peak = p * kk as f32;
            } else {
                buf.peak = p;
            }
            buf.f = f;
            buf.hop = MODEL.hop * plate::reach(f, k);
            buf
        }

        /// `dt` seconds of sand: whole steps at `RATE`, the leftover carried.
        pub fn step(&mut self, field: &FieldBuf, dt: f64) {
            let want = self.owed + dt.max(0.0) * RATE;
            let n = (want + 1e-6).floor() as usize;
            self.owed = (want - n as f64).max(0.0);
            let circle = self.shape == "circle";
            let hop = field.hop;
            for _ in 0..n {
                let moved = plate::step(
                    &mut self.grains,
                    field,
                    circle,
                    hop,
                    MODEL.gref,
                    MODEL.floor,
                );
                self.moved = moved;
            }
            self.steps += n;
        }

        /// The share of grains lying where the field is under 1 g.
        pub fn at_rest(&self, field: &FieldBuf) -> f64 {
            if self.grains.n == 0 {
                return 1.0;
            }
            let mut c = 0;
            for i in 0..self.grains.n {
                if plate::sample(field, self.grains.x[i] as f64, self.grains.y[i] as f64) <= 1.0 {
                    c += 1;
                }
            }
            c as f64 / self.grains.n as f64
        }
    }
}

pub mod landscape {
    use std::f64::consts::PI;

    /// A decoded cymatics/landscape/1 section: the energy against time and
    /// pitch, its peaks, and the helix.
    #[derive(Debug, Clone)]
    pub struct Landscape {
        pub frames: usize,
        pub hz: f64,
        pub bins: usize,
        pub bpo: f64,
        pub fmin: f64,
        pub db_min: f64,
        pub peaks: usize,
        pub duration: f64,
        pub columns: Vec<u8>,
        pub peaks_cents: Vec<u16>,
        pub peaks_level: Vec<u8>,
        pub helix_level: Vec<u8>,
        pub helix_cents: Vec<u16>,
        pub helix_phase: Vec<u8>,
    }

    impl Landscape {
        /// A level byte as dB under full scale: a section's floor is 0, 0 dB is
        /// 255.
        pub fn db(&self, b: f64) -> f64 {
            self.db_min - self.db_min * b / 255.0
        }

        fn amp(&self, b: u8) -> f64 {
            if b == 0 {
                0.0
            } else {
                10_f64.powf(self.db(b as f64) / 20.0)
            }
        }

        fn hz_of(&self, c: u16) -> f64 {
            if c == 0 {
                0.0
            } else {
                440.0 * 2_f64.powf((c as f64 - 6900.0) / 1200.0)
            }
        }

        fn frame(&self, t: f64) -> usize {
            let k = (t * self.hz).round() as isize;
            k.clamp(0, self.frames as isize - 1) as usize
        }

        /// A bin's frequency (Hz).
        pub fn freq(&self, b: f64) -> f64 {
            self.fmin * 2_f64.powf(b / self.bpo)
        }

        /// A frequency's bin.
        pub fn bin(&self, f: f64) -> f64 {
            self.bpo * (f / self.fmin).ln() / std::f64::consts::LN_2
        }

        /// The landscape at the frame nearest t: bins level bytes, low bin
        /// first.
        pub fn column(&self, t: f64) -> &[u8] {
            let k = self.frame(t);
            &self.columns[k * self.bins..(k + 1) * self.bins]
        }

        /// The landscape at t and f in dB, between frames and between bins.
        pub fn level(&self, t: f64, f: f64) -> f64 {
            let x = (t * self.hz).clamp(0.0, self.frames as f64 - 1.0);
            let k = x.floor() as usize;
            let k1 = (k + 1).min(self.frames - 1);
            let a = x - k as f64;
            let y = self.bin(f).clamp(0.0, self.bins as f64 - 1.0);
            let b = y.floor() as usize;
            let b1 = (b + 1).min(self.bins - 1);
            let c = y - b as f64;
            let p = self.columns[k * self.bins + b] as f64
                + c * (self.columns[k * self.bins + b1] as f64
                    - self.columns[k * self.bins + b] as f64);
            let q = self.columns[k1 * self.bins + b] as f64
                + c * (self.columns[k1 * self.bins + b1] as f64
                    - self.columns[k1 * self.bins + b] as f64);
            self.db(p + a * (q - p))
        }

        /// The band's level at t between f0 and f1: the power of its bins
        /// summed, as dB under full scale.
        pub fn band(&self, t: f64, f0: f64, f1: f64) -> f64 {
            let b0 = (self.bin(f0) + 1e-9).floor().max(0.0) as usize;
            let b1 = (self.bin(f1).ceil() as usize).min(self.bins - 1);
            let mut p = 0.0;
            for b in b0..=b1 {
                let d = self.db(self.columns[self.frame(t) * self.bins + b] as f64);
                p += 10_f64.powf(d / 10.0);
            }
            10.0 * (p + 1e-12).log10()
        }

        /// The strongest peaks at t: `{f, db}` for each held pitch.
        pub fn peaks(&self, t: f64) -> Vec<(f64, f64)> {
            let k = self.frame(t);
            let mut out = Vec::new();
            for i in 0..self.peaks {
                let o = k * self.peaks + i;
                if self.peaks_level[o] != 0 {
                    out.push((
                        self.hz_of(self.peaks_cents[o]),
                        self.db(self.peaks_level[o] as f64),
                    ));
                }
            }
            out
        }

        /// The helix at t: the analytic signal's radius, how fast it turns, and
        /// its angle.
        pub fn helix(&self, t: f64) -> (f64, f64, f64) {
            let x = (t * self.hz).clamp(0.0, self.frames as f64 - 1.0);
            let k0 = x.floor() as usize;
            let k1 = (k0 + 1).min(self.frames - 1);
            let a = x - k0 as f64;
            let r = self.amp(self.helix_level[k0])
                + a * (self.amp(self.helix_level[k1]) - self.amp(self.helix_level[k0]));
            let k = self.frame(t);
            let f = self.hz_of(self.helix_cents[k]);
            let mut phase = 2.0 * PI * self.helix_phase[k] as f64 / 256.0
                + 2.0 * PI * f * (t - k as f64 / self.hz);
            phase -= 2.0 * PI * (phase / (2.0 * PI)).floor();
            let db = if r > 0.0 {
                20.0 * r.ln() / std::f64::consts::LN_10
            } else {
                f64::NEG_INFINITY
            };
            (db, r, phase)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::landscape::Landscape;
    use super::plate::{self, FieldBuf, Plate};
    use super::sand::{self, Sand};

    #[test]
    fn stiffness_matches_the_material() {
        let al = plate::material("aluminium");
        // K = h/L² sqrt(E / 12ρ(1−ν²))
        let want =
            0.001 / (0.32 * 0.32) * (69e9_f64 / (12.0 * 2700.0 * (1.0 - 0.33 * 0.33))).sqrt();
        assert!((plate::stiffness(al, 0.32, 0.001) - want).abs() < 1e-12);
    }

    #[test]
    fn bessel_matches_known_values() {
        let j0 = plate::bessel_j(1, 1.0);
        assert!((j0[0] - 0.7651_9768).abs() < 1e-8, "J0(1)={}", j0[0]);
        assert!((j0[1] - 0.4400_5059).abs() < 1e-8, "J1(1)={}", j0[1]);
        let j00 = plate::bessel_j(3, 0.0);
        assert_eq!(j00[0], 1.0);
        let i0 = plate::bessel_ie(0, 1.0);
        assert!((i0[0] - 0.4657_596).abs() < 1e-8, "e^-1 I0(1)={}", i0[0]);
    }

    #[test]
    fn resonance_peaks_at_its_frequency() {
        let (re, im) = plate::resonance(100.0, 100.0, 150.0);
        assert!(re.abs() < 1e-12);
        assert!((im.abs() - 150.0).abs() < 1e-9, "im={im}");
        // at f = 0 there is no acceleration
        let (re0, im0) = plate::resonance(0.0, 100.0, 150.0);
        assert_eq!(re0, 0.0);
        assert_eq!(im0, 0.0);
    }

    #[test]
    fn square_plate_modes_and_field() {
        let sq = plate::Square::new("free");
        assert_eq!(sq.modes.len(), plate::SQUARE_M * plate::SQUARE_M);
        // first mode (0,0) has omega 0: the rigid body
        assert_eq!(sq.modes[0].omega, 0.0);
        assert_eq!(sq.modes[0].m, 0);
        assert_eq!(sq.modes[0].n, 0);
        // the (1,0) mode
        assert!((sq.modes[1].omega - std::f64::consts::PI / 2.0).abs() < 1e-12);

        // a driven field is deterministic and has a peak
        let mut buf = FieldBuf::new(32);
        let peak = sq.field(200.0, 100.0, 150.0, 0.5, 0.5, 0.02, &mut buf);
        assert!(peak > 0.0);
        assert_eq!(buf.amp.len(), 33 * 33);
        // the centre moves most for a centred drive
        let centre = plate::sample(&buf, 0.5, 0.5);
        assert!(centre > 0.0);
    }

    #[test]
    fn circle_plate_builds_and_has_modes() {
        let c = plate::Circle::new("free", 0.33);
        assert!(!c.modes.is_empty());
        assert!(c.modes[0].rigid);
        assert!(c.inside(0.5, 0.5));
        assert!(!c.inside(0.0, 0.0));
        let mut buf = FieldBuf::new(16);
        let peak = c.field(200.0, 100.0, 150.0, 0.5, 0.5, 0.02, &mut buf);
        assert!(peak > 0.0);
    }

    #[test]
    fn grains_step_is_deterministic() {
        let pl = Plate::Square(plate::Square::new("free"));
        let mut a = plate::grains(100, 42);
        let mut b = plate::grains(100, 42);
        plate::scatter(&mut a, &pl);
        plate::scatter(&mut b, &pl);
        assert_eq!(a.x, b.x);
        assert_eq!(a.y, b.y);

        let mut buf = FieldBuf::new(32);
        pl.field(200.0, 100.0, 150.0, 0.5, 0.5, 0.02, &mut buf);
        let ma = plate::step(&mut a, &buf, false, 0.1, 30.0, 0.2);
        let mb = plate::step(&mut b, &buf, false, 0.1, 30.0, 0.2);
        assert_eq!(ma, mb);
        assert_eq!(a.x, b.x);
    }

    #[test]
    fn pitch_names_the_note() {
        let (name, cents) = plate::pitch(440.0);
        assert_eq!(name, "A4");
        assert_eq!(cents, 0);
        let (name2, cents2) = plate::pitch(466.16);
        assert_eq!(name2, "A♯4");
        assert!(cents2.abs() < 3);
    }

    #[test]
    fn sand_init_field_and_step() {
        let d = sand::Defaults::default();
        let s = Sand::init(&d);
        assert_eq!(s.grains.n, d.grains);
        assert_eq!(s.grains.x.len(), d.grains);
        assert_eq!(s.steps, 0);

        let field = s.field(220.0, None);
        assert!(field.peak > 0.0);
        assert!(field.f > 0.0);

        // deterministic: a clone stepped the same way matches
        let mut a = s.clone();
        let mut b = s.clone();
        a.step(&field, 1.0 / 60.0);
        b.step(&field, 1.0 / 60.0);
        assert_eq!(a.grains.x, b.grains.x);
        assert_eq!(a.steps, 1);

        let rest = s.at_rest(&field);
        assert!((0.0..=1.0).contains(&rest));
    }

    #[test]
    fn sand_field_levelled_to_a_peak() {
        let d = sand::Defaults::default();
        let s = Sand::init(&d);
        let field = s.field(220.0, Some(10.0));
        assert!((field.peak - 10.0).abs() < 1e-3, "peak {}", field.peak);
    }

    #[test]
    fn landscape_reads_level_band_peaks_and_helix() {
        let frames = 4;
        let bins = 3;
        let l = Landscape {
            frames,
            hz: 20.0,
            bins,
            bpo: 12.0,
            fmin: 27.5,
            db_min: -96.0,
            peaks: 2,
            duration: frames as f64 / 20.0,
            columns: (0..frames * bins).map(|i| (i as u8) * 10).collect(),
            peaks_cents: vec![6900, 7000, 6900, 7000, 6900, 7000, 6900, 7000],
            peaks_level: vec![255, 200, 255, 200, 255, 200, 255, 200],
            helix_level: vec![255, 200, 150, 100],
            helix_cents: vec![6900, 7000, 7100, 7200],
            helix_phase: vec![0, 64, 128, 192],
        };

        assert!((l.db(255.0) - 0.0).abs() < 1e-9);
        assert!((l.db(0.0) - (-96.0)).abs() < 1e-9);
        assert!((l.freq(0.0) - 27.5).abs() < 1e-12);
        assert!((l.bin(55.0) - 12.0).abs() < 1e-9);

        // a column is the frame's bins
        assert_eq!(l.column(0.0).len(), bins);
        assert_eq!(l.column(0.0)[0], 0);

        // level is in dB under full scale (below 0)
        let lv = l.level(0.05, 55.0);
        assert!(lv <= 0.0, "level {lv}");
        assert!(lv > -96.0);

        // the band's level is dB under full scale
        let band = l.band(0.05, 27.5, 110.0);
        assert!(band <= 0.0);

        // peaks returns held pitches
        let pk = l.peaks(0.0);
        assert_eq!(pk.len(), 2);

        // the helix has a radius and a phase in [0, 2π)
        let (db, r, phase) = l.helix(0.05);
        assert!(r >= 0.0);
        assert!(db <= 0.0 || db == f64::NEG_INFINITY);
        assert!((0.0..std::f64::consts::TAU).contains(&phase));
    }
}
