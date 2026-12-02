//! Propeller: Wageningen B-Serie und Vierquadranten-Erweiterung.
//!
//! K_T, K_Q nach Oosterveld & van Oossanen (1975), ISP 22, Re = 2·10⁶; Koeffizienten aus
//! github.com/lazgomez007/wageningen-bseries (MIT laut README), alle 86 Terme maschinell mit der Quelldatei verglichen (2.12.2026).
//! Gültig: Z = 2–7, A_E/A_0 = 0,30–1,05, P/D = 0,5–1,4, J ≥ 0 bis K_T = 0.
//!
//! Rückwärtsfahrt / Rückwärtsdrehen (2.–4. Quadrant) ist in der B-Serie nicht enthalten. Hier:
//! gespiegelte Schraube mit 0,65·T und 0,75·Q – **Schätzung** auf Grundlage der üblichen
//! Angabe "Rückwärtsschub 60–70 % des Vorwärtsschubs" (z. B. Carlton, Marine Propellers and Propulsion, Kap. 6).
//! Für eine genaue Vierquadranten-Rechnung wären die Fourier-Reihen der Wageningen-Vierquadrantenmessungen nötig.

const KT: [(f64, i32, i32, i32, i32); 39] = [
    (0.00880496, 0, 0, 0, 0), (-0.204554, 1, 0, 0, 0), (0.166351, 0, 1, 0, 0), (0.158114, 0, 2, 0, 0), (-0.147581, 2, 0, 1, 0),
    (-0.481497, 1, 1, 1, 0), (0.415437, 0, 2, 1, 0), (0.0144043, 0, 0, 0, 1), (-0.0530054, 2, 0, 0, 1), (0.0143481, 0, 1, 0, 1),
    (0.0606826, 1, 1, 0, 1), (-0.0125894, 0, 0, 1, 1), (0.0109689, 1, 0, 1, 1), (-0.133698, 0, 3, 0, 0), (0.00638407, 0, 6, 0, 0),
    (-0.00132718, 2, 6, 0, 0), (0.168496, 3, 0, 1, 0), (-0.0507214, 0, 0, 2, 0), (0.0854559, 2, 0, 2, 0), (-0.0504475, 3, 0, 2, 0),
    (0.010465, 1, 6, 2, 0), (-0.00648272, 2, 6, 2, 0), (-0.00841728, 0, 3, 0, 1), (0.0168424, 1, 3, 0, 1), (-0.00102296, 3, 3, 0, 1),
    (-0.0317791, 0, 3, 1, 1), (0.018604, 1, 0, 2, 1), (-0.00410798, 0, 2, 2, 1), (-0.000606848, 0, 0, 0, 2), (-0.0049819, 1, 0, 0, 2),
    (0.0025983, 2, 0, 0, 2), (-0.000560528, 3, 0, 0, 2), (-0.00163652, 1, 2, 0, 2), (-0.000328787, 1, 6, 0, 2), (0.000116502, 2, 6, 0, 2),
    (0.000690904, 0, 0, 1, 2), (0.00421749, 0, 3, 1, 2), (0.0000565229, 3, 6, 1, 2), (-0.00146564, 0, 3, 2, 2),
];
const KQ: [(f64, i32, i32, i32, i32); 47] = [
    (0.00379368, 0, 0, 0, 0), (0.00886523, 2, 0, 0, 0), (-0.032241, 1, 1, 0, 0), (0.00344778, 0, 2, 0, 0), (-0.0408811, 0, 1, 1, 0),
    (-0.108009, 1, 1, 1, 0), (-0.0885381, 2, 1, 1, 0), (0.188561, 0, 2, 1, 0), (-0.00370871, 1, 0, 0, 1), (0.00513696, 0, 1, 0, 1),
    (0.0209449, 1, 1, 0, 1), (0.00474319, 2, 1, 0, 1), (-0.00723408, 2, 0, 1, 1), (0.00438388, 1, 1, 1, 1), (-0.0269403, 0, 2, 1, 1),
    (0.0558082, 3, 0, 1, 0), (0.0161886, 0, 3, 1, 0), (0.00318086, 1, 3, 1, 0), (0.015896, 0, 0, 2, 0), (0.0471729, 1, 0, 2, 0),
    (0.0196283, 3, 0, 2, 0), (-0.0502782, 0, 1, 2, 0), (-0.030055, 3, 1, 2, 0), (0.0417122, 2, 2, 2, 0), (-0.0397722, 0, 3, 2, 0),
    (-0.00350024, 0, 6, 2, 0), (-0.0106854, 3, 0, 0, 1), (0.00110903, 3, 3, 0, 1), (-0.000313912, 0, 6, 0, 1), (0.0035985, 3, 0, 1, 1),
    (-0.00142121, 0, 6, 1, 1), (-0.00383637, 1, 0, 2, 1), (0.0126803, 0, 2, 2, 1), (-0.00318278, 2, 3, 2, 1), (0.00334268, 0, 6, 2, 1),
    (-0.00183491, 1, 1, 0, 2), (0.000112451, 3, 2, 0, 2), (-0.0000297228, 3, 6, 0, 2), (0.000269551, 1, 0, 1, 2), (0.00083265, 2, 0, 1, 2),
    (0.00155334, 0, 2, 1, 2), (0.000302683, 0, 6, 1, 2), (-0.0001843, 0, 0, 2, 2), (-0.000425399, 0, 3, 2, 2), (0.0000869243, 3, 3, 2, 2),
    (-0.0004659, 0, 6, 2, 2), (0.0000554194, 1, 6, 2, 2),
];

