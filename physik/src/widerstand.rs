//! Glattwasserwiderstand.
//!
//! * ITTC-1957: C_F = 0,075 / (log₁₀Re − 2)²
//! * Holtrop & Mennen (1982), "An approximate power prediction method", ISP 29 – vollständig, am veröffentlichten
//!   Zahlenbeispiel (S. 170) geprüft (siehe Test `holtrop_zahlenbeispiel_1982`).
//! * Holtrop (1984), "A statistical re-analysis of resistance and propulsion data", ISP 31 – Formfaktor (c14) und
//!   Wellenwiderstand für hohe Froude-Zahlen (R_W-B für Fn > 0,55, Interpolation 0,40–0,55).
//! * Savitsky (1964), "Hydrodynamic design of planing hulls", Marine Technology 1 – Gleitboote.

use crate::konst::{G, PI};

/// Reibungsbeiwert ITTC-1957
pub fn cf_ittc57(re: f64) -> f64 { 0.075 / (re.log10() - 2.0).powi(2) }

/// Eingaben nach Holtrop & Mennen. Längen in m, Flächen m², Volumen m³, lcb in % von L vor ½L (vorwärts positiv).
#[derive(Clone, Debug)]
pub struct HoltropEingabe {
    pub l: f64, pub b: f64, pub tf: f64, pub ta: f64, pub vol: f64, pub lcb: f64,
    pub abt: f64, pub hb: f64, pub cm: f64, pub cwp: f64, pub at: f64,
    pub s_app: f64, pub k2_app: f64, pub c_stern: f64,
    /// benetzte Fläche, falls bekannt (sonst Holtrop-Formel)
    pub s: Option<f64>,
    pub rho: f64, pub nu: f64,
}

#[derive(Clone, Debug, Default)]
pub struct HoltropErgebnis {
    pub fn_: f64, pub cp: f64, pub cb: f64, pub lr: f64, pub c12: f64, pub c13: f64, pub k1: f64, pub s: f64,
    pub cf: f64, pub rf: f64, pub rapp: f64, pub ie: f64, pub c7: f64, pub c1: f64, pub c3: f64, pub c2: f64, pub c5: f64,
    pub m1: f64, pub m2: f64, pub c15: f64, pub lambda: f64, pub rw: f64, pub pb: f64, pub fni: f64, pub rb: f64,
    pub fnt: f64, pub rtr: f64, pub c4: f64, pub ca: f64, pub ra: f64, pub rtotal: f64,
}

