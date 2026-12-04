//! Manövriermodelle (Horizontalebene, 3 Freiheitsgrade u, v, r) im Körperrahmen, Ursprung mittschiffs.
//!
//! **MMG-Standardmethode** (Yasukawa & Yoshimura 2015): Rumpfkräfte, nichtdimensional mit ½ρ·L·d·U²:
//!   X'_H = −R'_0 + X'_vv·v'² + X'_vr·v'r' + X'_rr·r'² + X'_vvvv·v'⁴
//!   Y'_H = Y'_v·v' + Y'_r·r' + Y'_vvv·v'³ + Y'_vvr·v'²r' + Y'_vrr·v'r'² + Y'_rrr·r'³
//!   N'_H (mit ½ρ·L²·d·U²) analog.
//! Bewegungsgleichungen (Schwerpunkt x_G vor Mitte), wie im Original:
//!   (m + m_x)·u̇ − (m + m_y)·v·r − x_G·m·r² = X
//!   (m + m_y)·v̇ + (m + m_x)·u·r + x_G·m·ṙ = Y
//!   (I_zG + x_G²m + J_z)·ṙ + x_G·m·(v̇ + u·r) = N
//! KVLCC2-Datensatz (Modell L/7) aus der quelloffenen Umsetzung ShipMMG (MIT), dort aus Yasukawa & Yoshimura 2015, Tab. 2–3.
//!
//! **Allgemeines Modell für Schiffe ohne Versuchsdaten**: lineare Beiwerte nach Clarke, Gedling & Hine (1983):
//!   Y'_v = −π(T/L)²(1 + 0,40·C_B·B/T)          Y'_r = −π(T/L)²(−½ + 2,2·B/L − 0,080·B/T)
//!   N'_v = −π(T/L)²(½ + 2,4·T/L)                N'_r = −π(T/L)²(¼ + 0,039·B/T − 0,56·B/L)
//!   Y'_v̇ = −π(T/L)²(1 + 0,16·C_B·B/T − 5,1(B/L)²)  N'_ṙ = −π(T/L)²(1/12 + 0,017·C_B·B/T − 0,33·B/L)
//!   (Normierung ½ρL²U bzw. ½ρL³U für Kräfte/Momente aus v, r; ½ρL³, ½ρL⁵ für Zusatzmassen)
//!   **Hinweis:** Formeln nach dem Fachstand wiedergegeben; das Originalpapier war nicht abrufbar → an Quelle prüfen.
//! Nichtlinear: Querströmungswiderstand in Streifen (Fossen, MSS `crossFlowDrag.m`, 20 Streifen):
//!   Y = −½ρ∫T(x)·C_D2D·|v + x r|(v + x r) dx,  N = −½ρ∫T(x)·C_D2D·x·|v + x r|(v + x r) dx
//!   C_D2D(B/2T) ≈ 0,5 + 1,4·e^(−1,5·B/2T) – **Näherung** der Hoerner-Kurve (Tabelle nicht abrufbar).

use crate::konst::PI;

#[derive(Clone, Copy, Debug)]
pub struct MmgRumpf {
    pub l: f64, pub d: f64,
    pub r0: f64, pub xvv: f64, pub xvr: f64, pub xrr: f64, pub xvvvv: f64,
    pub yv: f64, pub yr: f64, pub yvvv: f64, pub yvvr: f64, pub yvrr: f64, pub yrrr: f64,
    pub nv: f64, pub nr: f64, pub nvvv: f64, pub nvvr: f64, pub nvrr: f64, pub nrrr: f64,
    pub mx_dash: f64, pub my_dash: f64, pub jz_dash: f64,
}

