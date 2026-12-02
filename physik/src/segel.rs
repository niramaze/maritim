//! Segel und Kiel (Tragflügeltheorie).
//!
//! Auftriebsgradient endlicher Flügel (Helmbold): dC_L/dα = 2π·Λ / (2 + √(Λ² + 4))
//! Induzierter Widerstand: C_Di = C_L² / (π·Λ·e), e = 0,85 (Segel) bzw. 0,9 (Kiel)
//! Segel: C_L,max = 1,5 (Gross + Vorsegel am Wind, Grössenordnung Hazen 1980 / ORC-VPP), C_D0 = 0,02 + Mast/Rigg 0,03.
//! Jenseits des Abrisswinkels: C_L fällt auf 0,6·C_L,max, C_D wächst mit sin²α bis 1,3 (flache Platte) – **Schätzung**
//! (Form der Kurven nach Hazen; Zahlen gerundet, kein Normsatz).
//! Krängung verkleinert die wirksame Windgeschwindigkeit in der Segelebene: V_eff = V·cos φ (Kerwin) – Näherung.

use crate::konst::{RHO_LUFT, PI};

pub fn helmbold(ar: f64) -> f64 { 2.0 * PI * ar / (2.0 + (ar * ar + 4.0).sqrt()) }

#[derive(Clone, Copy, Debug)]
pub struct Flügel { pub flaeche: f64, pub ar: f64, pub cl_max: f64, pub cd0: f64, pub e: f64 }

impl Flügel {
    /// (C_L, C_D) bei Anstellwinkel α (rad)
    pub fn beiwerte(&self, alpha: f64) -> (f64, f64) {
        let a = alpha.abs();
        let k = helmbold(self.ar);
        let a_stall = self.cl_max / k;
        let (cl, cd) = if a <= a_stall {
            let cl = k * a;
            (cl, self.cd0 + cl * cl / (PI * self.ar * self.e))
        } else {
            // Abriss: C_L faellt linear auf 0 bei 90 Grad, C_D waechst stetig auf 1,3 (flache Platte) - Schaetzung
            let f = ((a - a_stall) / (PI / 2.0 - a_stall)).clamp(0.0, 1.0);
            let cd_s = self.cd0 + self.cl_max.powi(2) / (PI * self.ar * self.e);
            (self.cl_max * (1.0 - f), cd_s + (1.3 - cd_s) * f)
        };
        (cl * alpha.signum(), cd)
    }
}

/// Segelkräfte im Körperrahmen (x vor, y Stb): Vortrieb X, Querkraft Y.
/// Scheinbarer Wind: Geschwindigkeit v_s und Einfallswinkel γ (rad, 0 = von vorn, > 0 = von Backbord).
/// trimm: Winkel des Segels zur Mittschiffslinie (rad, ≥ 0, Segel auf der Lee-Seite). krängung φ (rad).
pub fn segelkraft(s: &Flügel, v_s: f64, gamma: f64, trimm: f64, kraengung: f64) -> (f64, f64) {
    let v = v_s * kraengung.cos().max(0.0);
    let g = gamma.abs();
    // Anstellwinkel = Windeinfall − Segelwinkel
    let alpha = (g - trimm).max(0.0);
    let (cl, cd) = s.beiwerte(alpha);
    let q = 0.5 * RHO_LUFT * v * v * s.flaeche;
    let (l, d) = (q * cl.abs(), q * cd);
    // Wind kommt aus Richtung γ: Widerstand in Windrichtung (nach achtern/lee), Auftrieb senkrecht dazu (nach vorn/lee)
    let x = l * g.sin() - d * g.cos();
    let y_lee = l * g.cos() + d * g.sin();
    (x, y_lee * gamma.signum())
}

/// Schotstellung mit dem groessten Vortrieb (0..85 Grad): (Schotwinkel, X, Y)
pub fn bester_trimm(s: &Flügel, v_s: f64, gamma: f64, kraengung: f64) -> (f64, f64, f64) {
    (0..=34).map(|i| { let tr = (2.5 * i as f64).to_radians(); let (x, y) = segelkraft(s, v_s, gamma, tr, kraengung); (tr, x, y) })
        .fold((0.0, f64::MIN, 0.0), |m, k| if k.1 > m.1 { k } else { m })
}

/// Kiel/Schwert: Querkraft (N, gegen die Abdrift) und Widerstand bei Abdriftwinkel β (rad) und Fahrt v
pub fn kielkraft(k: &Flügel, rho: f64, v: f64, beta: f64) -> (f64, f64) {
    let (cl, cd) = k.beiwerte(beta);
    let q = 0.5 * rho * v * v * k.flaeche;
    (-q * cl, q * cd)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn helmbold_grenzen() {
        assert!((helmbold(1e6) - 2.0 * PI).abs() < 1e-4, "unendliche Streckung → 2π");
        assert!((helmbold(1e-6) - PI * 1e-6 / 2.0).abs() < 1e-9, "kleine Streckung → πΛ/2");
    }
    #[test]
    fn am_wind_vortrieb() {
        let s = Flügel { flaeche: 100.0, ar: 3.0, cl_max: 1.5, cd0: 0.05, e: 0.85 };
        let (x, y) = segelkraft(&s, 10.0, 35f64.to_radians(), 15f64.to_radians(), 0.0);
        assert!(x > 0.0 && y > x, "Vortrieb positiv, Querkraft grösser: x {x} y {y}");
    }
    #[test]
    fn segel_alle_winkel() {
        let s = Flügel { flaeche: 100.0, ar: 3.5, cl_max: 1.5, cd0: 0.05, e: 0.85 };
        let mut alt = bester_trimm(&s, 10.0, 0.0, 0.0).1;
        for g in 0..=180 { let (_, x, y) = bester_trimm(&s, 10.0, (g as f64).to_radians(), 0.0);
            assert!(x.is_finite() && y.is_finite() && (x - alt).abs() < 900.0, "Sprung bei {g}: {alt} -> {x}"); alt = x;
            if g >= 40 { assert!(x > 0.0, "kein Vortrieb bei {g}"); } if g <= 5 { assert!(x < 0.0, "Vortrieb gegen den Wind bei {g}"); } }
    }
}