/// Holtrop & Mennen 1982 (Formfaktor 1982, Wellenwiderstand 1982)
pub fn holtrop_1982(e: &HoltropEingabe, v: f64) -> HoltropErgebnis {
    let mut r = HoltropErgebnis::default();
    let t = 0.5 * (e.tf + e.ta);
    let (l, b) = (e.l, e.b);
    r.fn_ = v / (G * l).sqrt();
    r.cb = e.vol / (l * b * t);
    r.cp = r.cb / e.cm;
    let cp = r.cp;
    r.lr = l * (1.0 - cp + 0.06 * cp * e.lcb / (4.0 * cp - 1.0));
    let tl = t / l;
    r.c12 = if tl > 0.05 { tl.powf(0.2228446) } else if tl > 0.02 { 48.20 * (tl - 0.02).powf(2.078) + 0.479948 } else { 0.479948 };
    r.c13 = 1.0 + 0.003 * e.c_stern;
    r.k1 = r.c13 * (0.93 + r.c12 * (b / r.lr).powf(0.92497) * (0.95 - cp).powf(-0.521448) * (1.0 - cp + 0.0225 * e.lcb).powf(0.6906));
    r.s = e.s.unwrap_or_else(|| l * (2.0 * t + b) * e.cm.sqrt() * (0.453 + 0.4425 * r.cb - 0.2862 * e.cm - 0.003467 * b / t + 0.3696 * e.cwp) + 2.38 * e.abt / r.cb);
    r.cf = cf_ittc57(v * l / e.nu);
    let q = 0.5 * e.rho * v * v;
    r.rf = q * r.s * r.cf;
    r.rapp = q * e.s_app * e.k2_app * r.cf;
    // Wellenwiderstand
    r.ie = 1.0 + 89.0 * (-(l / b).powf(0.80856) * (1.0 - e.cwp).powf(0.30484) * (1.0 - cp - 0.0225 * e.lcb).powf(0.6367)
        * (r.lr / b).powf(0.34574) * (100.0 * e.vol / l.powi(3)).powf(0.16302)).exp();
    let bl = b / l;
    r.c7 = if bl < 0.11 { 0.229577 * bl.powf(0.33333) } else if bl < 0.25 { bl } else { 0.5 - 0.0625 * l / b };
    r.c1 = 2223105.0 * r.c7.powf(3.78613) * (t / b).powf(1.07961) * (90.0 - r.ie).powf(-1.37565);
    r.c3 = if e.abt > 0.0 { 0.56 * e.abt.powf(1.5) / (b * t * (0.31 * e.abt.sqrt() + e.tf - e.hb)) } else { 0.0 };
    r.c2 = (-1.89 * r.c3.sqrt()).exp();
    r.c5 = 1.0 - 0.8 * e.at / (b * t * e.cm);
    r.lambda = if l / b < 12.0 { 1.446 * cp - 0.03 * l / b } else { 1.446 * cp - 0.36 };
    let c16 = if cp < 0.8 { 8.07981 * cp - 13.8673 * cp * cp + 6.984388 * cp.powi(3) } else { 1.73014 - 0.7067 * cp };
    r.m1 = 0.0140407 * l / t - 1.75254 * e.vol.cbrt() / l - 4.79323 * b / l - c16;
    let l3v = l.powi(3) / e.vol;
    r.c15 = if l3v < 512.0 { -1.69385 } else if l3v > 1727.0 { 0.0 } else { -1.69385 + (l / e.vol.cbrt() - 8.0) / 2.36 };
    r.m2 = r.c15 * cp * cp * (-0.1 * r.fn_.powi(-2)).exp();
    let d = -0.9;
    r.rw = r.c1 * r.c2 * r.c5 * e.vol * e.rho * G * (r.m1 * r.fn_.powf(d) + r.m2 * (r.lambda * r.fn_.powi(-2)).cos()).exp();
    // Wulst
    if e.abt > 0.0 {
        r.pb = 0.56 * e.abt.sqrt() / (e.tf - 1.5 * e.hb);
        r.fni = v / (G * (e.tf - e.hb - 0.25 * e.abt.sqrt()) + 0.15 * v * v).sqrt();
        r.rb = 0.11 * (-3.0 * r.pb.powi(-2)).exp() * r.fni.powi(3) * e.abt.powf(1.5) * e.rho * G / (1.0 + r.fni * r.fni);
    }
    // Spiegel
    if e.at > 0.0 {
        r.fnt = v / (2.0 * G * e.at / (b + b * e.cwp)).sqrt();
        let c6 = if r.fnt < 5.0 { 0.2 * (1.0 - 0.2 * r.fnt) } else { 0.0 };
        r.rtr = q * e.at * c6;
    }
    // Modell-Schiff-Korrelation
    r.c4 = if e.tf / l <= 0.04 { e.tf / l } else { 0.04 };
    r.ca = 0.006 * (l + 100.0).powf(-0.16) - 0.00205 + 0.003 * (l / 7.5).sqrt() * r.cb.powi(4) * r.c2 * (0.04 - r.c4);
    r.ra = q * r.s * r.ca;
    r.rtotal = r.rf * r.k1 + r.rapp + r.rw + r.rb + r.rtr + r.ra;
    r
}

