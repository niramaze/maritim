//! FFT-Ozean nach Tessendorf (2001) mit JONSWAP-Spektrum.
//!
//! Drei Kaskaden (Kachelgroessen 400 m, 67 m, 13 m) mit je 128 x 128 Wellenkomponenten decken
//! Wellenlaengen von ~100 m bis 0,2 m ab. Jede Komponente laeuft mit ihrer echten Tiefwasser-
//! Frequenz omega = sqrt(g k) - die Frequenzen sind nicht aufeinander abgestimmt, das Wasser
//! wiederholt sich daher zeitlich nie (keine sichtbare Schleife). Die drei Kachelgroessen sind
//! keine Vielfachen voneinander, raeumliche Wiederholung faellt deshalb ebenfalls nicht auf.
//!
//! Pro Bild werden je Kaskade 5 komplexe 2D-IFFTs gerechnet (je zwei reelle Felder gepackt):
//! Hoehe + Vertikalgeschwindigkeit, Verschiebung x/z ("choppy waves"), Steigungen x/z,
//! Ableitungen der Verschiebung (fuer Normalen und Schaum ueber die Jacobi-Determinante).
//! Grafik (Shader) und Physik (Boot) lesen exakt dieselben Felder.

use std::f32::consts::{PI, TAU};

pub const N: usize = 128;
pub const CASCADES: usize = 3;
/// Kachelgroessen in Metern (bewusst krumme Verhaeltnisse gegen sichtbare Wiederholung)
pub const SIZES: [f32; CASCADES] = [397.0, 67.3, 13.1];
/// Wie stark die Wellenkaemme seitlich zusammengeschoben werden (spitze Kaemme, flache Taeler)
pub const CHOP: f32 = 0.85;
const G: f32 = 9.81;
/// Windwirklaenge (Fetch) Ostsee/Kieler Bucht
const FETCH: f32 = 50_000.0;

#[derive(Clone, Copy, Default)]
pub(crate) struct C {
    pub re: f32,
    pub im: f32,
}

impl C {
    #[inline]
    pub fn new(re: f32, im: f32) -> Self {
        Self { re, im }
    }
    #[inline]
    pub fn mul(self, o: C) -> C {
        C::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
    #[inline]
    pub fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
    #[inline]
    pub fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
    #[inline]
    pub fn conj(self) -> C {
        C::new(self.re, -self.im)
    }
    #[inline]
    pub fn scale(self, s: f32) -> C {
        C::new(self.re * s, self.im * s)
    }
    /// Multiplikation mit i
    #[inline]
    pub fn i(self) -> C {
        C::new(-self.im, self.re)
    }
}

/// Radix-2-FFT (inverse Richtung, ohne Normierung: f(x) = Summe F(k) e^{+ikx}).
pub(crate) struct Fft {
    rev: Vec<usize>,
    tw: Vec<C>,
}

impl Fft {
    pub fn new(n: usize) -> Self {
        let bits = n.trailing_zeros();
        let rev = (0..n).map(|i| i.reverse_bits() >> (usize::BITS - bits)).collect();
        let tw = (0..n / 2)
            .map(|k| {
                let a = TAU * k as f32 / n as f32;
                C::new(a.cos(), a.sin())
            })
            .collect();
        Self { rev, tw }
    }

    pub fn run(&self, d: &mut [C]) {
        let n = d.len();
        for i in 0..n {
            let j = self.rev[i];
            if i < j {
                d.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..len / 2 {
                    let w = self.tw[k * step];
                    let a = d[start + k];
                    let b = d[start + k + len / 2].mul(w);
                    d[start + k] = a.add(b);
                    d[start + k + len / 2] = a.sub(b);
                }
            }
            len <<= 1;
        }
    }

