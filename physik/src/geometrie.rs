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

    /// Eingetauchter Teil unter der Linie z = a + b*y
    pub fn eingetaucht(&self, a: f64, b: f64) -> Schnitt { self.eingetaucht_ebene(-b, 1.0, a) }

    /// Eingetauchter Teil ny*y + nz*z <= c. Gilt fuer jede Lage, auch gekentert.
    pub fn eingetaucht_ebene(&self, ny: f64, nz: f64, c: f64) -> Schnitt {
        let le = (ny * ny + nz * nz).sqrt();
        let (ny, nz, c) = (ny / le, nz / le, c / le);
        let d = |p: (f64, f64)| ny * p.0 + nz * p.1 - c;
        let n = self.poly.len();
        let mut out: Vec<(f64, f64)> = Vec::with_capacity(n + 4);
        let (mut smin, mut smax, mut anz, mut ysum) = (f64::MAX, f64::MIN, 0usize, 0.0);
        for i in 0..n {
            let (p, q) = (self.poly[i], self.poly[(i + 1) % n]);
            let (fp, fq) = (d(p), d(q));
            if fp <= 0.0 { out.push(p); }
            if (fp <= 0.0) != (fq <= 0.0) {
                let t = fp / (fp - fq);
                let s = (p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1));
                out.push(s);
                let w = nz * s.0 - ny * s.1;   // Koordinate entlang der Wasserlinie
                smin = smin.min(w); smax = smax.max(w); anz += 1; ysum += s.0;
            }
        }
        if out.len() < 3 { return Schnitt::default(); }
        let (ar, ys, zs) = schwerpunkt(&out);
        Schnitt { flaeche: ar, ys, zs, breite_wl: if anz >= 2 { smax - smin } else { 0.0 }, y_wl_mitte: if anz > 0 { ysum / anz as f64 } else { 0.0 } }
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

/// Dreiecksnetz des Rumpfs (Aussenhaut, Deck, Spiegel und Bug) im Planrahmen, fuer die Grafik.
/// Je Spant wird die Kontur (Stb-Deckskante -> Kiel -> Bb-Deckskante) nach Bogenlaenge auf `m` Punkte verteilt.
/// Dreiecke zeigen nach aussen (gegen den Uhrzeigersinn von aussen gesehen). Masse in m.
pub struct Netz { pub punkte: Vec<[f64; 3]>, pub dreiecke: Vec<[u32; 3]> }