/// Holtrop 1984: Formfaktor mit c14 und Wellenwiderstand R_W-A (Fn ≤ 0,40) / R_W-B (Fn ≥ 0,55) mit Interpolation.
pub fn holtrop_1984(e: &HoltropEingabe, v: f64) -> HoltropErgebnis {
    let mut r = holtrop_1982(e, v);
    let t = 0.5 * (e.tf + e.ta);
    let (l, b, cp) = (e.l, e.b, r.cp);
    let c14 = 1.0 + 0.011 * e.c_stern;
    r.k1 = 0.93 + 0.487118 * c14 * (b / l).powf(1.06806) * (t / l).powf(0.46106) * (l / r.lr).powf(0.121563)
        * (l.powi(3) / e.vol).powf(0.36486) * (1.0 - cp).powf(-0.604247);
    let rw_a = |fnr: f64| {
        let m4 = r.c15 * 0.4 * (-0.034 * fnr.powf(-3.29)).exp();
        r.c1 * r.c2 * r.c5 * e.vol * e.rho * G * (r.m1 * fnr.powf(-0.9) + m4 * (r.lambda * fnr.powi(-2)).cos()).exp()
    };
    let rw_b = |fnr: f64| {
        let c17 = 6919.3 * e.cm.powf(-1.3346) * (e.vol / l.powi(3)).powf(2.00977) * (l / b - 2.0).powf(1.40692);
        let m3 = -7.2035 * (b / l).powf(0.326869) * (t / b).powf(0.605375);
        let m4 = r.c15 * 0.4 * (-0.034 * fnr.powf(-3.29)).exp();
        c17 * r.c2 * r.c5 * e.vol * e.rho * G * (m3 * fnr.powf(-0.9) + m4 * (r.lambda * fnr.powi(-2)).cos()).exp()
    };
    let fnr = r.fn_;
    r.rw = if fnr <= 0.40 { rw_a(fnr) } else if fnr >= 0.55 { rw_b(fnr) } else {
        let a = rw_a(0.40); let bb = rw_b(0.55);
        a + (10.0 * fnr - 4.0) * (bb - a) / 1.5
    };
    r.rtotal = r.rf * r.k1 + r.rapp + r.rw + r.rb + r.rtr + r.ra;
    r
}

/// Propulsionsfaktoren nach Holtrop & Mennen 1982 (Einschrauber, konventionelles Heck): (w, t, η_R)
pub fn propulsion_einschrauber(e: &HoltropEingabe, r: &HoltropErgebnis, d: f64, ae_a0: f64) -> (f64, f64, f64) {
    let t = 0.5 * (e.tf + e.ta);
    let (l, b) = (e.l, e.b);
    let bta = b / e.ta;
    let c8 = if bta < 5.0 { b * r.s / (l * d * e.ta) } else { r.s * (7.0 * bta - 25.0) / (l * d * (bta - 3.0)) };
    let c9 = if c8 < 28.0 { c8 } else { 32.0 - 16.0 / (c8 - 24.0) };
    let tad = e.ta / d;
    let c11 = if tad < 2.0 { tad } else { 0.0833333 * tad.powi(3) + 1.33333 };
    let cv = r.k1 * r.cf + r.ca;
    let cp1 = 1.45 * r.cp - 0.315 - 0.0225 * e.lcb;
    let w = c9 * cv * l / e.ta * (0.0661875 + 1.21756 * c11 * cv / (1.0 - cp1))
        + 0.24558 * (b / (l * (1.0 - cp1))).sqrt() - 0.09726 / (0.95 - r.cp) + 0.11434 / (0.95 - r.cb)
        + 0.75 * e.c_stern * cv + 0.002 * e.c_stern;
    let c10 = if l / b > 5.2 { b / l } else { 0.25 - 0.003328402 / (b / l - 0.134615385) };
    let tt = 0.001979 * l / (b - b * cp1) + 1.0585 * c10 - 0.00524 - 0.1418 * d * d / (b * t) + 0.0015 * e.c_stern;
    let eta_r = 0.9922 - 0.05908 * ae_a0 + 0.07424 * (r.cp - 0.0225 * e.lcb);
    (w, tt, eta_r)
}