    fn run_2d(&self, d: &mut [C], col: &mut [C]) {
        for row in d.chunks_exact_mut(N) {
            self.run(row);
        }
        for x in 0..N {
            for y in 0..N {
                col[y] = d[y * N + x];
            }
            self.run(col);
            for y in 0..N {
                d[y * N + x] = col[y];
            }
        }
    }
}

/// Eine Kaskade: Anfangsspektrum und die aktuell berechneten Felder.
pub struct Cascade {
    pub size: f32,
    /// mittlere Wellenzahl (nach Leistung gewichtet) dieser Kaskade
    pub k_mean: f32,
    h0: Vec<C>,
    h0m_conj: Vec<C>,
    kvec: Vec<(f32, f32, f32, f32)>, // kx, kz, |k|, omega
    /// (Verschiebung x, Hoehe, Verschiebung z, Schaum) je Texel
    pub disp: Vec<[f32; 4]>,
    /// (Steigung x, Steigung z, dDx/dx, dDz/dz) je Texel
    pub deriv: Vec<[f32; 4]>,
    /// Vertikalgeschwindigkeit der Oberflaeche je Texel
    pub vel: Vec<f32>,
    bufs: [Vec<C>; 5],
}

impl Cascade {
    fn new(size: f32) -> Self {
        Self {
            size,
            k_mean: 0.0,
            h0: vec![C::default(); N * N],
            h0m_conj: vec![C::default(); N * N],
            kvec: vec![(0.0, 0.0, 0.0, 0.0); N * N],
            disp: vec![[0.0; 4]; N * N],
            deriv: vec![[0.0; 4]; N * N],
            vel: vec![0.0; N * N],
            bufs: std::array::from_fn(|_| vec![C::default(); N * N]),
        }
    }

    /// Felder zum Zeitpunkt t berechnen; Schaum klingt mit `foam_decay` ab (0..1 je Bild).
    fn compute(&mut self, t: f32, fft: &Fft, foam_decay: f32, foam_bias: f32) {
        let [b_hv, b_d, b_s, b_dd, b_dxz] = &mut self.bufs;
        for i in 0..N * N {
            let (kx, kz, k, w) = self.kvec[i];
            let (s, c) = (w * t).sin_cos();
            let e = C::new(c, s);
            let h = self.h0[i].mul(e).add(self.h0m_conj[i].mul(e.conj()));
            // dh/dt = i w (h0 e^{iwt} - conj(h0(-k)) e^{-iwt})
            let ht = self.h0[i].mul(e).sub(self.h0m_conj[i].mul(e.conj())).i().scale(w);
            let inv_k = if k > 1e-6 { 1.0 / k } else { 0.0 };
            // gepackt: A + iB mit A, B hermitesch -> Realteil = a, Imaginaerteil = b
            b_hv[i] = h.add(ht.i());
            let dx = h.i().scale(-kx * inv_k);
            let dz = h.i().scale(-kz * inv_k);
            b_d[i] = dx.add(dz.i());
            let sx = h.i().scale(kx);
            let sz = h.i().scale(kz);
            b_s[i] = sx.add(sz.i());
            let dxx = h.scale(kx * kx * inv_k);
            let dzz = h.scale(kz * kz * inv_k);
            b_dd[i] = dxx.add(dzz.i());
            b_dxz[i] = h.scale(kx * kz * inv_k);
        }
        let mut col = vec![C::default(); N];
        for b in [&mut *b_hv, &mut *b_d, &mut *b_s, &mut *b_dd, &mut *b_dxz] {
            fft.run_2d(b, &mut col);
        }
        for i in 0..N * N {
            let dx = b_d[i].re * CHOP;
            let dz = b_d[i].im * CHOP;
            let jxx = 1.0 + CHOP * b_dd[i].re;
            let jzz = 1.0 + CHOP * b_dd[i].im;
            let jxz = CHOP * b_dxz[i].re;
            let jac = jxx * jzz - jxz * jxz;
            // Schaum, wo sich die Oberflaeche zusammenschiebt (Kamm bricht): J klein
            let new_foam = ((foam_bias - jac) * 2.5).clamp(0.0, 1.0);
            let foam = (self.disp[i][3] * foam_decay).max(new_foam);
            self.disp[i] = [dx, b_hv[i].re, dz, foam];
            self.deriv[i] = [b_s[i].re, b_s[i].im, CHOP * b_dd[i].re, CHOP * b_dd[i].im];
            self.vel[i] = b_hv[i].im;
        }
    }

    #[inline]
    fn texel(&self, x: f32, z: f32) -> (usize, usize, usize, usize, f32, f32) {
        let u = x / self.size * N as f32;
        let v = z / self.size * N as f32;
        let (fu, fv) = (u.floor(), v.floor());
        let (tx, tz) = (u - fu, v - fv);
        let x0 = (fu as i64).rem_euclid(N as i64) as usize;
        let z0 = (fv as i64).rem_euclid(N as i64) as usize;
        (x0, z0, (x0 + 1) % N, (z0 + 1) % N, tx, tz)
    }