impl MmgRumpf {
    /// KVLCC2 (Yasukawa & Yoshimura 2015) – Beiwerte nichtdimensional, l und d als Massstab einsetzbar
    pub fn kvlcc2(l: f64, d: f64) -> Self {
        Self { l, d, r0: 0.022, xvv: -0.040, xvr: 0.002, xrr: 0.011, xvvvv: 0.771,
            yv: -0.315, yr: 0.083, yvvv: -1.607, yvvr: 0.379, yvrr: -0.391, yrrr: 0.008,
            nv: -0.137, nr: -0.049, nvvv: -0.030, nvvr: -0.294, nvrr: 0.055, nrrr: -0.013,
            mx_dash: 0.022, my_dash: 0.223, jz_dash: 0.011 }
    }
    /// Rumpfkräfte (X, Y, N). u, v, r relativ zum Wasser. Für r ≠ 0 bei U → 0 wird mit U_eff = √(U² + (rL/2)²) normiert (praktische Regularisierung).
    pub fn kraefte(&self, rho: f64, u: f64, v: f64, r: f64, ohne_widerstand: bool) -> (f64, f64, f64) {
        let ue = (u * u + v * v + (r * self.l / 2.0).powi(2)).sqrt();
        if ue < 1e-6 { return (0.0, 0.0, 0.0); }
        let (vd, rd) = (v / ue, r * self.l / ue);
        let q = 0.5 * rho * self.l * self.d * ue * ue;
        let x = -(if ohne_widerstand { 0.0 } else { self.r0 }) + self.xvv * vd * vd + self.xvr * vd * rd + self.xrr * rd * rd + self.xvvvv * vd.powi(4);
        let y = self.yv * vd + self.yr * rd + self.yvvv * vd.powi(3) + self.yvvr * vd * vd * rd + self.yvrr * vd * rd * rd + self.yrrr * rd.powi(3);
        let n = self.nv * vd + self.nr * rd + self.nvvv * vd.powi(3) + self.nvvr * vd * vd * rd + self.nvrr * vd * rd * rd + self.nrrr * rd.powi(3);
        (q * x, q * y, q * self.l * n)
    }
    /// Wie im Original: U und v', r' werden vom Aufrufer gebildet (v' = v_m/U, r' = rL/U)
    pub fn kraefte_nd(&self, rho: f64, uu: f64, vd: f64, rd: f64) -> (f64, f64, f64) {
        let q = 0.5 * rho * self.l * self.d * uu * uu;
        let x = -self.r0 + self.xvv * vd * vd + self.xvr * vd * rd + self.xrr * rd * rd + self.xvvvv * vd.powi(4);
        let y = self.yv * vd + self.yr * rd + self.yvvv * vd.powi(3) + self.yvvr * vd * vd * rd + self.yvrr * vd * rd * rd + self.yrrr * rd.powi(3);
        let n = self.nv * vd + self.nr * rd + self.nvvv * vd.powi(3) + self.nvvr * vd * vd * rd + self.nvrr * vd * rd * rd + self.nrrr * rd.powi(3);
        (q * x, q * y, q * self.l * n)
    }
    pub fn zusatzmassen(&self, rho: f64) -> (f64, f64, f64) {
        let q = 0.5 * rho * self.l * self.l * self.d;
        (q * self.mx_dash, q * self.my_dash, q * self.l * self.l * self.jz_dash)
    }
}

/// Allgemeines Rumpfmodell (Clarke + Querströmung)
#[derive(Clone, Debug)]
pub struct ClarkeRumpf {
    pub l: f64, pub b: f64, pub t: f64, pub cb: f64,
    /// Tiefgang je Streifen (20 Streifen von achtern nach vorn), für Querströmung
    pub streifen_t: Vec<f64>,
    pub cd2d: f64,
}