/// Zweischrauber nach Holtrop & Mennen 1982: (w, t, η_R)
pub fn propulsion_zweischrauber(e: &HoltropEingabe, r: &HoltropErgebnis, d: f64, p_d: f64) -> (f64, f64, f64) {
    let t = 0.5 * (e.tf + e.ta);
    let cv = r.k1 * r.cf + r.ca;
    let w = 0.3095 * r.cb + 10.0 * cv * r.cb - 0.23 * d / (e.b * t).sqrt();
    let tt = 0.325 * r.cb - 0.1885 * d / (e.b * t).sqrt();
    let eta_r = 0.9737 + 0.111 * (r.cp - 0.0225 * e.lcb) - 0.06325 * p_d;
    (w, tt, eta_r)
}

// ----------------------------------------------------------------------------------------------
/// Savitsky (1964) für prismatische Gleitrümpfe. Rückgabe: (Widerstand N, Trimm τ in Grad, mittlere benetzte Länge/Breite λ)
/// Eingaben: Masse kg, v m/s, Knickspantbreite b m, Aufkimmung β Grad, LCG ab Spiegel m, ν, ρ
/// Annahme: Schubvektor durch G (Momentengleichgewicht nur aus Auftrieb), Reibungszuschlag ΔC_F = 0,0004.
pub fn savitsky(masse: f64, v: f64, b: f64, beta: f64, lcg: f64, rho: f64, nu: f64) -> Option<(f64, f64, f64)> {
    let delta = masse * G;
    let cv = v / (G * b).sqrt();
    if cv < 1.0 { return None; }                       // gilt nur in Gleitfahrt
    let cl_beta = delta / (0.5 * rho * v * v * b * b);
    // C_Lβ = C_L0 − 0,0065·β·C_L0^0,6  → C_L0 iterativ
    let mut cl0 = cl_beta;
    for _ in 0..50 { cl0 = cl_beta + 0.0065 * beta * cl0.powf(0.6); }
    // zu Trimm τ: λ aus C_L0 = τ^1,1 (0,012 λ^0,5 + 0,0055 λ^2,5 / Cv²), dann Druckpunkt l_p/b = λ (0,75 − 1/(5,21 Cv²/λ² + 2,39))
    let lambda_zu = |tau: f64| {
        let (mut lo, mut hi) = (0.01f64, 60.0f64);
        for _ in 0..80 { let m = 0.5 * (lo + hi); let c = tau.powf(1.1) * (0.012 * m.sqrt() + 0.0055 * m.powf(2.5) / (cv * cv)); if c > cl0 { hi = m } else { lo = m } }
        0.5 * (lo + hi)
    };
    let lp = |tau: f64| { let la = lambda_zu(tau); la * (0.75 - 1.0 / (5.21 * cv * cv / (la * la) + 2.39)) * b };
    let (mut lo, mut hi) = (0.3f64, 15.0f64);
    // l_p fällt mit wachsendem τ (kürzere benetzte Länge) → Bisektion auf l_p(τ) = lcg
    if (lp(lo) - lcg) * (lp(hi) - lcg) > 0.0 { return None; }
    for _ in 0..80 { let m = 0.5 * (lo + hi); if (lp(m) - lcg) * (lp(lo) - lcg) > 0.0 { lo = m } else { hi = m } }
    let tau = 0.5 * (lo + hi);
    let la = lambda_zu(tau);
    let tr = tau.to_radians();
    let cl_flach = tau.powf(1.1) * 0.012 * la.sqrt();
    let vm = v * (1.0 - (cl_flach - 0.0065 * beta * cl_flach.powf(0.6)) / (la * tr.cos())).max(0.05).sqrt();
    let re = vm * la * b / nu;
    let cf = cf_ittc57(re) + 0.0004;
    let df = 0.5 * rho * vm * vm * la * b * b * cf / beta.to_radians().cos();
    let r = delta * tr.tan() + df / tr.cos();
    Some((r, tau, la))
}

/// Grobe Verdränger-Abschätzung für Kleinfahrzeuge ohne Holtrop-Gültigkeit: R = ½ρV²S·C_T mit Formzuschlag (Schätzung)
pub fn verdraenger_einfach(v: f64, l: f64, s: f64, vol: f64, rho: f64, nu: f64) -> f64 {
    let fnr = v / (G * l).sqrt();
    let cf = cf_ittc57((v * l / nu).max(1e5));
    // Wellenanteil: steigt über Fn 0,3 steil an (Rumpfgeschwindigkeit Fn ≈ 0,4) – Schätzkurve, nicht normiert
    let cw = 0.0035 * (fnr / 0.4).powi(4) * (vol.cbrt() / l * 10.0).min(2.5);
    0.5 * rho * v * v * s * (1.2 * cf + cw)
}