impl Rumpf {
    pub fn netz(&self, m: usize) -> Netz {
        let m = m.max(4);
        let mut punkte: Vec<[f64; 3]> = Vec::new();
        for s in &self.spanten {
            let p = &s.poly; let n = p.len();
            // offener Zug ohne die Deckslinie (letzter Punkt -> erster Punkt)
            let mut laenge = vec![0.0];
            for i in 1..n { let d = ((p[i].0 - p[i - 1].0).powi(2) + (p[i].1 - p[i - 1].1).powi(2)).sqrt(); laenge.push(laenge[i - 1] + d); }
            let ges = *laenge.last().unwrap();
            for k in 0..m {
                let ziel = ges * k as f64 / (m - 1) as f64;
                let i = laenge.iter().position(|&l| l >= ziel).unwrap_or(n - 1).max(1).min(n - 1);
                let f = if laenge[i] > laenge[i - 1] { (ziel - laenge[i - 1]) / (laenge[i] - laenge[i - 1]) } else { 0.0 };
                punkte.push([s.x, p[i - 1].0 + f * (p[i].0 - p[i - 1].0), p[i - 1].1 + f * (p[i].1 - p[i - 1].1)]);
            }
        }
        let ns = self.spanten.len();
        let idx = |s: usize, k: usize| (s * m + k) as u32;
        let mut roh: Vec<[u32; 3]> = Vec::new();
        for s in 0..ns - 1 {
            for k in 0..m - 1 { roh.push([idx(s, k), idx(s + 1, k), idx(s + 1, k + 1)]); roh.push([idx(s, k), idx(s + 1, k + 1), idx(s, k + 1)]); }
            // Deck zwischen Bb-Kante (k = m-1) und Stb-Kante (k = 0)
            roh.push([idx(s, m - 1), idx(s + 1, m - 1), idx(s + 1, 0)]); roh.push([idx(s, m - 1), idx(s + 1, 0), idx(s, 0)]);
        }
        // Spiegel und Bug: Faecher vom Mittelpunkt der Kontur
        for &s in &[0usize, ns - 1] {
            let (mut cy, mut cz) = (0.0, 0.0); for k in 0..m { let q = punkte[s * m + k]; cy += q[1]; cz += q[2]; }
            punkte.push([self.spanten[s].x, cy / m as f64, cz / m as f64]); let c = (punkte.len() - 1) as u32;
            for k in 0..m { roh.push([c, idx(s, k), idx(s, (k + 1) % m)]); }
        }
        // nach aussen ausrichten: Normale weg von einem Punkt im Inneren (Mitte des Spants, 10 % der Laenge nach innen versetzt)
        let (x0, x1) = (self.spanten[0].x, self.spanten[ns - 1].x);
        let dreiecke = roh.into_iter().filter_map(|d| {
            let (a, b, c) = (punkte[d[0] as usize], punkte[d[1] as usize], punkte[d[2] as usize]);
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]]; let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let nrm = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            if nrm.iter().map(|x| x * x).sum::<f64>() < 1e-18 { return None; }
            let mx = (a[0] + b[0] + c[0]) / 3.0;
            let si = self.spanten.iter().min_by(|p, q| (p.x - mx).abs().partial_cmp(&(q.x - mx).abs()).unwrap()).unwrap();
            let innen = [mx.clamp(x0 + 0.1 * (x1 - x0), x1 - 0.1 * (x1 - x0)), 0.0, 0.5 * (si.kiel_z() + si.deck_z())];
            let w = [(a[0] + b[0] + c[0]) / 3.0 - innen[0], (a[1] + b[1] + c[1]) / 3.0 - innen[1], (a[2] + b[2] + c[2]) / 3.0 - innen[2]];
            Some(if nrm[0] * w[0] + nrm[1] * w[1] + nrm[2] * w[2] < 0.0 { [d[0], d[2], d[1]] } else { d })
        }).collect();
        Netz { punkte, dreiecke }
    }
}

impl Netz {
    /// Eingeschlossenes Volumen (Divergenzsatz); positiv, wenn alle Dreiecke nach aussen zeigen
    pub fn volumen(&self) -> f64 {
        self.dreiecke.iter().map(|d| { let (a, b, c) = (self.punkte[d[0] as usize], self.punkte[d[1] as usize], self.punkte[d[2] as usize]);
            (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0 }).sum()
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
    #[test]
    fn netz_umschliesst_den_rumpf() {
        // Quader 10 x 4 x 2 (80 m3): gleichmaessig verteilte Konturpunkte schneiden die Ecken -> etwas weniger, mit 12 Punkten < 2 %.
        // Plaene: Netzvolumen = Rauminhalt bis Deck (Hydrostatik, exakte Polygone) auf 3 %. Positiv = alle Dreiecke zeigen nach aussen.
        let q = Rumpf::quader(10.0, 4.0, 2.0, 11).netz(12);
        assert!(q.volumen() > 0.0 && (q.volumen() / 80.0 - 1.0).abs() < 0.02, "{}", q.volumen());
        for id in ["motorboot_65", "feeder_140", "schlepper_asd_32", "segelyacht_15"] {
            let Ok(txt) = std::fs::read_to_string(format!("../Bootsplaene/daten/{id}.txt")) else { continue };
            let r = Rumpf::aus_plantext(&txt).unwrap(); let n = r.netz(24);
            let d = r.spanten.iter().fold(0.0f64, |m, s| m.max(s.deck_z()));
            let v = crate::hydrostatik::ruhig(&r, d + 1.0, r.laenge() / 2.0, 0.0, 0.0).volumen;
            println!("{id}: Netz {:.2} m3, Spanten {:.2} m3, {} Dreiecke", n.volumen(), v, n.dreiecke.len());
            assert!((n.volumen() / v - 1.0).abs() < 0.03);
        }
    }
}

