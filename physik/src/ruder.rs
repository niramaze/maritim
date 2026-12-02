//! Ruder nach der MMG-Standardmethode (Yasukawa & Yoshimura 2015) mit Fujii-Auftriebsgradient und Strömungsabriss.
//!
//! F_N = ½ρ·A_R·U_R²·f_α·sin α_R
//! f_α = 6,13·Λ/(Λ + 2,25)  (Fujii & Tsuda 1961, Λ = Seitenverhältnis)
//! u_R = ε·u·(1 − w_P)·√(η·{1 + κ·(√(1 + 8K_T/(πJ²)) − 1)}² + (1 − η)),  η = D_P/H_R
//! v_R = U·γ_R·β_R,  β_R = β − l'_R·r',  α_R = δ − atan2(v_R, u_R)
//! X_R = −(1 − t_R)·F_N·sin δ,  Y_R = −(1 + a_H)·F_N·cos δ,  N_R = −(x_R + a_H·x_H)·F_N·cos δ
//! Strömungsabriss: über |α_R| > α_s (Standard 35°, im Propellerstrahl bis 40°) fällt die Normalkraft auf
//! 60 % ab und bleibt dort (Querstromwiderstand einer Platte, C_N ≈ 1,1) – **Schätzung** (Whicker & Fehlner 1958, Grössenordnung).

#[derive(Clone, Copy, Debug)]
pub struct Ruder {
    pub flaeche: f64, pub hoehe: f64,
    /// Längslage (Körperrahmen, m, negativ = achtern)
    pub x_r: f64,
    pub t_r: f64, pub a_h: f64, pub x_h: f64,
    pub gamma_minus: f64, pub gamma_plus: f64, pub l_r_dash: f64,
    pub epsilon: f64, pub kappa: f64,
    pub alpha_stall: f64,
    /// maximaler Ruderwinkel und Legegeschwindigkeit (rad, rad/s) – SOLAS: 35° → 30° in ≤ 28 s ⇒ ≥ 2,3 °/s
    pub delta_max: f64, pub rate: f64,
    /// fester Auftriebsgradient aus Versuchen (überschreibt Fujii), z. B. KVLCC2 2,747
    pub f_alpha_fest: Option<f64>,
}

impl Ruder {
    pub fn f_alpha(&self) -> f64 { if let Some(f) = self.f_alpha_fest { return f; } let lam = self.hoehe * self.hoehe / self.flaeche; 6.13 * lam / (lam + 2.25) }

    /// Kräfte (X, Y, N). u, v, r Körperrahmen relativ zum Wasser; delta Ruderwinkel; propeller: (K_T, J, w_P, D_P) oder None
    pub fn kraefte(&self, rho: f64, l: f64, u: f64, v: f64, r: f64, delta: f64, propeller: Option<(f64, f64, f64, f64, f64)>) -> (f64, f64, f64) {
        let uu = (u * u + v * v).sqrt();
        if uu < 1e-4 && propeller.is_none() { return (0.0, 0.0, 0.0); }
        let beta = if uu > 1e-6 { (-v / uu).asin() } else { 0.0 };
        let r_dash = if uu > 1e-6 { r * l / uu } else { 0.0 };
        let beta_r = beta - self.l_r_dash * r_dash;
        let gamma = if beta_r < 0.0 { self.gamma_minus } else { self.gamma_plus };
        let v_r = uu * gamma * beta_r;
        let u_r = match propeller {
            Some((kt, j, w_p, d_p, n)) => {
                let eta = (d_p / self.hoehe).min(1.0);
                if j.abs() < 1e-3 || u.abs() < 1e-3 {
                    // Pfahlzug: Strahlgeschwindigkeit aus Impulssatz, u_R = ε·√(η)·κ·√(8 K_T/π)·n·D
                    self.epsilon * eta.sqrt() * self.kappa * (8.0 * kt.max(0.0) / std::f64::consts::PI).sqrt() * n.abs() * d_p
                } else {
                    let s = (1.0 + 8.0 * kt.max(0.0) / (std::f64::consts::PI * j * j)).sqrt();
                    self.epsilon * u * (1.0 - w_p) * (eta * (1.0 + self.kappa * (s - 1.0)).powi(2) + (1.0 - eta)).sqrt()
                }
            }
            None => self.epsilon * u,
        };
        // U_R*sin(alpha_R) = u_R*sin(delta) - v_R*cos(delta): gilt fuer Vor- und Rueckwaertsanstroemung
        let ur = (u_r * u_r + v_r * v_r).sqrt();
        if ur < 1e-9 { return (0.0, 0.0, 0.0); }
        let sa = ((u_r * delta.sin() - v_r * delta.cos()) / ur).clamp(-1.0, 1.0);
        let a = sa.abs().asin();
        let cn = if a <= self.alpha_stall { self.f_alpha() * a.sin() } else {
            // Abriss: ueber 10 Grad stetig auf 60 % bzw. Plattenwiderstand 1,1*sin(a) (Schaetzung)
            let voll = self.f_alpha() * self.alpha_stall.sin();
            let nach = (0.6 * voll).max(1.1 * a.sin());
            let f = ((a - self.alpha_stall) / 10f64.to_radians()).min(1.0);
            voll + (nach - voll) * f
        };
        let f_n = 0.5 * rho * self.flaeche * ur * ur * cn * sa.signum();
        (-(1.0 - self.t_r) * f_n * delta.sin(), -(1.0 + self.a_h) * f_n * delta.cos(), -(self.x_r + self.a_h * self.x_h) * f_n * delta.cos())
    }

    /// Rudermaschine: Ruderwinkel nähert sich dem Sollwert mit begrenzter Geschwindigkeit
    pub fn nachfuehren(&self, ist: f64, soll: f64, dt: f64) -> f64 {
        let soll = soll.clamp(-self.delta_max, self.delta_max);
        let d = (soll - ist).clamp(-self.rate * dt, self.rate * dt);
        ist + d
    }
}
