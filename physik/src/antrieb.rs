//! Antriebsanlage: Dieselmotor mit Drehzahlregler, Wellenträgheit, Umsteuern, Querstrahlruder, Azimut.
//!
//! Drehzahl-Bewegungsgleichung: 2π·I·dn/dt = Q_Motor − Q_Propeller/η_Welle − Q_Reibung
//! Motor-Drehmomentgrenze: Q_max(n) = Q_nenn für n ≥ 0,6·n_nenn, darunter linear auf 0,5·Q_nenn bei n = 0,25·n_nenn
//! (typische Kennlinie Schiffsdiesel, Woud & Stapersma "Design of Propulsion and Electric Power Generation Systems" – Grössenordnung).
//! Regler: PI auf Drehzahl, Füllungsbegrenzung 0..1. Wellenwirkungsgrad η_S = 0,99 (Holtrop & Mennen 1982).
//! Umsteuern: Wendegetriebe (Kupplung ausrücken, unter 30 % n_nenn umschalten, 3 s) oder direkt umsteuerbarer
//! Zweitakter (Anlassen rückwärts erst unter 25 % n, Anlassluft 4 s) – Zeiten **Schätzung** aus Betriebspraxis.
//! Trägheit: I = I_Motor + I_Getriebe + I_Propeller(+mitschwingendes Wasser ≈ 25 %); ohne Angabe aus der mechanischen
//! Zeitkonstante τ = 2π·I·n_nenn/Q_nenn = 3 s – **Schätzung** (übliche Wellenanlagen 2–5 s).
//! Querstrahlruder: Pfahlzug T ≈ 0,118 kN/kW (≈ 12 kgf/kW, Herstellerangaben üblich 11–13 kgf/kW);
//! Wirksamkeit fällt mit Fahrt: f(u) = max(0,1; 1 − (u/2,6 m/s)^1,5) – **Schätzung** (Literatur: ≈ 50 % bei 2–3 kn, kaum Wirkung ab 5 kn).

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Umsteuern { Wendegetriebe, Direkt }

#[derive(Clone, Debug)]
pub struct Diesel {
    pub p_nenn: f64,      // W
    pub n_nenn: f64,      // 1/s an der Propellerwelle
    pub traegheit: f64,   // kg m² an der Welle
    pub umsteuern: Umsteuern,
    // Zustand
    pub n: f64,
    pub fuellung: f64,
    pub richtung: f64,     // +1 vorwärts, −1 rückwärts, 0 ausgekuppelt
    integral: f64,
    umschalt_zeit: f64,
}

impl Diesel {
    pub fn neu(p_nenn: f64, n_nenn: f64, traegheit: Option<f64>, umsteuern: Umsteuern) -> Self {
        // Standard: mechanische Zeitkonstante τ = 2π·I·n_nenn/Q_nenn = 3 s (Schätzung, Wellenanlagen 2–5 s)
        let q_nenn = p_nenn / (2.0 * std::f64::consts::PI * n_nenn);
        let i = traegheit.unwrap_or(3.0 * q_nenn / (2.0 * std::f64::consts::PI * n_nenn)).max(0.05);
        Self { p_nenn, n_nenn, traegheit: i, umsteuern, n: 0.0, fuellung: 0.0, richtung: 1.0, integral: 0.0, umschalt_zeit: 0.0 }
    }
    pub fn q_nenn(&self) -> f64 { self.p_nenn / (2.0 * std::f64::consts::PI * self.n_nenn) }
    fn q_max(&self, n: f64) -> f64 {
        let r = (n.abs() / self.n_nenn).clamp(0.0, 1.2);
        let f = if r >= 0.6 { 1.0 } else if r <= 0.25 { 0.5 } else { 0.5 + 0.5 * (r - 0.25) / 0.35 };
        self.q_nenn() * f
    }

