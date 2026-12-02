//! Windlasten.
//!
//! * Isherwood (1972), "Wind resistance of merchant ships", Trans. RINA 115 – Koeffiziententabellen A, B, C
//!   übernommen aus T. I. Fossen, MSS-Toolbox `isherwood72.m` (MIT-Lizenz, © 2004 Thor I. Fossen).
//! * Blendermann (1994), "Parameter identification of wind loads on ships", J. Wind Eng. 51 – Tabelle nach `blendermann94.m` (MSS, MIT).
//! * Windprofil über See: Potenzgesetz U(z) = U₁₀·(z/10)^α, α = 0,12 (DNV-RP-C205, offene See).
//! * Böen: Ornstein-Uhlenbeck-Prozess, Turbulenzintensität I = 0,1 (offene See) … 0,2 (Hafen), Zeitmass 20 s – **Schätzung**
//!   (Grössenordnung nach DNV-RP-C205 Kap. 2.3; kein normiertes Böenspektrum).
//! Vorzeichen: relativer Windeinfallswinkel γ_r > 0 = Wind von Backbord (Fossen); Kräfte im Körperrahmen (x vor, y Stb).

use crate::konst::RHO_LUFT;

const RHO_A: f64 = 1.224; // wie in den Originaltabellen

// Winkel 0..180 in 10°-Schritten
const ISH_A: [[f64; 7]; 19] = [
    [2.152, -5.00, 0.243, -0.164, 0.0, 0.0, 0.0], [1.714, -3.33, 0.145, -0.121, 0.0, 0.0, 0.0], [1.818, -3.97, 0.211, -0.143, 0.0, 0.0, 0.033],
    [1.965, -4.81, 0.243, -0.154, 0.0, 0.0, 0.041], [2.333, -5.99, 0.247, -0.190, 0.0, 0.0, 0.042], [1.726, -6.54, 0.189, -0.173, 0.348, 0.0, 0.048],
    [0.913, -4.68, 0.0, -0.104, 0.482, 0.0, 0.052], [0.457, -2.88, 0.0, -0.068, 0.346, 0.0, 0.043], [0.341, -0.91, 0.0, -0.031, 0.0, 0.0, 0.032],
    [0.355, 0.0, 0.0, 0.0, -0.247, 0.0, 0.018], [0.601, 0.0, 0.0, 0.0, -0.372, 0.0, -0.020], [0.651, 1.29, 0.0, 0.0, -0.582, 0.0, -0.031],
    [0.564, 2.54, 0.0, 0.0, -0.748, 0.0, -0.024], [-0.142, 3.58, 0.0, 0.047, -0.700, 0.0, -0.028], [-0.677, 3.64, 0.0, 0.069, -0.529, 0.0, -0.032],
    [-0.723, 3.14, 0.0, 0.064, -0.475, 0.0, -0.032], [-2.148, 2.56, 0.0, 0.081, 0.0, 1.27, -0.027], [-2.707, 3.97, -0.175, 0.126, 0.0, 1.81, 0.0],
    [-2.529, 3.76, -0.174, 0.128, 0.0, 1.55, 0.0],
];
const ISH_B: [[f64; 7]; 19] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], [0.096, 0.22, 0.0, 0.0, 0.0, 0.0, 0.0], [0.176, 0.71, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.225, 1.38, 0.0, 0.023, 0.0, -0.29, 0.0], [0.329, 1.82, 0.0, 0.043, 0.0, -0.59, 0.0], [1.164, 1.26, 0.121, 0.0, -0.242, -0.95, 0.0],
    [1.163, 0.96, 0.101, 0.0, -0.177, -0.88, 0.0], [0.916, 0.53, 0.069, 0.0, 0.0, -0.65, 0.0], [0.844, 0.55, 0.082, 0.0, 0.0, -0.54, 0.0],
    [0.889, 0.0, 0.138, 0.0, 0.0, -0.66, 0.0], [0.799, 0.0, 0.155, 0.0, 0.0, -0.55, 0.0], [0.797, 0.0, 0.151, 0.0, 0.0, -0.55, 0.0],
    [0.996, 0.0, 0.184, 0.0, -0.212, -0.66, 0.34], [1.014, 0.0, 0.191, 0.0, -0.280, -0.69, 0.44], [0.784, 0.0, 0.166, 0.0, -0.209, -0.53, 0.38],
    [0.536, 0.0, 0.176, -0.029, -0.163, 0.0, 0.27], [0.251, 0.0, 0.106, -0.022, 0.0, 0.0, 0.0], [0.125, 0.0, 0.046, -0.012, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
];
const ISH_C: [[f64; 6]; 19] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0], [0.0596, 0.061, 0.0, 0.0, 0.0, -0.074], [0.1106, 0.204, 0.0, 0.0, 0.0, -0.170],
    [0.2258, 0.245, 0.0, 0.0, 0.0, -0.380], [0.2017, 0.457, 0.0, 0.0067, 0.0, -0.472], [0.1759, 0.573, 0.0, 0.0118, 0.0, -0.523],
    [0.1925, 0.480, 0.0, 0.0115, 0.0, -0.546], [0.2133, 0.315, 0.0, 0.0081, 0.0, -0.526], [0.1827, 0.254, 0.0, 0.0053, 0.0, -0.443],
    [0.2627, 0.0, 0.0, 0.0, 0.0, -0.508], [0.2102, 0.0, -0.0195, 0.0, 0.0335, -0.492], [0.1567, 0.0, -0.0258, 0.0, 0.0497, -0.457],
    [0.0801, 0.0, -0.0311, 0.0, 0.0740, -0.396], [-0.0189, 0.0, -0.0488, 0.0101, 0.1128, -0.420], [0.0256, 0.0, -0.0422, 0.0100, 0.0889, -0.463],
    [0.0552, 0.0, -0.0381, 0.0109, 0.0689, -0.476], [0.0881, 0.0, -0.0306, 0.0091, 0.0366, -0.415], [0.0851, 0.0, -0.0122, 0.0025, 0.0, -0.220],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
];