impl ClarkeRumpf {
    pub fn neu(l: f64, b: f64, t: f64, cb: f64, streifen_t: Option<Vec<f64>>) -> Self {
        let st = streifen_t.unwrap_or_else(|| (0..20).map(|i| { let xr = (i as f64 + 0.5) / 20.0; t * (1.0 - (2.0 * xr - 1.0).powi(8)).max(0.2) }).collect());
        Self { l, b, t, cb, streifen_t: st, cd2d: 0.5 + 1.4 * (-1.5 * b / (2.0 * t)).exp() }
    }
    fn tl2(&self) -> f64 { PI * (self.t / self.l).powi(2) }
    pub fn zusatzmassen(&self, rho: f64, masse: f64) -> (f64, f64, f64) {
        let k = self.tl2(); let (l, b, t, cb) = (self.l, self.b, self.t, self.cb);
        let yvd = -k * (1.0 + 0.16 * cb * b / t - 5.1 * (b / l).powi(2));
        let nrd = -k * (1.0 / 12.0 + 0.017 * cb * b / t - 0.33 * b / l);
        (0.05 * masse, -yvd * 0.5 * rho * l.powi(3), -nrd * 0.5 * rho * l.powi(5))     // m_x ≈ 5 % m (Schätzung)
    }
    /// Lineare Beiwerte je m/s Laengsfahrt: (Y_v, Y_r, N_v, N_r)
    pub fn linear(&self, rho: f64) -> (f64, f64, f64, f64) {
        let k = self.tl2(); let (l, b, t, cb) = (self.l, self.b, self.t, self.cb); let q = 0.5 * rho * l * l;
        (-q * k * (1.0 + 0.40 * cb * b / t), -q * l * k * (-0.5 + 2.2 * b / l - 0.080 * b / t), -q * l * k * (0.5 + 2.4 * t / l), -q * l * l * k * (0.25 + 0.039 * b / t - 0.56 * b / l))
    }
    /// (Y, N) linear nach Clarke + Querströmung. u, v, r relativ zum Wasser, Ursprung mittschiffs.
    pub fn kraefte(&self, rho: f64, u: f64, v: f64, r: f64, flach: f64) -> (f64, f64) {
        let k = self.tl2(); let (l, b, t, cb) = (self.l, self.b, self.t, self.cb);
        let yv = -k * (1.0 + 0.40 * cb * b / t);
        let yr = -k * (-0.5 + 2.2 * b / l - 0.080 * b / t);
        let nv = -k * (0.5 + 2.4 * t / l);
        let nr = -k * (0.25 + 0.039 * b / t - 0.56 * b / l);
        let uu = u.abs();
        let q1 = 0.5 * rho * l * l * uu;
        // lineare Anteile nur mit Längsfahrt (Auftrieb des Rumpfes als Flügel); bei u → 0 übernimmt die Querströmung
        let mut y = q1 * (yv * v + yr * l * r * u.signum());
        // Rueckwaerts (Spiegelung x -> -x): Y_v und N_r behalten ihr Vorzeichen (Querwiderstand, Gierdaempfung),
        // Y_r und N_v (Munk-Moment ~ u*v) wechseln es.
        let mut n = q1 * l * (nv * v * u.signum() + nr * l * r);
        // Querströmung
        let n_s = self.streifen_t.len();
        let dx = l / n_s as f64;
        for (i, &ti) in self.streifen_t.iter().enumerate() {
            let x = -l / 2.0 + (i as f64 + 0.5) * dx;
            let vl = v + x * r;
            let f = -0.5 * rho * ti * self.cd2d * vl.abs() * vl * dx;
            y += f; n += x * f;
        }
        (y * flach, n * flach)
    }
}

/// Reiner MMG-Simulator (für Prüfungen gegen Literaturwerte). Rückgabe der Bahn [(x, y, ψ)].
pub struct MmgSim<'a> {
    pub rumpf: &'a MmgRumpf, pub rho: f64, pub masse: f64, pub i_zg: f64, pub x_g: f64,
    pub prop: crate::propeller::Propeller, pub kt: (f64, f64, f64), pub t_p: f64, pub w_p0: f64, pub x_p_dash: f64,
    /// Nachstrom Gl. 16: C1, C2 (beta_P > 0), C2 (beta_P < 0)
    pub c1: f64, pub c2p: f64, pub c2m: f64,
    pub ruder: crate::ruder::Ruder,
}