    /// Bilinear gefilterter Wert (wie die GPU-Textur mit Wiederholung).
    fn sample4(&self, field: &[[f32; 4]], x: f32, z: f32) -> [f32; 4] {
        let (x0, z0, x1, z1, tx, tz) = self.texel(x, z);
        let a = field[z0 * N + x0];
        let b = field[z0 * N + x1];
        let c = field[z1 * N + x0];
        let d = field[z1 * N + x1];
        std::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * tx;
            let bot = c[k] + (d[k] - c[k]) * tx;
            top + (bot - top) * tz
        })
    }

    fn sample_vel(&self, x: f32, z: f32) -> f32 {
        let (x0, z0, x1, z1, tx, tz) = self.texel(x, z);
        let f = &self.vel;
        let top = f[z0 * N + x0] + (f[z0 * N + x1] - f[z0 * N + x0]) * tx;
        let bot = f[z1 * N + x0] + (f[z1 * N + x1] - f[z1 * N + x0]) * tx;
        top + (bot - top) * tz
    }
}

/// JONSWAP-Spektrum S(omega) ohne Vorfaktor (wird spaeter auf die Wellenhoehe normiert).
fn jonswap(w: f32, wp: f32) -> f32 {
    if w <= 0.0 {
        return 0.0;
    }
    let sigma = if w <= wp { 0.07 } else { 0.09 };
    let r = (-((w - wp) * (w - wp)) / (2.0 * sigma * sigma * wp * wp)).exp();
    w.powi(-5) * (-1.25 * (wp / w).powi(4)).exp() * 3.3f32.powf(r)
}

/// Richtungsverteilung cos^(2s)(theta/2), normiert (Integral ueber theta = 1).
fn spreading(theta: f32, w: f32, wp: f32) -> f32 {
    let ratio = w / wp;
    let s = if ratio <= 1.0 { 6.97 * ratio.powi(5) } else { 9.77 * ratio.powf(-2.5) };
    let s = s.clamp(1.0, 18.0);
    // Normierung numerisch (s variiert, Gamma-Funktion vermeiden)
    let mut norm = 0.0;
    const M: usize = 64;
    for i in 0..M {
        let th = -PI + TAU * (i as f32 + 0.5) / M as f32;
        norm += (th * 0.5).cos().abs().powf(2.0 * s);
    }
    norm *= TAU / M as f32;
    (theta * 0.5).cos().abs().powf(2.0 * s) / norm
}

/// Einfacher, reproduzierbarer Zufall (Box-Muller aus Hash).
fn gauss(i: u32, seed: u32) -> (f32, f32) {
    let h = |x: u32| {
        let mut v = x.wrapping_mul(0x9E37_79B9) ^ seed.wrapping_mul(0x85EB_CA6B);
        v ^= v >> 16;
        v = v.wrapping_mul(0x7FEB_352D);
        v ^= v >> 15;
        v = v.wrapping_mul(0x846C_A68B);
        v ^= v >> 16;
        (v as f32 + 1.0) / (u32::MAX as f32 + 2.0)
    };
    let u1 = h(i * 2);
    let u2 = h(i * 2 + 1);
    let r = (-2.0 * u1.ln()).sqrt();
    (r * (TAU * u2).cos(), r * (TAU * u2).sin())
}

pub struct OceanFft {
    pub cascades: Vec<Cascade>,
    fft: Fft,
    pub hs: f32,
}

impl OceanFft {
    pub fn new() -> Self {
        Self { cascades: SIZES.iter().map(|&s| Cascade::new(s)).collect(), fft: Fft::new(N), hs: 0.0 }
    }

