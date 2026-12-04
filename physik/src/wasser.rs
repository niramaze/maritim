//! Wassereigenschaften und Umgebung (Tiefe, Strömung).
//!
//! Dichte und kinematische Zähigkeit nach ITTC 7.5-02-01-03 (2011), Näherungsformeln:
//! * Süsswasser:  ρ = 1000 − 0,0178·|t − 4|^1,7 ; ν = ((0,585e-3 (t−12) − 0,03361)(t−12) + 1,2350)·1e-6
//! * Seewasser (35 ‰): ρ = 1028 − 0,0735 t − 0,00469 t² ; ν = ((0,659e-3 (t−1) − 0,05076)(t−1) + 1,7688)·1e-6
//! Die Funktionen interpolieren linear zwischen Süss- und Seewasser über den Salzgehalt.
//! Referenzwerte (ITTC-Tabelle, 15 °C): Süss ρ = 999,10 kg/m³, ν = 1,1386e-6 m²/s; See ρ = 1025,90 (35 ‰), ν = 1,1892e-6.

#[derive(Clone, Copy, Debug)]
pub struct Wasser {
    /// Temperatur in °C
    pub temperatur: f64,
    /// Salzgehalt in ‰ (0 = Süsswasser, 35 = Nordsee/Atlantik, ~8 = westliche Ostsee)
    pub salz: f64,
}

impl Wasser {
    pub fn suess(t: f64) -> Self { Self { temperatur: t, salz: 0.0 } }
    pub fn see(t: f64) -> Self { Self { temperatur: t, salz: 35.0 } }

    /// Dichte kg/m³
    pub fn dichte(&self) -> f64 {
        let t = self.temperatur;
        // ITTC 7.5-02-01-03: Süss ρ = 1000 − 0,0178·|t − 4|^1,7 ; See (35 ‰) ρ = 1028 − 0,0735·t − 0,00469·t²
        let rho_s = 1000.0 - 0.0178 * (t - 4.0).abs().powf(1.7);
        let rho_m = 1028.0 - 0.0735 * t - 0.00469 * t * t;
        rho_s + (rho_m - rho_s) * (self.salz / 35.0)
    }

    /// Kinematische Zähigkeit m²/s
    pub fn zaehigkeit(&self) -> f64 {
        let t = self.temperatur;
        // ITTC 7.5-02-01-03: ν_süss = ((0,585e-3 (t−12) − 0,03361)(t−12) + 1,2350)·1e-6
        //                   ν_see  = ((0,659e-3 (t−1)  − 0,05076)(t−1)  + 1,7688)·1e-6
        let a = t - 12.0;
        let nu_s = ((0.585e-3 * a - 0.03361) * a + 1.2350) * 1e-6;
        let b = t - 1.0;
        let nu_m = ((0.659e-3 * b - 0.05076) * b + 1.7688) * 1e-6;
        nu_s + (nu_m - nu_s) * (self.salz / 35.0)
    }
}

/// Umgebung an einem Ort: Wassertiefe, Strömung (Erdrahmen), Kanalbreite.
#[derive(Clone, Copy, Debug)]
pub struct Umgebung {
    pub wasser: Wasser,
    /// Wassertiefe in m (f64::INFINITY = tief)
    pub tiefe: f64,
    /// Strömung Nordkomponente m/s
    pub stroemung_n: f64,
    /// Strömung Ostkomponente m/s
    pub stroemung_o: f64,
    /// Breite des Fahrwassers in m (INFINITY = offen); für Squat/Blockage
    pub kanalbreite: f64,
}

impl Default for Umgebung {
    fn default() -> Self {
        Self { wasser: Wasser::see(15.0), tiefe: f64::INFINITY, stroemung_n: 0.0, stroemung_o: 0.0, kanalbreite: f64::INFINITY }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ittc_referenzwerte_15_grad() {
        // ITTC-Tabelle: Süss 15 °C ρ = 999,10, ν = 1,1386e-6; See 15 °C ρ ≈ 1025,9, ν ≈ 1,1892e-6
        let s = Wasser::suess(15.0);
        assert!((s.dichte() - 999.10).abs() < 0.2, "ρ süss {}", s.dichte());
        assert!((s.zaehigkeit() - 1.1386e-6).abs() < 0.01e-6, "ν süss {}", s.zaehigkeit());
        let m = Wasser::see(15.0);
        assert!((m.dichte() - 1025.9).abs() < 0.5, "ρ see {}", m.dichte());
        assert!((m.zaehigkeit() - 1.1892e-6).abs() < 0.01e-6, "ν see {}", m.zaehigkeit());
    }
}

/// Stroemung, die sich ueber den Ort aendert (z. B. Fluss mit Gefaelle, Kurve, Buhnen). Erdrahmen: (Nord, Ost) in m/s.
/// Das Schiff fragt je Teilschritt drei Orte ab (Bug, Mitte, Heck bei +-0,4 L). Ersetzt `Umgebung::stroemung_n/_o`.
pub trait Stroemungsfeld {
    fn stroemung(&self, n: f64, o: f64) -> (f64, f64);
}

/// Wassertiefe je Ort (m unter ungestoertem Wasserspiegel; Land/ueber Wasser = negativ). Nord, Ost in m wie die Schiffslage.
pub trait Tiefenfeld {
    fn tiefe(&self, n: f64, o: f64) -> f64;
}