impl<'a> MmgSim<'a> {
    /// Drehkreis: Ruder wird mit `rate` (rad/s) von 0 auf `delta_soll` gelegt (MMG-Norm: 2,32°/s in Grossausführung,
    /// im Modell × √(Massstab)).
    pub fn drehkreis(&self, u0: f64, n: f64, delta_soll: f64, rate: f64, dauer: f64, dt: f64) -> Vec<(f64, f64, f64)> {
        let (mx, my, jz) = self.rumpf.zusatzmassen(self.rho);
        let (m, xg, l) = (self.masse, self.x_g, self.rumpf.l);
        let (mut u, mut v, mut r, mut x, mut y, mut psi) = (u0, 0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let mut bahn = Vec::new();
        let mut t = 0.0;
        let mut delta = 0.0f64;
        while t < dauer {
            delta += (delta_soll - delta).clamp(-rate * dt, rate * dt);
            // v ist die Quergeschwindigkeit mittschiffs (v_m), wie im Original
            let uu = (u * u + v * v).sqrt();
            let beta = if uu > 0.0 { (-v / u).atan() } else { 0.0 };
            let rd = if uu > 0.0 { r * l / uu } else { 0.0 };
            let bp = beta - self.x_p_dash * rd;
            let c2 = if bp > 0.0 { self.c2p } else { self.c2m };
            let w_p = 1.0 - (1.0 - self.w_p0) * (1.0 + (1.0 - (-self.c1 * bp.abs()).exp()) * (c2 - 1.0));   // Gl. 16
            let j = (1.0 - w_p) * u / (n * self.prop.d);
            let kt = self.kt.0 + self.kt.1 * j + self.kt.2 * j * j;
            let xp = (1.0 - self.t_p) * self.rho * kt * n * n * self.prop.d.powi(4);
            let (xh, yh, nh) = if uu > 0.0 { self.rumpf.kraefte_nd(self.rho, uu, v / uu, rd) } else { (0.0, 0.0, 0.0) };
            let (xr, yr, nr) = self.ruder.kraefte(self.rho, l, u, v, r, delta, Some((kt, j, w_p, self.prop.d, n)));
            let (xx, yy, nn) = (xh + xr + xp, yh + yr, nh + nr);
            let du = (xx + (m + my) * v * r + xg * m * r * r) / (m + mx);
            let izz = self.i_zg + jz + xg * xg * m;
            let dv = (xg * xg * m * m * u * r - nn * xg * m + (yy - (m + mx) * u * r) * izz) / (izz * (m + my) - xg * xg * m * m);
            let dr = (nn - xg * m * (dv + u * r)) / izz;
            u += du * dt; v += dv * dt; r += dr * dt;
            x += (u * psi.cos() - v * psi.sin()) * dt; y += (u * psi.sin() + v * psi.cos()) * dt; psi += r * dt;
            bahn.push((x, y, psi));
            t += dt;
        }
        bahn
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{propeller::Propeller, ruder::Ruder};

    #[test]
    fn kvlcc2_drehkreis_35_grad() {
        // L7-Modell. Yasukawa & Yoshimura 2015, Tab. 1, 3, 4; U0 = 15,5 kn, Rudergeschwindigkeit 1,76 Grad/s (Grossausfuehrung).
        // Versuch MARIN:  A_D' 3,25 / D_T' 3,34 (+35 Grad), 3,11 / 3,08 (-35 Grad). Rechnung der Autoren: 3,31/3,36 und 3,26/3,26.
        let rho = 1000.0; let l = 7.0; let d = 0.46; let vol = 3.27;
        let mut rumpf = MmgRumpf::kvlcc2(l, d);
        // R0' = 0,022 gilt fuer das L3-Modell (Tab. 2). Artikel 5.1: Umrechnung auf L7 dreidimensional nach Schoenherr.
        // Annahmen (nicht im Artikel): S = 27194 m2 (Grossausfuehrung), Formfaktor 1+k = 1,2, nu = 1,14e-6.
        let schoenherr = |re: f64| { let (mut a, mut b) = (1e-4f64, 1e-1f64); for _ in 0..80 { let c = (a * b).sqrt(); if 0.242 / c.sqrt() > (re * c).log10() { a = c } else { b = c } } (a * b).sqrt() };
        let cf = |lm: f64| schoenherr(15.5 * 1852.0 / 3600.0 * (lm / 320.0f64).sqrt() * lm / 1.14e-6);
        rumpf.r0 = 0.022 - 1.2 * (cf(2.902) - cf(7.0)) * 27194.0 / (320.0 * 20.8);
        let ruder = Ruder { flaeche: 0.0539, hoehe: 0.345, x_r: -0.5 * l, t_r: 0.387, a_h: 0.312, x_h: -0.464 * l,
            gamma_minus: 0.395, gamma_plus: 0.640, l_r_dash: -0.710, epsilon: 1.09, kappa: 0.50, alpha_stall: 1.5, delta_max: 0.61, rate: 0.04, f_alpha_fest: Some(2.747) };
        let sim = MmgSim { rumpf: &rumpf, rho, masse: rho * vol, i_zg: rho * vol * (0.25 * l).powi(2), x_g: 0.25,
            prop: Propeller { d: 0.216, p_d: 0.7, ae_a0: 0.43, z: 4.0 }, kt: (0.2931, -0.2753, -0.1385), t_p: 0.220, w_p0: 0.40, x_p_dash: -0.5,
            c1: 2.0, c2p: 1.6, c2m: 1.1, ruder };
        let ms = (320.0f64 / 7.0).sqrt();
        let u0 = 15.5 * 1852.0 / 3600.0 / ms;
        // Drehzahl konstant auf dem Wert bei U0 (Artikel 5.1): (1-t_P)*T = R0
        let r_ges = 0.5 * rho * l * d * u0 * u0 * rumpf.r0;
        let (mut lo, mut hi) = (3.0f64, 30.0f64);
        for _ in 0..80 { let n = 0.5 * (lo + hi); let j = 0.6 * u0 / (n * 0.216); let kt = 0.2931 - 0.2753 * j - 0.1385 * j * j;
            if (1.0 - 0.220) * rho * n * n * 0.216f64.powi(4) * kt > r_ges { hi = n } else { lo = n } }
        let n_sp = 0.5 * (lo + hi);
        for (dl, ad_v, dt_v, ad_r, dt_r) in [(35.0f64, 3.25, 3.34, 3.31, 3.36), (-35.0, 3.11, 3.08, 3.26, 3.26)] {
            let bahn = sim.drehkreis(u0, n_sp, dl.to_radians(), 1.76f64.to_radians() * ms, 200.0, 0.005);
            let ad = bahn.iter().find(|p| p.2.abs() >= PI / 2.0).map(|p| p.0).unwrap() / l;
            let dt = bahn.iter().find(|p| p.2.abs() >= PI).map(|p| p.1.abs()).unwrap() / l;
            println!("KVLCC2 {dl}: A_D {ad:.2} (Versuch {ad_v}, Autoren {ad_r})  D_T {dt:.2} (Versuch {dt_v}, Autoren {dt_r}), n {n_sp:.2}");
            assert!((ad - ad_r).abs() / ad_r < 0.06 && (dt - dt_r).abs() / dt_r < 0.06, "Autorenrechnung verfehlt");
            assert!((ad - ad_v).abs() / ad_v < 0.10 && (dt - dt_v).abs() / dt_v < 0.10, "Versuch verfehlt");
        }
    }

    #[test]
    fn clarke_kvlcc2_groessenordnung() {
        // Clarke-Schätzung für KVLCC2 (320 × 58 × 20,8, C_B 0,81): Y'_v in MMG-Normierung (× L/d) nahe −0,315
        let c = ClarkeRumpf::neu(320.0, 58.0, 20.8, 0.81, None);
        let yv = -c.tl2() * (1.0 + 0.40 * 0.81 * 58.0 / 20.8) * 320.0 / 20.8;
        assert!(yv < -0.2 && yv > -0.5, "Y'v {yv}");
    }
}
