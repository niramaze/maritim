//! Seegang: Spektrum, Wellenfeld, Zusatzwiderstand.
//!
//! * JONSWAP nach DNV-RP-C205 (2021), Abschn. 3.5.5:
//!   S(ω) = A_γ · S_PM(ω) · γ^exp(−(ω−ω_p)²/(2σ²ω_p²)),  A_γ = 1 − 0,287·ln γ,
//!   S_PM(ω) = 5/16 · H_s² · ω_p⁴ · ω⁻⁵ · exp(−5/4·(ω/ω_p)⁻⁴),  σ = 0,07 (ω ≤ ω_p) bzw. 0,09.
//! * Dispersion endlicher Tiefe: ω² = g·k·tanh(k·h) (Newton-Iteration).
//! * Richtungsverteilung cos^(2s)(θ − θ_m), Normierung numerisch.
//! * Zusatzwiderstand im Seegang STAWAVE-1 (ITTC 7.5-04-01-01.1, 2017):
//!   R_AW = 1/16 · ρ · g · H_s² · B · √(B / L_BWL)   (Kopfsee ±45°, geringe Tauch-/Stampfbewegung)
//! Wellenfeld als Überlagerung von N Komponenten mit festem Zufallssamen (deterministisch, reproduzierbar).

use crate::konst::{G, PI};

/// JONSWAP-Spektraldichte S(ω) in m²·s
pub fn jonswap(omega: f64, hs: f64, tp: f64, gamma: f64) -> f64 {
    if omega <= 0.0 { return 0.0; }
    let wp = 2.0 * PI / tp;
    let spm = 5.0 / 16.0 * hs * hs * wp.powi(4) * omega.powi(-5) * (-1.25 * (omega / wp).powi(-4)).exp();
    let sigma = if omega <= wp { 0.07 } else { 0.09 };
    let a_g = 1.0 - 0.287 * gamma.ln();
    a_g * spm * gamma.powf((-(omega - wp).powi(2) / (2.0 * sigma * sigma * wp * wp)).exp())
}

/// Wellenzahl k aus ω und Tiefe h (h = ∞ → Tiefwasser)
pub fn wellenzahl(omega: f64, h: f64) -> f64 {
    let k0 = omega * omega / G;
    if !h.is_finite() || k0 * h > 10.0 { return k0; }
    let mut k = k0 / (k0 * h).sqrt().tanh().max(1e-6);
    for _ in 0..30 {
        let th = (k * h).tanh();
        let f = G * k * th - omega * omega;
        let df = G * th + G * k * h * (1.0 - th * th);
        let dk = f / df;
        k -= dk;
        if dk.abs() < 1e-12 * k { break; }
    }
    k
}

#[derive(Clone, Debug)]
pub struct Komponente { pub a: f64, pub omega: f64, pub k: f64, pub richtung: f64, pub phase: f64 }

/// Wellenfeld (Summe linearer Wellen). Richtung = woher die Wellen laufen? Hier: Laufrichtung (wohin), rad von Nord.
#[derive(Clone, Debug, Default)]
pub struct Wellenfeld { pub komp: Vec<Komponente>, pub hs: f64, pub tp: f64 }

/// Einfacher deterministischer Zufallsgenerator (xorshift64*)
struct Zufall(u64);
impl Zufall { fn next(&mut self) -> f64 { self.0 ^= self.0 >> 12; self.0 ^= self.0 << 25; self.0 ^= self.0 >> 27; (self.0.wrapping_mul(2685821657736338717) >> 11) as f64 / (1u64 << 53) as f64 } }

