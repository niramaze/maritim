//! Flachwasser- und Kanaleffekte.
//!
//! * Lackenby (1963), Trans. RINA 105 – Geschwindigkeitsverlust im Flachwasser (auch ITTC 7.5-04-01-01.2):
//!   ΔV/V∞ = 0,1242·(A_M/h² − 0,05) + 1 − √tanh(g·h/V²)   (gültig A_M/h² ≥ 0,05)
//! * Squat Barrass (Barrass & Derrett, Ship Stability for Masters and Mates; PIANC):
//!   offenes Flachwasser δ_max = C_B·V_k²/100 m,   begrenzter Kanal δ_max = C_B·S₂^0,81·V_k^2,08/20 m,
//!   S₂ = A_s/(A_c − A_s); Ort des Maximums: Bug bei C_B > 0,7, Heck bei C_B < 0,7.
//! * Squat ICORELS (PIANC 1980): S_b = 2,4·∇/L²·Fn_h²/√(1 − Fn_h²) (Bug-Squat), Fn_h = V/√(g·h)
//! * Manövrierbeiwerte im Flachwasser: Vergrösserung der Querkräfte und Zusatzmassen mit T/h.
//!   Hier als Faktor f = 1/(1 − T/h)^0,6 begrenzt auf 4 – qualitativ nach den Messreihen von Kijima (1990)
//!   und Fujino (1968). **Schätzung**, nicht aus einer Formel der Quelle übernommen.
//! * Ufereffekt (Sog zum Ufer, Bugabstoss): Y = ½ρ·L·T·V²·C_Y mit C_Y ≈ 0,04·(B/y_u)² – **Schätzung**
//!   (Grössenordnung nach Norrbin 1974 / Vantorre 2003; für Spiel, nicht für Bemessung).

use crate::konst::{G, KNOTEN};

/// Lackenby: relativer Geschwindigkeitsverlust ΔV/V∞ (0 im Tiefwasser)
pub fn lackenby(am: f64, h: f64, v: f64) -> f64 {
    if !h.is_finite() || v <= 0.0 { return 0.0; }
    let a = (am / (h * h)).max(0.05);
    (0.1242 * (a - 0.05) + 1.0 - (G * h / (v * v)).tanh().sqrt()).max(0.0)
}

/// Widerstandsfaktor im Flachwasser: R_flach(V) ≈ R_tief(V∞) mit V = V∞·(1 − ΔV/V∞) → liefert V∞ für gegebenes V.
pub fn tiefwasser_aequivalent(am: f64, h: f64, v: f64) -> f64 {
    if !h.is_finite() { return v; }
    let mut vi = v;
    for _ in 0..40 { let n = v / (1.0 - lackenby(am, h, vi)).max(0.3); if (n - vi).abs() < 1e-9 { break; } vi = n; }
    vi
}

/// Barrass-Squat in m. v in m/s, cb Blockkoeffizient, s2 Blockage (0 = offenes Flachwasser)
pub fn squat_barrass(cb: f64, v: f64, s2: f64) -> f64 {
    let vk = v / KNOTEN;
    if s2 <= 0.0 { cb * vk * vk / 100.0 } else { cb * s2.powf(0.81) * vk.powf(2.08) / 20.0 }
}

/// Abklingen des Squats: Barrass/ICORELS gelten fuer h/T <= 1,4; darueber auf 0 bei h/T = 4 (quadratisch, Schaetzung)
pub fn squat_gueltigkeit(h: f64, t: f64) -> f64 { let r = h / t; if r <= 1.4 { 1.0 } else { ((4.0 - r) / 2.6).clamp(0.0, 1.0).powi(2) } }

/// Blockage S₂ = A_s/(A_c − A_s) für Rechteckkanal (Breite w, Tiefe h); Schiff: B·T·C_M
pub fn blockage(b: f64, t: f64, cm: f64, kanalbreite: f64, h: f64) -> f64 {
    if !kanalbreite.is_finite() || !h.is_finite() { return 0.0; }
    let as_ = b * t * cm;
    let ac = kanalbreite * h;
    if ac <= as_ { return 10.0; }
    as_ / (ac - as_)
}

/// ICORELS-Bug-Squat in m
pub fn squat_icorels(vol: f64, lpp: f64, v: f64, h: f64) -> f64 {
    if !h.is_finite() { return 0.0; }
    let fnh = (v / (G * h).sqrt()).min(0.95);
    2.4 * vol / (lpp * lpp) * fnh * fnh / (1.0 - fnh * fnh).sqrt()
}

/// Flachwasserfaktor für Querkräfte/Zusatzmassen (Schätzung, siehe Modulkopf)
pub fn querkraft_faktor(t: f64, h: f64) -> f64 {
    if !h.is_finite() { return 1.0; }
    let r = (t / h).clamp(0.0, 0.95);
    (1.0 / (1.0 - r).powf(0.6)).min(4.0)
}

/// Ufereffekt: Querkraft zum Ufer hin (N, positiv = zum Ufer) und Giermoment (Bug vom Ufer weg). Schätzung.
pub fn ufereffekt(rho: f64, l: f64, b: f64, t: f64, v: f64, abstand_ufer: f64) -> (f64, f64) {
    if !abstand_ufer.is_finite() || abstand_ufer <= 0.0 { return (0.0, 0.0); }
    let cy = 0.04 * (b / abstand_ufer).powi(2);
    let y = 0.5 * rho * l * t * v * v * cy;
    (y, 0.1 * y * l)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn barrass_beispiel() {
        // C_B 0,8, 10 kn, offenes Flachwasser: 0,8·100/100 = 0,80 m
        assert!((squat_barrass(0.8, 10.0 * KNOTEN, 0.0) - 0.80).abs() < 1e-9);
        // halbe Geschwindigkeit → ein Viertel
        assert!((squat_barrass(0.8, 5.0 * KNOTEN, 0.0) - 0.20).abs() < 1e-9);
    }
    #[test]
    fn lackenby_tief_null() {
        assert_eq!(lackenby(500.0, f64::INFINITY, 7.0), 0.0);
        // tiefes, aber endliches Wasser: sehr kleiner Verlust
        assert!(lackenby(100.0, 200.0, 5.0) < 0.01);
        // flaches Wasser, h/T ≈ 1,5: deutlicher Verlust
        assert!(lackenby(400.0, 15.0, 7.0) > 0.05);
    }
}