    /// Spektrum fuer signifikante Wellenhoehe `hs` (m) und Laufrichtung `to_dir` (Bogenmass,
    /// 0 = nach Norden = -z, im Uhrzeigersinn) neu aufsetzen.
    pub fn setup(&mut self, hs: f32, to_dir: f32) {
        self.hs = hs;
        let dir = (to_dir.sin(), -to_dir.cos());
        // Peakfrequenz aus JONSWAP mit begrenzter Windwirklaenge: Hs = 0,0016 U sqrt(F/g)
        let u = (hs / (0.0016 * (FETCH / G).sqrt())).max(1.5);
        let wp = 22.0 * (G * G / (u * FETCH)).powf(1.0 / 3.0);
        // Bandgrenzen: jede Kaskade uebernimmt Wellen bis zu ihrer Groesse/4 der naechsten
        let mut bounds = [0.0f32; CASCADES + 1];
        for c in 1..CASCADES {
            bounds[c] = TAU / SIZES[c] * 4.0;
        }
        bounds[CASCADES] = f32::MAX;
        let mut variance = 0.0f64;
        let mut spectra: Vec<Vec<f32>> = Vec::new();
        for (ci, cas) in self.cascades.iter_mut().enumerate() {
            let dk = TAU / cas.size;
            let mut p = vec![0.0f32; N * N];
            for m in 0..N {
                for n in 0..N {
                    let i = m * N + n;
                    let nn = if n < N / 2 { n as f32 } else { n as f32 - N as f32 };
                    let mm = if m < N / 2 { m as f32 } else { m as f32 - N as f32 };
                    let (kx, kz) = (nn * dk, mm * dk);
                    let k = (kx * kx + kz * kz).sqrt();
                    let w = (G * k).sqrt();
                    cas.kvec[i] = (kx, kz, k, w);
                    if k < bounds[ci] || k >= bounds[ci + 1] || k < 1e-6 || n == N / 2 || m == N / 2 {
                        continue;
                    }
                    // Winkel zur Windrichtung
                    let cosang = ((kx * dir.0 + kz * dir.1) / k).clamp(-1.0, 1.0);
                    let theta = cosang.acos();
                    // S(kx,kz) = S(w) D(theta) dw/dk / k ; dw/dk = g / (2 w)
                    let s = jonswap(w, wp) * spreading(theta, w, wp) * (G / (2.0 * w)) / k;
                    // sehr kurze Wellen (< 5 cm) ausblenden
                    let s = s * (-(k * 0.02).powi(2)).exp();
                    p[i] = s * dk * dk;
                    variance += p[i] as f64;
                }
            }
            let (sk, sp) = p.iter().zip(&cas.kvec).fold((0.0, 0.0), |(a, b), (p, k)| (a + p * k.2, b + p));
            cas.k_mean = if sp > 0.0 { sk / sp } else { 0.0 };
            spectra.push(p);
        }
        // auf Hs = 4 sigma normieren (Varianz = Summe der Leistungen)
        let target = (hs / 4.0).powi(2) as f64;
        let scale = if variance > 0.0 { (target / variance) as f32 } else { 0.0 };
        for (ci, cas) in self.cascades.iter_mut().enumerate() {
            let p = &spectra[ci];
            for i in 0..N * N {
                let (r, im) = gauss(i as u32, 1000 + ci as u32 * 7919);
                // E|h0|^2 = 2 amp^2 = P/2; mit dem Gegenstueck -k zusammen P je Komponente
                let amp = (p[i] * scale * 0.25).sqrt();
                cas.h0[i] = C::new(r * amp, im * amp);
            }
            for m in 0..N {
                for n in 0..N {
                    let mi = (N - m) % N;
                    let ni = (N - n) % N;
                    cas.h0m_conj[m * N + n] = cas.h0[mi * N + ni].conj();
                }
            }
        }
    }

    /// Alle Kaskaden fuer Zeitpunkt t rechnen (parallel).
    pub fn compute(&mut self, t: f32, dt: f32) {
        let fft = &self.fft;
        let decay = (-dt / 3.0).exp();
        // Nachlaufender Schaum (bleibt ein paar Sekunden liegen); Schwellen aus der gemessenen
        // Jacobi-Verteilung (Test jacobi_verteilung): ab Seegang 3 einzelne, bei 6 viele Kronen
        let bias = if self.hs < 0.6 { 0.0 } else { 0.66 + 0.02 * self.hs };
        std::thread::scope(|sc| {
            for cas in self.cascades.iter_mut() {
                sc.spawn(move || cas.compute(t, fft, decay, bias));
            }
        });
    }

    /// Verschiebung (x, Hoehe, z) am unverschobenen Punkt (Summe aller Kaskaden).
    fn displacement(&self, x: f32, z: f32) -> [f32; 3] {
        let mut d = [0.0; 3];
        for c in &self.cascades {
            let s = c.sample4(&c.disp, x, z);
            d[0] += s[0];
            d[1] += s[1];
            d[2] += s[2];
        }
        d
    }

    /// Ausgangspunkt, dessen verschobene Lage bei (x, z) landet (Fixpunkt-Iteration).
    fn source_point(&self, x: f32, z: f32) -> (f32, f32) {
        let (mut px, mut pz) = (x, z);
        for _ in 0..4 {
            let d = self.displacement(px, pz);
            px = x - d[0];
            pz = z - d[2];
        }
        (px, pz)
    }