impl Wellenfeld {
    /// JONSWAP-Seegang mit `n_f` Frequenzen × `n_r` Richtungen, Hauptlaufrichtung `richtung` (rad, Erdrahmen), Spreizung s.
    pub fn jonswap(hs: f64, tp: f64, gamma: f64, richtung: f64, s: f64, tiefe: f64, n_f: usize, n_r: usize, samen: u64) -> Self {
        let mut z = Zufall(samen.max(1));
        let wp = 2.0 * PI / tp;
        let (w0, w1) = (0.4 * wp, 3.0 * wp);
        let dw = (w1 - w0) / n_f as f64;
        // Richtungsgewichte cos^(2s), normiert
        let dirs: Vec<(f64, f64)> = (0..n_r).map(|j| {
            let th = if n_r == 1 { 0.0 } else { -PI / 2.0 + PI * (j as f64 + 0.5) / n_r as f64 };
            (th, th.cos().max(0.0).powf(2.0 * s))
        }).collect();
        let summe: f64 = dirs.iter().map(|d| d.1).sum();
        let mut komp = Vec::with_capacity(n_f * n_r);
        for i in 0..n_f {
            let om = w0 + dw * (i as f64 + z.next());           // zufällig innerhalb des Bandes → keine Periodizität
            let sw = jonswap(om, hs, tp, gamma);
            for &(th, g) in &dirs {
                let energie = sw * dw * g / summe;
                komp.push(Komponente { a: (2.0 * energie).sqrt(), omega: om, k: wellenzahl(om, tiefe), richtung: richtung + th, phase: 2.0 * PI * z.next() });
            }
        }
        Self { komp, hs, tp }
    }
    pub fn regulaer(h: f64, t: f64, richtung: f64, tiefe: f64) -> Self {
        let om = 2.0 * PI / t;
        Self { komp: vec![Komponente { a: h / 2.0, omega: om, k: wellenzahl(om, tiefe), richtung, phase: 0.0 }], hs: h, tp: t }
    }
    /// Wasserspiegelauslenkung η (m) am Ort (Nord, Ost) zur Zeit t
    pub fn hoehe(&self, n: f64, o: f64, t: f64) -> f64 {
        self.komp.iter().map(|c| c.a * (c.k * (n * c.richtung.cos() + o * c.richtung.sin()) - c.omega * t + c.phase).cos()).sum()
    }
    /// Wirksame Auslenkung in Tiefe z (Smith-Effekt: Druckabnahme e^(-k z))
    pub fn hoehe_tief(&self, n: f64, o: f64, t: f64, z: f64) -> f64 {
        self.komp.iter().map(|c| c.a * (-c.k * z).exp() * (c.k * (n * c.richtung.cos() + o * c.richtung.sin()) - c.omega * t + c.phase).cos()).sum()
    }
    /// Orbitalgeschwindigkeit an der Oberfläche (Nord, Ost, hoch) – Tiefwassernäherung
    pub fn orbital(&self, n: f64, o: f64, t: f64) -> (f64, f64, f64) {
        let (mut vn, mut vo, mut vz) = (0.0, 0.0, 0.0);
        for c in &self.komp {
            let ph = c.k * (n * c.richtung.cos() + o * c.richtung.sin()) - c.omega * t + c.phase;
            let u = c.a * c.omega * ph.cos();
            vn += u * c.richtung.cos(); vo += u * c.richtung.sin(); vz += c.a * c.omega * ph.sin();
        }
        (vn, vo, vz)
    }
    /// Signifikante Höhe aus den Komponenten: 4·√m0
    pub fn hs_aus_komponenten(&self) -> f64 { 4.0 * (self.komp.iter().map(|c| c.a * c.a / 2.0).sum::<f64>()).sqrt() }
}

