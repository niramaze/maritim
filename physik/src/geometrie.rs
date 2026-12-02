//! Rumpfgeometrie aus Spanten (Planrahmen: x ab Heck, y Backbord +, z oben ab Basis).
//!
//! Ein Spant wird als halbe Kontur vom Kiel (y = 0) bis zur Deckskante übergeben und hier zu einem
//! geschlossenen, symmetrischen Polygon ergänzt (Deck als Gerade zwischen den Deckskanten).
//! Der eingetauchte Teil wird exakt durch Abschneiden mit der Wasserlinie z = a + b·y bestimmt
//! (Sutherland–Hodgman an einer Halbebene), Fläche und Schwerpunkt mit der Gauss'schen Flächenformel.

#[derive(Clone, Debug)]
pub struct Spant {
    pub x: f64,
    /// geschlossenes Polygon gegen den Uhrzeigersinn (y, z)
    pub poly: Vec<(f64, f64)>,
}

impl Spant {
    /// Aus halber Kontur (Kiel → Deckskante, y ≥ 0) ein geschlossenes Polygon bauen.
    pub fn aus_halbkontur(x: f64, halb: &[(f64, f64)]) -> Self {
        let mut poly = Vec::with_capacity(halb.len() * 2);
        // Steuerbordhälfte (y < 0) von der Deckskante zum Kiel, dann Backbord vom Kiel zur Deckskante
        for &(y, z) in halb.iter().rev() { if y > 1e-9 { poly.push((-y, z)); } }
        for &(y, z) in halb.iter() { poly.push((y, z)); }
        // gegen den Uhrzeigersinn sicherstellen
        if flaeche_signiert(&poly) < 0.0 { poly.reverse(); }
        Self { x, poly }
    }

    /// Eingetauchter Teil unter der Linie z = a + b·y: (Fläche, y_s, z_s, Breite an der Wasserlinie)
    pub fn eingetaucht(&self, a: f64, b: f64) -> Schnitt {
        let unter = |p: (f64, f64)| p.1 <= a + b * p.0;
        let n = self.poly.len();
        let mut out: Vec<(f64, f64)> = Vec::with_capacity(n + 4);
        let mut wl: Vec<f64> = Vec::new();
        for i in 0..n {
            let p = self.poly[i];
            let q = self.poly[(i + 1) % n];
            let (pu, qu) = (unter(p), unter(q));
            if pu { out.push(p); }
            if pu != qu {
                // Schnittpunkt der Kante mit der Wasserlinie
                let fp = p.1 - (a + b * p.0);
                let fq = q.1 - (a + b * q.0);
                let t = fp / (fp - fq);
                let s = (p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1));
                out.push(s);
                wl.push(s.0);
            }
        }
        if out.len() < 3 { return Schnitt::default(); }
        let (ar, ys, zs) = schwerpunkt(&out);
        let breite = if wl.len() >= 2 {
            let (mi, ma) = wl.iter().fold((f64::MAX, f64::MIN), |(mi, ma), &y| (mi.min(y), ma.max(y)));
            (ma - mi) * (1.0 + b * b).sqrt()
        } else { 0.0 };
        let wl_mitte = if wl.len() >= 2 { wl.iter().sum::<f64>() / wl.len() as f64 } else { 0.0 };
        Schnitt { flaeche: ar, ys, zs, breite_wl: breite, y_wl_mitte: wl_mitte }
    }

    /// Breite und Tiefgang des eingetauchten Querschnitts (für Querströmung)
    pub fn halbbreite_max(&self) -> f64 { self.poly.iter().fold(0.0f64, |m, p| m.max(p.0.abs())) }
    pub fn kiel_z(&self) -> f64 { self.poly.iter().fold(f64::MAX, |m, p| m.min(p.1)) }
    pub fn deck_z(&self) -> f64 { self.poly.iter().fold(f64::MIN, |m, p| m.max(p.1)) }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Schnitt {
    pub flaeche: f64,
    pub ys: f64,
    pub zs: f64,
    /// Breite der Wasserlinie im Spant (entlang der geneigten Wasserlinie)
    pub breite_wl: f64,
    pub y_wl_mitte: f64,
}