    /// Wasserhoehe an der Weltposition (x, z) - exakt wie im Shader.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        if self.hs <= 0.0 {
            return 0.0;
        }
        let (px, pz) = self.source_point(x, z);
        self.displacement(px, pz)[1]
    }

    /// Hoehe mit Druckabnahme e^(-k z) je Kaskade (mittlere Wellenzahl).
    pub fn height_deep(&self, x: f32, z: f32, depth: f32) -> f32 {
        if self.hs <= 0.0 {
            return 0.0;
        }
        let (px, pz) = self.source_point(x, z);
        self.cascades.iter().map(|c| c.sample4(&c.disp, px, pz)[1] * (-c.k_mean * depth.max(0.0)).exp()).sum()
    }

    /// Hoehe und Steigung (dh/dx, dh/dz) an (x, z).
    pub fn height_and_gradient(&self, x: f32, z: f32) -> (f32, f32, f32) {
        if self.hs <= 0.0 {
            return (0.0, 0.0, 0.0);
        }
        let (px, pz) = self.source_point(x, z);
        let (mut h, mut sx, mut sz, mut jx, mut jz) = (0.0, 0.0, 0.0, 1.0, 1.0);
        for c in &self.cascades {
            h += c.sample4(&c.disp, px, pz)[1];
            let d = c.sample4(&c.deriv, px, pz);
            sx += d[0];
            sz += d[1];
            jx += d[2];
            jz += d[3];
        }
        (h, sx / jx.max(0.2), sz / jz.max(0.2))
    }

    pub fn vertical_velocity(&self, x: f32, z: f32) -> f32 {
        if self.hs <= 0.0 {
            return 0.0;
        }
        let (px, pz) = self.source_point(x, z);
        self.cascades.iter().map(|c| c.sample_vel(px, pz)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wellenhoehe_stimmt() {
        // Hs = 4 * Standardabweichung der Hoehe ueber viele Punkte
        let mut o = OceanFft::new();
        o.setup(1.9, 0.0);
        o.compute(10.0, 0.016);
        let mut sum = 0.0f64;
        let mut n = 0.0f64;
        for c in &o.cascades {
            for d in &c.disp {
                sum += (d[1] as f64).powi(2);
                n += 1.0;
            }
        }
        // Kaskaden addieren sich: Varianz je Kaskade summieren
        let var = sum / (n / CASCADES as f64) ;
        let hs = 4.0 * var.sqrt();
        assert!((hs - 1.9).abs() < 0.5, "Hs {hs}");
    }

    #[test]
    fn keine_zeitliche_schleife() {
        // Zwei weit auseinanderliegende Zeitpunkte duerfen sich nicht gleichen
        let mut o = OceanFft::new();
        o.setup(0.9, 1.0);
        o.compute(5.0, 0.016);
        let a = o.height(10.0, 20.0);
        o.compute(65.0, 0.016);
        let b = o.height(10.0, 20.0);
        o.compute(125.0, 0.016);
        let c = o.height(10.0, 20.0);
        assert!((a - b).abs() > 1e-3 || (b - c).abs() > 1e-3);
    }
}

#[cfg(test)]
mod messung {
    use super::*;
    #[test]
    #[ignore]
    fn jacobi_verteilung() {
        for hs in [0.3f32, 0.9, 1.9, 3.2, 5.0] {
            let mut o = OceanFft::new();
            o.setup(hs, 0.0);
            o.compute(30.0, 0.016);
            let mut js: Vec<f32> = Vec::new();
            // Gesamt-Jacobi an Stichproben (alle Kaskaden addiert)
            for i in 0..4000 {
                let x = (i as f32 * 7.31) % 397.0;
                let z = (i as f32 * 3.17) % 397.0;
                let (mut jxx, mut jzz) = (1.0, 1.0);
                for c in &o.cascades {
                    let d = c.sample4(&c.deriv, x, z);
                    jxx += d[2];
                    jzz += d[3];
                }
                js.push(jxx * jzz);
            }
            js.sort_by(|a, b| a.total_cmp(b));
            println!("Hs {hs}: J min {:.2} 1% {:.2} 5% {:.2} 50% {:.2}", js[0], js[40], js[200], js[2000]);
        }
    }
}