fn interp<const N: usize>(tab: &[[f64; N]; 19], gamma_grad: f64) -> [f64; N] {
    let g = gamma_grad.clamp(0.0, 180.0) / 10.0;
    let i = (g.floor() as usize).min(17);
    let f = g - i as f64;
    let mut r = [0.0; N];
    for k in 0..N { r[k] = tab[i][k] * (1.0 - f) + tab[i + 1][k] * f; }
    r
}

/// Isherwood-Schiffsdaten
#[derive(Clone, Copy, Debug)]
pub struct IsherwoodSchiff {
    pub loa: f64, pub b: f64,
    /// seitliche Windangriffsfläche (Rumpf + Aufbauten über Wasser) m²
    pub a_l: f64,
    /// Stirnfläche m²
    pub a_f: f64,
    /// seitliche Fläche der Aufbauten m²
    pub a_ss: f64,
    /// Umfang der Seitenprojektion ohne Wasserlinie und schlanke Teile m
    pub s: f64,
    /// Abstand Bug → Flächenschwerpunkt der Seitenprojektion m
    pub c: f64,
    /// Anzahl Mast-/Ladepfostengruppen
    pub m: f64,
}

/// Isherwood: (X, Y, N) im Körperrahmen. gamma_r: relativer Windwinkel (rad, 0 = von vorn, > 0 = von Backbord), v_r: rel. Windgeschw.
pub fn isherwood(s: &IsherwoodSchiff, gamma_r: f64, v_r: f64) -> (f64, f64, f64) {
    let gd = gamma_r.to_degrees().abs() % 360.0;
    let seite = gamma_r.signum() * (180.0 - gd).signum();
    let gd = gd.min(360.0 - gd);
    let a = interp(&ISH_A, gd); let b = interp(&ISH_B, gd); let c = interp(&ISH_C, gd);
    let (l, bb) = (s.loa, s.b);
    let r1 = 2.0 * s.a_l / (l * l); let r2 = 2.0 * s.a_f / (bb * bb); let r3 = l / bb; let r4 = s.s / l; let r5 = s.c / l;
    let cx = -(a[0] + a[1] * r1 + a[2] * r2 + a[3] * r3 + a[4] * r4 + a[5] * r5 + a[6] * s.m);
    let cy = b[0] + b[1] * r1 + b[2] * r2 + b[3] * r3 + b[4] * r4 + b[5] * r5 + b[6] * s.a_ss / s.a_l;
    let cn = c[0] + c[1] * r1 + c[2] * r2 + c[3] * r3 + c[4] * r4 + c[5] * r5;
    let q = 0.5 * RHO_A * v_r * v_r;
    // Vorzeichen nach MSS: tauY, tauN mit wind_side; Wind von Bb (γ>0) drückt nach Stb (+y)
    (q * cx * s.a_f, q * cy * s.a_l * seite, q * cn * s.a_l * l * seite)
}