pub fn flaeche_signiert(p: &[(f64, f64)]) -> f64 {
    let n = p.len();
    (0..n).map(|i| { let (a, b) = (p[i], p[(i + 1) % n]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>() / 2.0
}

/// (Fläche ≥ 0, y_s, z_s)
pub fn schwerpunkt(p: &[(f64, f64)]) -> (f64, f64, f64) {
    let n = p.len();
    let (mut a, mut cy, mut cz) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (p0, p1) = (p[i], p[(i + 1) % n]);
        let c = p0.0 * p1.1 - p1.0 * p0.1;
        a += c;
        cy += (p0.0 + p1.0) * c;
        cz += (p0.1 + p1.1) * c;
    }
    a /= 2.0;
    if a.abs() < 1e-15 { return (0.0, 0.0, 0.0); }
    (a.abs(), cy / (6.0 * a), cz / (6.0 * a))
}

/// Rumpf als Folge von Spanten (aufsteigendes x).
#[derive(Clone, Debug)]
pub struct Rumpf {
    pub spanten: Vec<Spant>,
}

impl Rumpf {
    pub fn laenge(&self) -> f64 { self.spanten.last().map(|s| s.x).unwrap_or(0.0) - self.spanten.first().map(|s| s.x).unwrap_or(0.0) }
    pub fn breite(&self) -> f64 { 2.0 * self.spanten.iter().fold(0.0f64, |m, s| m.max(s.halbbreite_max())) }

    /// Quader (Ponton) für Tests: Länge, Breite, Höhe, Anzahl Spanten
    pub fn quader(l: f64, b: f64, h: f64, n: usize) -> Self {
        let sp = (0..n).map(|i| Spant::aus_halbkontur(l * i as f64 / (n - 1) as f64, &[(0.0, 0.0), (b / 2.0, 0.0), (b / 2.0, h)])).collect();
        Self { spanten: sp }
    }

    /// Spanten aus Maritim-Plandatei lesen (Abschnitt [spanten]: "x ; y,z y,z ...").
    pub fn aus_plantext(text: &str) -> Option<Self> {
        let mut in_sp = false;
        let mut sp = Vec::new();
        for zeile in text.lines() {
            let z = zeile.trim();
            if z.starts_with('[') { in_sp = z.starts_with("[spanten]"); continue; }
            if !in_sp || z.is_empty() || z.starts_with('#') { continue; }
            let mut teile = z.split(';');
            let x: f64 = teile.next()?.trim().parse().ok()?;
            let pts: Vec<(f64, f64)> = teile.next()?.split_whitespace().filter_map(|p| {
                let mut c = p.split(',');
                Some((c.next()?.parse().ok()?, c.next()?.parse().ok()?))
            }).collect();
            if pts.len() >= 2 { sp.push(Spant::aus_halbkontur(x, &pts)); }
        }
        if sp.len() >= 2 { Some(Self { spanten: sp }) } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rechteck_halb_eingetaucht() {
        let s = Spant::aus_halbkontur(0.0, &[(0.0, 0.0), (5.0, 0.0), (5.0, 10.0)]);
        let e = s.eingetaucht(4.0, 0.0);
        assert!((e.flaeche - 40.0).abs() < 1e-9);
        assert!(e.ys.abs() < 1e-9 && (e.zs - 2.0).abs() < 1e-9);
        assert!((e.breite_wl - 10.0).abs() < 1e-9);
    }
    #[test]
    fn rechteck_geneigt() {
        // Wasserlinie z = 4 − 0,2·y: Trapez, Fläche bleibt 40 (Mitte gleich), Schwerpunkt nach Steuerbord (y < 0)
        let s = Spant::aus_halbkontur(0.0, &[(0.0, 0.0), (5.0, 0.0), (5.0, 10.0)]);
        let e = s.eingetaucht(4.0, -0.2);
        assert!((e.flaeche - 40.0).abs() < 1e-9);
        assert!(e.ys < 0.0);
        // analytisch: y_s = −(b·B³/12)/A = −(0,2·1000/12)/40 = −0,41667
        assert!((e.ys + 0.416_666_666_7).abs() < 1e-9, "ys {}", e.ys);
    }
}