/// Wasseroberflaeche von aussen (z. B. FFT-Ozean des Spiels). Alle Angaben im Erdrahmen (Nord, Ost, m), Auslenkung nach oben
/// positiv, bezogen auf den mittleren Wasserspiegel. Das Schiff fragt je Teilschritt rund 130 Hoehen ab.
/// Die eigene Bug-/Heckwelle des Schiffs darf NICHT enthalten sein (steckt schon in Widerstand und Squat).
pub trait Wasserflaeche {
    /// Auslenkung am tatsaechlichen Ort (bei horizontal verschobenen Kaemmen die Umkehrung schon eingerechnet)
    fn hoehe(&self, n: f64, o: f64, t: f64) -> f64;
    /// Vertikalgeschwindigkeit der Oberflaeche (m/s, nach oben +)
    fn vertikal(&self, n: f64, o: f64, t: f64) -> f64;
    /// Auslenkung mit Druckabnahme in Tiefe z: je Wellenzahl Faktor e^(-k z). Ohne eigene Umsetzung ungefiltert (kurze Wellen zu stark).
    fn hoehe_tief(&self, n: f64, o: f64, t: f64, z: f64) -> f64 { let _ = z; self.hoehe(n, o, t) }
    /// Signifikante Wellenhoehe (m) und Hauptlaufrichtung (wohin, rad von Nord) fuer den Zusatzwiderstand
    fn hs(&self) -> f64;
    fn laufrichtung(&self) -> f64;
}
impl Wasserflaeche for Wellenfeld {
    fn hoehe(&self, n: f64, o: f64, t: f64) -> f64 { Wellenfeld::hoehe(self, n, o, t) }
    fn vertikal(&self, n: f64, o: f64, t: f64) -> f64 { self.orbital(n, o, t).2 }
    fn hoehe_tief(&self, n: f64, o: f64, t: f64, z: f64) -> f64 { Wellenfeld::hoehe_tief(self, n, o, t, z) }
    fn hs(&self) -> f64 { self.hs }
    fn laufrichtung(&self) -> f64 { self.komp.iter().max_by(|a, b| a.a.total_cmp(&b.a)).map(|k| k.richtung).unwrap_or(0.0) }
}

/// STAWAVE-1 Zusatzwiderstand (N). l_bwl: Länge vom Bug bis 95 % der grössten Breite an der Wasserlinie.
pub fn zusatzwiderstand_stawave1(rho: f64, hs: f64, b: f64, l_bwl: f64) -> f64 {
    1.0 / 16.0 * rho * G * hs * hs * b * (b / l_bwl.max(1e-3)).sqrt()
}

/// Begegnungsfrequenz ω_e = ω − ω²·U·cos(μ)/g (μ = 180° Kopfsee)
pub fn begegnung(omega: f64, u: f64, mu: f64) -> f64 { omega - omega * omega * u * mu.cos() / G }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jonswap_ergibt_hs() {
        // ∫S dω muss Hs²/16 ergeben (Normierung A_γ nach DNV ist eine Näherung, Fehler < 2 %)
        let (hs, tp) = (3.0, 9.0);
        let n = 20000; let (w0, w1) = (0.05, 6.0); let dw = (w1 - w0) / n as f64;
        let m0: f64 = (0..n).map(|i| jonswap(w0 + (i as f64 + 0.5) * dw, hs, tp, 3.3) * dw).sum();
        assert!(((4.0 * m0.sqrt()) - hs).abs() / hs < 0.02, "Hs {}", 4.0 * m0.sqrt());
    }
    #[test]
    fn dispersion_flachwasser() {
        // Flachwassergrenze: c = √(g h) für k h ≪ 1
        let h = 2.0; let om = 0.05;
        let k = wellenzahl(om, h);
        assert!(((om / k) - (G * h).sqrt()).abs() < 1e-3);
        // Tiefwasser: k = ω²/g
        assert!((wellenzahl(1.0, f64::INFINITY) - 1.0 / G).abs() < 1e-12);
    }
    #[test]
    fn wellenfeld_hs() {
        let f = Wellenfeld::jonswap(2.5, 8.0, 3.3, 0.0, 2.0, f64::INFINITY, 60, 9, 42);
        assert!((f.hs_aus_komponenten() - 2.5).abs() / 2.5 < 0.05, "{}", f.hs_aus_komponenten());
    }
}