fn poly(tab: &[(f64, i32, i32, i32, i32)], j: f64, pd: f64, ae: f64, z: f64) -> f64 {
    tab.iter().map(|&(c, s, t, u, v)| c * j.powi(s) * pd.powi(t) * ae.powi(u) * z.powi(v)).sum()
}

#[derive(Clone, Copy, Debug)]
pub struct Propeller { pub d: f64, pub p_d: f64, pub ae_a0: f64, pub z: f64 }

impl Propeller {
    pub fn kt(&self, j: f64) -> f64 { poly(&KT, j, self.p_d, self.ae_a0, self.z) }
    pub fn kq(&self, j: f64) -> f64 { poly(&KQ, j, self.p_d, self.ae_a0, self.z) }
    pub fn eta0(&self, j: f64) -> f64 { j * self.kt(j) / (2.0 * std::f64::consts::PI * self.kq(j)) }
    /// Vorschub, bei dem K_T = 0 wird
    pub fn j_null(&self) -> f64 { let (mut a, mut b) = (0.0, 2.5); for _ in 0..30 { let m = 0.5 * (a + b); if self.kt(m) > 0.0 { a = m } else { b = m } } 0.5 * (a + b) }

    /// Schub T (N) und Moment Q (Nm) fuer Drehzahl n (1/s, Vorzeichen = Drehrichtung) und Zustroemung v_a (m/s, + von vorn).
    /// Die Polynome gelten nur fuer 0 <= J <= J(K_T=0). Darueber (windmuehlend) lineare Fortsetzung, begrenzt auf den
    /// Widerstand des stehenden Propellers, 1/2 rho v^2 * A0 * A_E/A_0 * 0,6 (Schaetzung). Ohne diese Grenze erzeugen die
    /// J^3-Terme bei kleiner Drehzahl beliebig grossen falschen Schub.
    pub fn kraefte(&self, rho: f64, n: f64, v_a: f64) -> (f64, f64) {
        let d = self.d;
        let grenze = 0.5 * rho * v_a * v_a * std::f64::consts::PI * d * d / 4.0 * self.ae_a0 * 0.6;
        if n.abs() < 1e-6 { return (-grenze * v_a.signum(), 0.0); }
        if n < 0.0 {
            // Rueckwaertsdrehen: gespiegelte Schraube mit 65 % Schub, 75 % Moment (Schaetzung, siehe Modulkopf)
            let (th, q) = self.kraefte(rho, -n, -v_a);
            let th = -0.65 * th;
            return (if v_a > 0.0 { th.min(-grenze) } else { th }, -0.75 * q);
        }
        let j = v_a / (n * d);
        let q0 = rho * n * n * d.powi(4);
        if j < 0.0 {
            let dk = (self.kt(0.05) - self.kt(0.0)) / 0.05; let dq = (self.kq(0.05) - self.kq(0.0)) / 0.05;
            return (q0 * (self.kt(0.0) + dk * j), q0 * d * (self.kq(0.0) + dq * j));
        }
        let jn = self.j_null();
        if j <= jn { return (q0 * self.kt(j), q0 * d * self.kq(j)); }
        let dk = ((self.kt(jn) - self.kt(jn - 0.05)) / 0.05).min(-0.1); let dq = ((self.kq(jn) - self.kq(jn - 0.05)) / 0.05).min(-0.01);
        ((q0 * dk * (j - jn)).max(-grenze), (q0 * d * (self.kq(jn) + dq * (j - jn))).max(-0.1 * grenze * d))
    }