/// Blendermann-Schiffstyp (Tabelle nach Fossen/MSS): (C_Dt, C_DlAF Bug, C_DlAF Heck, δ, κ)
pub const BLENDERMANN: [(&str, f64, f64, f64, f64, f64); 17] = [
    ("Autotransporter", 0.95, 0.55, 0.60, 0.80, 1.2), ("Frachter beladen", 0.85, 0.65, 0.55, 0.40, 1.7),
    ("Frachter mit Decksladung", 0.85, 0.55, 0.50, 0.40, 1.4), ("Containerschiff beladen", 0.90, 0.55, 0.55, 0.40, 1.4),
    ("Zerstörer", 0.85, 0.60, 0.65, 0.65, 1.1), ("Taucherunterstützung", 0.90, 0.60, 0.80, 0.55, 1.7),
    ("Bohrschiff", 1.00, 0.85, 0.925, 0.10, 1.7), ("Fähre", 0.90, 0.45, 0.50, 0.80, 1.1), ("Fischereifahrzeug", 0.95, 0.70, 0.70, 0.40, 1.1),
    ("LNG-Tanker", 0.70, 0.60, 0.65, 0.50, 1.1), ("Versorger", 0.90, 0.55, 0.80, 0.55, 1.2), ("Passagierschiff", 0.90, 0.40, 0.40, 0.80, 1.2),
    ("Forschungsschiff", 0.85, 0.55, 0.65, 0.60, 1.4), ("Schnellboot", 0.90, 0.55, 0.60, 0.60, 1.1), ("Tanker beladen", 0.70, 0.90, 0.55, 0.40, 3.1),
    ("Tanker in Ballast", 0.70, 0.75, 0.55, 0.40, 2.2), ("Tender", 0.85, 0.55, 0.55, 0.65, 1.1),
];

/// Blendermann: (X, Y, K, N). typ = Index in BLENDERMANN, s_h Höhe des Seitenflächenschwerpunkts über WL,
/// s_l Längsabstand des Schwerpunkts vor Hauptspant.
pub fn blendermann(typ: usize, gamma_r: f64, v_r: f64, a_f: f64, a_l: f64, s_h: f64, s_l: f64, loa: f64) -> (f64, f64, f64, f64) {
    let (_, cdt, bug, heck, delta, kappa) = BLENDERMANN[typ.min(16)];
    let hm = a_l / loa;
    let cdl_af = if gamma_r.abs() <= std::f64::consts::FRAC_PI_2 { bug } else { heck };
    let cdl = cdl_af * a_f / a_l;
    let den = 1.0 - 0.5 * delta * (1.0 - cdl / cdt) * (2.0 * gamma_r).sin().powi(2);
    let cx = -cdl_af * gamma_r.cos() / den;
    let cy = cdt * gamma_r.sin() / den;
    let ck = kappa * (s_h / hm) * cy;
    let cn = (s_l / loa - 0.18 * (gamma_r.abs() - std::f64::consts::FRAC_PI_2)) * cy;
    let q = 0.5 * RHO_A * v_r * v_r;
    (q * cx * a_f, q * cy * a_l, q * ck * a_l * hm, q * cn * a_l * loa)
}

/// Windgeschwindigkeit in Höhe z aus U10 (Potenzgesetz, α = 0,12)
pub fn profil(u10: f64, z: f64) -> f64 { u10 * (z.max(0.5) / 10.0).powf(0.12) }

/// Böen: Ornstein-Uhlenbeck-Schritt. zustand = aktuelle Abweichung (m/s); rauschen = Normalverteilte Zahl
pub fn boe_schritt(zustand: f64, u_mittel: f64, intensitaet: f64, zeitmass: f64, dt: f64, rauschen: f64) -> f64 {
    let sigma = intensitaet * u_mittel;
    let a = (-dt / zeitmass).exp();
    zustand * a + sigma * (1.0 - a * a).sqrt() * rauschen
}

/// Beaufort → mittlere Windgeschwindigkeit in 10 m Höhe (m/s), Mitte der WMO-Bereiche
pub fn beaufort(bft: u8) -> f64 {
    [0.0, 0.9, 2.4, 4.4, 6.7, 9.3, 12.3, 15.5, 18.9, 22.6, 26.4, 30.5, 34.0][bft.min(12) as usize]
}

#[allow(dead_code)]
const _RHO: f64 = RHO_LUFT;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isherwood_vorzeichen() {
        let s = IsherwoodSchiff { loa: 100.0, b: 16.0, a_l: 900.0, a_f: 220.0, a_ss: 300.0, s: 230.0, c: 48.0, m: 2.0 };
        let (x0, y0, _) = isherwood(&s, 0.0, 20.0);
        assert!(x0 < 0.0 && y0.abs() < 1e-9, "Gegenwind bremst");
        let (_, y90, _) = isherwood(&s, std::f64::consts::FRAC_PI_2, 20.0);
        assert!(y90 > 0.0, "Wind von Bb drückt nach Stb");
        let (_, ym, _) = isherwood(&s, -std::f64::consts::FRAC_PI_2, 20.0);
        assert!((ym + y90).abs() < 1e-6, "symmetrisch");
        let (x180, _, _) = isherwood(&s, std::f64::consts::PI, 20.0);
        assert!(x180 > 0.0, "Rückenwind schiebt");
    }
}
