//! Kollision, Fender, Grundberührung.
//!
//! * Stossimpuls (starre Körper in der Ebene, mit Zusatzmassen): j = −(1+e)·v_rel·n / (1/m₁ + 1/m₂ + (r₁×n)²/I₁ + (r₂×n)²/I₂)
//!   Reibung nach Coulomb, begrenzt auf μ·j. Effektive Massen: Längs m + m_x, quer m + m_y, Drehung I_z + J_z
//!   (Zusatzmassen nach Minorsky/Motora üblich: quer 0,4–1,0·m; hier aus dem Manövriermodell).
//! * Verformungsenergie nach Minorsky (1959), SI-Form: E [MJ] = 47,2·R_T + 32,7, R_T = Σ P·L·t (m³ zerstörtes Stahlvolumen)
//!   → R_T = (E − 32,7)/47,2. Unterhalb von 32,7 MJ ist die Formel nicht gültig; dort nur Beulen (Schätzung: Beultiefe ∝ √E).
//! * Gummifender (Zylinder): Kraft-Weg-Kennlinie progressiv F = F_r·(δ/δ_r)^1,6, Energieaufnahme E_r ≈ 0,35·F_r·δ_r
//!   (Form nach PIANC WG 33 / Herstellerkurven, **Schätzung**).
//! * Grundberührung: Federkraft k·Eindringung + Dämpfung, Reibung μ (Sand 0,35, Kies 0,45, Fels 0,55; Schätzungen nach
//!   Grundberührungs-Literatur, z. B. Simonsen 1997 Grössenordnung).

#[derive(Clone, Copy, Debug)]
pub struct Koerper2D {
    /// Massen (inkl. Zusatzmassen) längs, quer; Drehträgheit (inkl. J_z)
    pub m_x: f64, pub m_y: f64, pub i_z: f64,
    /// Lage des Schwerpunkts (Erdrahmen N, O) und Kurs ψ
    pub n: f64, pub o: f64, pub psi: f64,
    /// Geschwindigkeit des Schwerpunkts (Erdrahmen) und Drehrate
    pub vn: f64, pub vo: f64, pub r: f64,
}