    /// Auslegung: Steigung (P/D 0,5..1,4) und Drehzahl so, dass bei Zustroemung v_a die Leistung p (W) aufgenommen wird und der Schub maximal ist
    pub fn auslegen(d: f64, ae_a0: f64, z: f64, rho: f64, p: f64, v_a: f64) -> (Self, f64) {
        let mut best = (f64::MIN, Propeller { d, p_d: 1.0, ae_a0, z }, 1.0);
        for i in 0..=18 {
            let pr = Propeller { d, p_d: 0.5 + 0.05 * i as f64, ae_a0, z };
            let (mut lo, mut hi) = (0.02f64, 120.0f64);
            for _ in 0..50 { let n = (lo * hi).sqrt(); let (_, q) = pr.kraefte(rho, n, v_a); if 2.0 * std::f64::consts::PI * n * q > p { hi = n } else { lo = n } }
            let n = (lo * hi).sqrt();
            let th = pr.kraefte(rho, n, v_a).0;
            if th > best.0 { best = (th, pr, n); }
        }
        (best.1, best.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn b4_70_kennwerte() {
        // B4-70, P/D = 1,0: bekannte Grössenordnung K_T(0) ≈ 0,45, K_Q(0) ≈ 0,06–0,07, η0,max ≈ 0,66–0,70 bei J ≈ 0,8
        let p = Propeller { d: 5.0, p_d: 1.0, ae_a0: 0.70, z: 4.0 };
        assert!((p.kt(0.0) - 0.45).abs() < 0.04, "KT0 {}", p.kt(0.0));
        assert!(p.kq(0.0) > 0.055 && p.kq(0.0) < 0.075, "KQ0 {}", p.kq(0.0));
        let j0 = p.j_null();
        let emax = (1..120).map(|i| i as f64 * 0.01).filter(|&j| j < j0 * 0.98).map(|j| p.eta0(j)).fold(0.0f64, f64::max);
        assert!(emax > 0.62 && emax < 0.74, "η0max {emax}");
        assert!(j0 > 0.95 && j0 < 1.2, "J0 {j0}");
    }
    #[test]
    fn holtrop_beispiel_konsistenz() {
        // Holtrop & Mennen 1982: Z = 4, A_E/A_0 = 0,7393, η0 = 0,6461 mit K_T = 0,18802, K_Q = 0,033275 → J = 0,7184.
        // Es muss ein P/D im Seriengebiet geben, das bei J = 0,7184 diese Werte (±4 %, wegen Re-Korrektur) liefert.
        let j = 0.6461 * 2.0 * std::f64::consts::PI * 0.033275 / 0.18802;
        let mut best = (f64::MAX, 0.0);
        for i in 50..=140 { let pd = i as f64 / 100.0; let p = Propeller { d: 8.0, p_d: pd, ae_a0: 0.7393, z: 4.0 };
            let f = (p.kt(j) - 0.18802).abs(); if f < best.0 { best = (f, pd); } }
        let p = Propeller { d: 8.0, p_d: best.1, ae_a0: 0.7393, z: 4.0 };
        assert!((p.kq(j) - 0.033275).abs() / 0.033275 < 0.04, "KQ {} bei P/D {}", p.kq(j), best.1);
    }
    #[test]
    fn vier_quadranten_vorzeichen() {
        let p = Propeller { d: 3.4, p_d: 0.9, ae_a0: 0.55, z: 4.0 };
        // Fahrt voraus, Maschine zurueck oder fast stehend: immer bremsend
        for n in [-2.0, -0.5, -0.01, 0.0, 0.001, 0.05, 0.3] { assert!(p.kraefte(1025.0, n, 6.0).0 <= 0.0, "n {n}: {}", p.kraefte(1025.0, n, 6.0).0); }
        assert!(p.kraefte(1025.0, 2.0, 0.0).0 > 0.0 && p.kraefte(1025.0, -2.0, 0.0).0 < 0.0);
        // stetig am Uebergang J(K_T = 0)
        let n = 2.0; let va = p.j_null() * n * p.d;
        let (a, b) = (p.kraefte(1025.0, n, va * 0.999), p.kraefte(1025.0, n, va * 1.001));
        assert!((a.0 - b.0).abs() < 2000.0 && (a.1 - b.1).abs() < 2000.0, "{a:?} {b:?}");
    }
}