#[allow(dead_code)]
fn _pi() -> f64 { PI }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::konst::KNOTEN;

    fn beispiel() -> HoltropEingabe {
        // Holtrop & Mennen 1982, S. 170, "Main ship characteristics"; lcb −0,75 % von L (relativ zu ½L), ρ 1025
        HoltropEingabe { l: 205.0, b: 32.0, tf: 10.0, ta: 10.0, vol: 37500.0, lcb: -0.75, abt: 20.0, hb: 4.0, cm: 0.980,
            cwp: 0.750, at: 16.0, s_app: 50.0, k2_app: 1.50, c_stern: 10.0, s: None, rho: 1025.0, nu: 1.18831e-6 }
    }

    #[test]
    fn holtrop_zahlenbeispiel_1982() {
        let e = beispiel();
        let r = holtrop_1982(&e, 25.0 * KNOTEN);
        let nah = |ist: f64, soll: f64, tol: f64, n: &str| assert!((ist - soll).abs() <= tol * soll.abs().max(1e-9), "{n}: ist {ist}, soll {soll}");
        nah(r.fn_, 0.2868, 0.002, "Fn");
        nah(r.cp, 0.5833, 0.002, "Cp");
        nah(r.lr, 81.385, 0.002, "LR");
        nah(r.c12, 0.5102, 0.002, "c12");
        nah(r.k1, 1.156, 0.002, "1+k1");
        nah(r.s, 7381.45, 0.001, "S");
        nah(r.cf, 0.001390, 0.003, "CF");
        nah(r.rf / 1000.0, 869.63, 0.003, "RF");
        nah(r.rapp / 1000.0, 8.83, 0.01, "RAPP");
        nah(r.ie, 12.08, 0.005, "iE");
        nah(r.c1, 1.398, 0.005, "c1");
        nah(r.c3, 0.02119, 0.005, "c3");
        nah(r.c2, 0.7595, 0.003, "c2");
        nah(r.c5, 0.9592, 0.002, "c5");
        nah(r.m1, -2.1274, 0.002, "m1");
        nah(r.m2, -0.17087, 0.005, "m2");
        nah(r.lambda, 0.6513, 0.002, "λ");
        nah(r.rw / 1000.0, 557.11, 0.01, "RW");
        nah(r.pb, 0.6261, 0.005, "PB");
        nah(r.fni, 1.5084, 0.005, "Fni");
        nah(r.rb / 1000.0, 0.049, 0.05, "RB");
        nah(r.fnt, 5.433, 0.005, "FnT");
        nah(r.ca, 0.000352, 0.02, "CA");
        nah(r.ra / 1000.0, 221.98, 0.02, "RA");
        nah(r.rtotal / 1000.0, 1793.26, 0.005, "R_total");
        let (w, t, er) = propulsion_einschrauber(&e, &r, 8.0, 0.7393);
        nah(w, 0.2584, 0.01, "w");
        nah(t, 0.1747, 0.01, "t");
        nah(er, 0.9931, 0.002, "ηR");
    }

    #[test]
    fn savitsky_plausibel() {
        // 10-t-Gleitboot, b = 3 m, β = 18°, LCG 4 m vor Spiegel, 30 kn: Trimm 2–6°, R/Δ ≈ 0,08–0,2
        let r = savitsky(10_000.0, 30.0 * KNOTEN, 3.0, 18.0, 4.0, 1025.0, 1.19e-6).expect("Gleitfahrt");
        assert!(r.1 > 1.5 && r.1 < 7.0, "τ {}", r.1);
        let rd = r.0 / (10_000.0 * G);
        assert!(rd > 0.06 && rd < 0.25, "R/Δ {rd}");
    }
}