impl Koerper2D {
    /// effektive inverse Masse in Richtung (cn, co) (Erdrahmen), berücksichtigt unterschiedliche Längs-/Quermassen
    fn inv_masse(&self, cn: f64, co: f64) -> f64 {
        let (c, s) = (self.psi.cos(), self.psi.sin());
        let lx = cn * c + co * s;     // Anteil längs
        let ly = -cn * s + co * c;    // Anteil quer
        lx * lx / self.m_x + ly * ly / self.m_y
    }
    pub fn geschw_punkt(&self, pn: f64, po: f64) -> (f64, f64) {
        let (rn, ro) = (pn - self.n, po - self.o);
        (self.vn - self.r * ro, self.vo + self.r * rn)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Stoss { pub impuls: f64, pub reib_impuls: f64, pub energie_verlust: f64, pub schaden_m3: f64, pub beule_m: f64 }

/// Stoss zweier Körper im Kontaktpunkt (Erdrahmen) mit Normale n (von Körper 2 zu Körper 1, Einheitsvektor).
/// Ändert die Geschwindigkeiten beider Körper. e: Stosszahl (Stahl auf Stahl 0,1–0,3; mit Fendern 0,5–0,7), mu: Reibung.
pub fn stoss(a: &mut Koerper2D, b: &mut Koerper2D, pn: f64, po: f64, nn: f64, no: f64, e: f64, mu: f64) -> Option<Stoss> {
    let (va_n, va_o) = a.geschw_punkt(pn, po);
    let (vb_n, vb_o) = b.geschw_punkt(pn, po);
    let (rel_n, rel_o) = (va_n - vb_n, va_o - vb_o);
    let vn = rel_n * nn + rel_o * no;
    if vn >= 0.0 { return None; }    // trennen sich bereits
    let e_vor = energie(a) + energie(b);
    let cross = |k: &Koerper2D, dn: f64, do_: f64| (pn - k.n) * do_ - (po - k.o) * dn;
    let k_n = a.inv_masse(nn, no) + b.inv_masse(nn, no) + cross(a, nn, no).powi(2) / a.i_z + cross(b, nn, no).powi(2) / b.i_z;
    let j = -(1.0 + e) * vn / k_n;
    // tangential
    let (tn, to) = (-no, nn);
    let vt = rel_n * tn + rel_o * to;
    let k_t = a.inv_masse(tn, to) + b.inv_masse(tn, to) + cross(a, tn, to).powi(2) / a.i_z + cross(b, tn, to).powi(2) / b.i_z;
    let jt = (-vt / k_t).clamp(-mu * j, mu * j);
    let (in_, io) = (j * nn + jt * tn, j * no + jt * to);
    anwenden(a, pn, po, in_, io);
    anwenden(b, pn, po, -in_, -io);
    let verlust = (e_vor - energie(a) - energie(b)).max(0.0);
    let mj = verlust / 1e6;
    let schaden = if mj > 32.7 { (mj - 32.7) / 47.2 } else { 0.0 };
    Some(Stoss { impuls: j, reib_impuls: jt, energie_verlust: verlust, schaden_m3: schaden, beule_m: 0.02 * mj.sqrt() })
}

fn anwenden(k: &mut Koerper2D, pn: f64, po: f64, in_: f64, io: f64) {
    let (c, s) = (k.psi.cos(), k.psi.sin());
    let (ix, iy) = (in_ * c + io * s, -in_ * s + io * c);
    let (dvx, dvy) = (ix / k.m_x, iy / k.m_y);
    k.vn += dvx * c - dvy * s;
    k.vo += dvx * s + dvy * c;
    k.r += ((pn - k.n) * io - (po - k.o) * in_) / k.i_z;
}

fn energie(k: &Koerper2D) -> f64 {
    let (c, s) = (k.psi.cos(), k.psi.sin());
    let (u, v) = (k.vn * c + k.vo * s, -k.vn * s + k.vo * c);
    0.5 * k.m_x * u * u + 0.5 * k.m_y * v * v + 0.5 * k.i_z * k.r * k.r
}

/// Fenderkraft (N) für Eindrückung δ (m), Nennkraft F_r bei Nennweg δ_r; mit Dämpfung c·δ̇ beim Eindrücken
pub fn fender(delta: f64, delta_dot: f64, f_r: f64, delta_r: f64) -> f64 {
    if delta <= 0.0 { return 0.0; }
    let d = delta.min(1.2 * delta_r);
    let f = f_r * (d / delta_r).powf(1.6) * if delta > delta_r { 1.0 + 20.0 * (delta - delta_r) / delta_r } else { 1.0 };
    let c = 0.1 * f_r / delta_r.max(0.05);
    (f + c * delta_dot.max(0.0)).max(0.0)
}

#[derive(Clone, Copy, Debug)]
pub enum Grund { Schlick, Sand, Kies, Fels }

impl Grund {
    pub fn reibung(&self) -> f64 { match self { Grund::Schlick => 0.15, Grund::Sand => 0.35, Grund::Kies => 0.45, Grund::Fels => 0.55 } }
    /// Bettungssteifigkeit N/m je m² Kontaktfläche (Schätzung)
    pub fn steifigkeit(&self) -> f64 { match self { Grund::Schlick => 2.0e5, Grund::Sand => 2.0e6, Grund::Kies => 5.0e6, Grund::Fels => 5.0e7 } }
}

/// Grundberührung: Normalkraft (N, nach oben) und Reibkraft (N, gegen Gleitgeschwindigkeit v_gleit) für Eindringung e (m) über Fläche a (m²)
pub fn grundkraft(g: Grund, eindringung: f64, flaeche: f64, w_ab: f64, v_gleit: f64) -> (f64, f64) {
    if eindringung <= 0.0 { return (0.0, 0.0); }
    let k = g.steifigkeit() * flaeche;
    // Grund federt nicht zurueck (Sand/Schlick verformt sich, Rumpf beult): beim Herausbewegen (w_ab < 0) wirkt die
    // Federkraft nur abgeschwaecht -> ein tief im Grund steckendes Schiff hebt sich langsam heraus statt geschleudert zu werden.
    // Kennwert 0,05 m/s Schaetzung.
    let f = if w_ab >= 0.0 { k * eindringung + 0.2 * (k * 1.0e6).sqrt() * w_ab } else { k * eindringung / (1.0 - w_ab / 0.05) }.max(0.0);
    let reib = -g.reibung() * f * (v_gleit / 0.05).tanh();
    (f, reib)
}

/// Kontakt zweier konvexer Umrisse (Erdrahmen, (N, O)): Trennachsenverfahren.
/// Rueckgabe: Kontaktpunkt (N, O), Normale von b nach a, Eindringtiefe.
pub fn kontakt(a: &[(f64, f64)], b: &[(f64, f64)]) -> Option<(f64, f64, f64, f64, f64)> {
    let mitte = |p: &[(f64, f64)]| { let k = p.len() as f64; (p.iter().map(|q| q.0).sum::<f64>() / k, p.iter().map(|q| q.1).sum::<f64>() / k) };
    let (ma, mb) = (mitte(a), mitte(b));
    let mut best = (f64::MAX, 0.0, 0.0);
    for p in [a, b] { for i in 0..p.len() {
        let (p0, p1) = (p[i], p[(i + 1) % p.len()]);
        let (ex, ey) = (p1.0 - p0.0, p1.1 - p0.1); let le = (ex * ex + ey * ey).sqrt(); if le < 1e-9 { continue; }
        let (mut nx, mut ny) = (-ey / le, ex / le);
        if (ma.0 - mb.0) * nx + (ma.1 - mb.1) * ny < 0.0 { nx = -nx; ny = -ny; }
        let amin = a.iter().map(|q| q.0 * nx + q.1 * ny).fold(f64::MAX, f64::min);
        let bmax = b.iter().map(|q| q.0 * nx + q.1 * ny).fold(f64::MIN, f64::max);
        let ov = bmax - amin;
        if ov <= 0.0 { return None; }
        if ov < best.0 { best = (ov, nx, ny); }
    } }
    let (ov, nx, ny) = best;
    // Kontaktbereich = Ecken im Ueberlappungsband, beidseits entlang der Tangente geschnitten
    let amin = a.iter().map(|q| q.0 * nx + q.1 * ny).fold(f64::MAX, f64::min);
    let bmax = b.iter().map(|q| q.0 * nx + q.1 * ny).fold(f64::MIN, f64::max);
    let band = |p: &[(f64, f64)], f: &dyn Fn(f64) -> bool| -> (f64, f64) { p.iter().filter(|q| f(q.0 * nx + q.1 * ny)).map(|q| -q.0 * ny + q.1 * nx).fold((f64::MAX, f64::MIN), |m, v| (m.0.min(v), m.1.max(v))) };
    let (a0, a1) = band(a, &|d| d <= amin + 0.1 + ov * 0.1);
    let (b0, b1) = band(b, &|d| d >= bmax - 0.1 - ov * 0.1);
    let (lo, hi) = (a0.max(b0), a1.min(b1));
    let tt = if lo <= hi { 0.5 * (lo + hi) } else if a1 - a0 < b1 - b0 { 0.5 * (a0 + a1) } else { 0.5 * (b0 + b1) };
    let dd = 0.5 * (amin + bmax);
    Some((dd * nx - tt * ny, dd * ny + tt * nx, nx, ny, ov))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn impuls_erhaltung_und_energie() {
        let mut a = Koerper2D { m_x: 2.0e6, m_y: 3.0e6, i_z: 1.0e9, n: 0.0, o: 0.0, psi: 0.0, vn: 3.0, vo: 0.0, r: 0.0 };
        let mut b = Koerper2D { m_x: 5.0e6, m_y: 8.0e6, i_z: 8.0e9, n: 60.0, o: 0.0, psi: std::f64::consts::FRAC_PI_2, vn: 0.0, vo: 0.0, r: 0.0 };
        // Frontal mittig: Normale von b nach a = (−1, 0); b trifft a quer (b dreht 90°, also seine Quermasse wirkt)
        let p0 = (a.m_x * a.vn + b.m_y * b.vn, 0.0);
        let s = stoss(&mut a, &mut b, 30.0, 0.0, -1.0, 0.0, 0.2, 0.0).unwrap();
        let p1 = a.m_x * a.vn + b.m_y * b.vn;
        assert!((p1 - p0.0).abs() / p0.0 < 1e-9, "Impulserhaltung");
        // relative Trenngeschwindigkeit = e·Annäherung
        assert!(((b.vn - a.vn) - 0.2 * 3.0).abs() < 1e-9, "Stosszahl");
        assert!(s.energie_verlust > 0.0);
    }
}