    /// Ein Zeitschritt. hebel: −1 (voll zurück) … +1 (voll voraus). q_prop: Propellermoment (Nm, Vorzeichen wie n).
    /// Rückgabe: Wellendrehzahl n (1/s, mit Vorzeichen).
    pub fn schritt(&mut self, hebel: f64, q_prop: f64, dt: f64) -> f64 {
        let soll_richtung = if hebel > 0.02 { 1.0 } else if hebel < -0.02 { -1.0 } else { 0.0 };
        // Umsteuern
        if soll_richtung != 0.0 && soll_richtung != self.richtung {
            let grenze = if self.umsteuern == Umsteuern::Direkt { 0.25 } else { 0.30 };
            self.fuellung = 0.0;
            if self.n.abs() < grenze * self.n_nenn {
                self.umschalt_zeit += dt;
                let dauer = if self.umsteuern == Umsteuern::Direkt { 4.0 } else { 3.0 };
                if self.umschalt_zeit >= dauer { self.richtung = soll_richtung; self.umschalt_zeit = 0.0; self.integral = 0.0; }
            }
        } else { self.umschalt_zeit = 0.0; }
        let gekuppelt = self.richtung != 0.0 && (soll_richtung == self.richtung || soll_richtung == 0.0);
        // Drehzahlregler (PI)
        let n_soll = hebel.abs() * self.n_nenn * if soll_richtung == self.richtung { 1.0 } else { 0.0 };
        let fehler = n_soll - self.n.abs();
        self.integral = (self.integral + fehler * dt / self.n_nenn).clamp(-2.0, 2.0);
        let ziel = (2.0 * fehler / self.n_nenn + 0.6 * self.integral).clamp(0.0, 1.0);
        self.fuellung += (ziel - self.fuellung).clamp(-dt / 0.5, dt / 0.5);  // Einspritzpumpe ~0,5 s voller Hub
        let q_motor = if gekuppelt && soll_richtung == self.richtung { self.richtung * self.fuellung * self.q_max(self.n) } else { 0.0 };
        let reibung = 0.02 * self.q_nenn() * self.n.signum() + 0.03 * self.q_nenn() * self.n / self.n_nenn;
        let q_last = if gekuppelt { q_prop / 0.99 } else { 0.0 };
        let i = if gekuppelt { self.traegheit } else { self.traegheit * 0.4 };
        let dn = (q_motor - q_last - reibung) / (2.0 * std::f64::consts::PI * i);
        let neu = self.n + dn * dt;
        // Reibung kann nicht umkehren
        self.n = if self.n != 0.0 && neu.signum() != self.n.signum() && q_motor == 0.0 { 0.0 } else { neu };
        self.n
    }
}

/// Querstrahlruder: Querkraft (N) für Leistung P (W), Stellung s (−1..1, + = Bug nach Stb), Fahrt u (m/s)
pub fn bugstrahl(p: f64, s: f64, u: f64) -> f64 {
    let pfahl = 0.118 * p;   // 0,118 kN/kW = 0,118 N/W
    let f = (1.0 - (u.abs() / 2.6).powf(1.5)).max(0.1);
    pfahl * s.clamp(-1.0, 1.0) * f
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn motor_erreicht_nenndrehzahl_bei_propellerkurve() {
        let mut d = Diesel::neu(1_000_000.0, 2.5, None, Umsteuern::Wendegetriebe);
        let kq = d.q_nenn() / (2.5f64 * 2.5); // Propellerkurve Q = k·n², bei n_nenn genau Q_nenn
        for _ in 0..20000 { let q = kq * d.n * d.n.abs(); d.schritt(1.0, q, 0.01); }
        assert!((d.n - 2.5).abs() / 2.5 < 0.03, "n {}", d.n);
        // Umsteuern auf voll zurück: Drehzahl kehrt um
        for _ in 0..20000 { let q = kq * d.n * d.n.abs(); d.schritt(-1.0, q, 0.01); }
        assert!(d.n < -2.0, "n rückwärts {}", d.n);
    }
}
