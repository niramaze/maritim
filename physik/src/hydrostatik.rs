//! Hydrostatik und Froude-Krylov-Näherung im Seegang durch Streifenintegration über die Spanten.
//!
//! Lage des Schiffs gegenüber dem Wasser (Planrahmen):
//! * `tiefgang`: Wasserspiegel über Basis bei x = `x_ref` (ohne Wellen)
//! * `trimm`: θ > 0 = buglastig (Bug tiefer), rad
//! * `kraengung`: φ > 0 = Steuerbord tiefer (SNAME-Rollwinkel), rad
//! Die Wasseroberfläche im Schiffsrahmen ist dann an jedem Spant die Gerade
//!   z_w(y) = (T + (x − x_ref)·tanθ + η(x,y)) / cosφ − y·tanφ        (Rotation um x, exakt)
//! η = Wellenhöhe am Ort (Erdrahmen, wird vom Aufrufer geliefert).
//! Der Auftrieb wirkt senkrecht im Erdrahmen; Momente werden um den Gewichtsschwerpunkt G gebildet.
//! Damit ergeben sich Gleichgewichts-Schwimmlage, GZ-Kurve (Hebelarmkurve) und die zeitabhängigen
//! Kräfte im Seegang (Froude-Krylov ohne Diffraktion; Diffraktion/Strahlung über Dämpfung/Zusatzmasse in schiff.rs).

use crate::geometrie::{Rumpf, Schnitt};
use crate::konst::G;

#[derive(Clone, Copy, Debug, Default)]
pub struct Eintauchung {
    /// verdrängtes Volumen m³
    pub volumen: f64,
    /// Auftriebsschwerpunkt im Schiffsrahmen (x, y, z)
    pub xb: f64,
    pub yb: f64,
    pub zb: f64,
    /// Wasserlinienfläche m² (Näherung über Spantbreiten)
    pub awl: f64,
    /// Flächenschwerpunkt der Wasserlinie (x)
    pub xf: f64,
    /// Trägheitsmoment der Wasserlinie quer (m⁴) und längs um xf
    pub it: f64,
    pub il: f64,
}

/// Eintauchung für eine Wasseroberfläche je Spant: f(x) → (a, b) mit z_w = a + b·y
pub fn eintauchung(r: &Rumpf, wl: impl Fn(f64) -> (f64, f64)) -> Eintauchung {
    eintauchung_ebene(r, |x| { let (a, b) = wl(x); (-b, 1.0, a) })
}

/// Wie oben, Wasseroberfläche je Spant als Halbebene ny·y + nz·z ≤ c (jede Lage)
pub fn eintauchung_ebene(r: &Rumpf, wl: impl Fn(f64) -> (f64, f64, f64)) -> Eintauchung {
    let n = r.spanten.len();
    let mut schnitte: Vec<(f64, Schnitt)> = Vec::with_capacity(n);
    for s in &r.spanten { let (ny, nz, c) = wl(s.x); schnitte.push((s.x, s.eingetaucht_ebene(ny, nz, c))); }
    let (mut v, mut mx, mut my, mut mz, mut aw, mut mwx, mut it) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..n - 1 {
        let (x0, s0) = schnitte[i];
        let (x1, s1) = schnitte[i + 1];
        let dx = x1 - x0;
        // Trapezregel; Momente mit Trapez über (A·x), (A·y), (A·z)
        v += 0.5 * (s0.flaeche + s1.flaeche) * dx;
        mx += 0.5 * (s0.flaeche * x0 + s1.flaeche * x1) * dx;
        my += 0.5 * (s0.flaeche * s0.ys + s1.flaeche * s1.ys) * dx;
        mz += 0.5 * (s0.flaeche * s0.zs + s1.flaeche * s1.zs) * dx;
        aw += 0.5 * (s0.breite_wl + s1.breite_wl) * dx;
        mwx += 0.5 * (s0.breite_wl * x0 + s1.breite_wl * x1) * dx;
        it += 0.5 * (s0.breite_wl.powi(3) + s1.breite_wl.powi(3)) / 12.0 * dx;
    }
    if v <= 1e-12 { return Eintauchung::default(); }
    let xf = if aw > 0.0 { mwx / aw } else { 0.0 };
    let mut il = 0.0;
    for i in 0..n - 1 {
        let (x0, s0) = schnitte[i];
        let (x1, s1) = schnitte[i + 1];
        il += 0.5 * (s0.breite_wl * (x0 - xf).powi(2) + s1.breite_wl * (x1 - xf).powi(2)) * (x1 - x0);
    }
    Eintauchung { volumen: v, xb: mx / v, yb: my / v, zb: mz / v, awl: aw, xf, it, il }
}

/// Ruhiges Wasser bei Tiefgang T (an x_ref), Trimm θ (Bug tiefer > 0), Krängung φ (Stb tiefer > 0)
pub fn ruhig(r: &Rumpf, t: f64, x_ref: f64, trimm: f64, kraengung: f64) -> Eintauchung {
    let (c, tf, tt) = (kraengung.cos(), kraengung.tan(), trimm.tan());
    eintauchung(r, |x| ((t + (x - x_ref) * tt) / c, -tf))
}

/// Kenngrössen bei aufrechter Lage ohne Trimm
#[derive(Clone, Copy, Debug)]
pub struct Kennwerte {
    pub volumen: f64,
    pub masse: f64,
    pub kb: f64,
    pub bm: f64,
    pub km: f64,
    pub lcb: f64,
    pub tpc: f64,
    pub mct: f64,
}

pub fn kennwerte(r: &Rumpf, t: f64, rho: f64) -> Kennwerte {
    let e = ruhig(r, t, 0.0, 0.0, 0.0);
    let bm = e.it / e.volumen;
    let bml = e.il / e.volumen;
    let l = r.laenge();
    Kennwerte { volumen: e.volumen, masse: e.volumen * rho, kb: e.zb, bm, km: e.zb + bm, lcb: e.xb, tpc: e.awl * rho / 100.0,
        mct: e.volumen * rho * bml / (100.0 * l) }
}

/// Tiefgang (an x_ref = L/2) und Trimm, bei denen Masse m (kg) mit Längsschwerpunkt lcg schwimmt (Krängung φ fest).
/// Newton-Verfahren in zwei Variablen mit numerischen Ableitungen. Rückgabe (T, θ, Eintauchung).
pub fn gleichgewicht(r: &Rumpf, rho: f64, m: f64, lcg: f64, kraengung: f64) -> (f64, f64, Eintauchung) {
    let x_ref = r.spanten[0].x + r.laenge() / 2.0;
    let v_soll = m / rho;
    let hoehe = r.spanten.iter().fold(0.0f64, |a, s| a.max(s.deck_z()));
    let (mut t, mut th) = (hoehe * 0.4, 0.0f64);
    let f = |t: f64, th: f64| {
        let e = ruhig(r, t, x_ref, th, kraengung);
        // Längsmoment: Auftriebsschwerpunkt muss senkrecht unter/über G liegen (im Erdrahmen):
        // horizontaler Abstand längs = (xb − lcg)·cosθ + (zb − zg)·sinθ; zg unbekannt → kleine Winkel: (xb − lcg)
        (e.volumen - v_soll, e.xb - lcg, e)
    };
    for _ in 0..60 {
        let (f1, f2, e) = f(t, th);
        if f1.abs() < v_soll * 1e-10 && f2.abs() < 1e-7 { return (t, th, e); }
        let (dt, dh) = (1e-5 * hoehe.max(1.0), 1e-6);
        let (a1, a2, _) = f(t + dt, th);
        let (b1, b2, _) = f(t, th + dh);
        let (j11, j12, j21, j22) = ((a1 - f1) / dt, (b1 - f1) / dh, (a2 - f2) / dt, (b2 - f2) / dh);
        let det = j11 * j22 - j12 * j21;
        if det.abs() < 1e-18 { break; }
        let mut st = (f1 * j22 - f2 * j12) / det;
        let mut sh = (j11 * f2 - j21 * f1) / det;
        // Dämpfung gegen Überschiessen
        let lim_t = hoehe * 0.2; if st.abs() > lim_t { st = st.signum() * lim_t; }
        if sh.abs() > 0.05 { sh = sh.signum() * 0.05; }
        t -= st; th -= sh;
        t = t.clamp(1e-4, hoehe * 1.5);
    }
    let (_, _, e) = f(t, th);
    (t, th, e)
}

/// Hebelarmkurve GZ(φ) für Masse m, Gewichtsschwerpunkt (lcg, kg über Basis), freie Trimmung.
/// GZ = horizontaler Abstand zwischen G und B im Erdrahmen, positiv = aufrichtend.
pub fn gz_kurve(r: &Rumpf, rho: f64, m: f64, lcg: f64, kg: f64, winkel_grad: &[f64]) -> Vec<(f64, f64)> {
    winkel_grad.iter().map(|&w| {
        let phi = w.to_radians();
        let (_, _, e) = gleichgewicht(r, rho, m, lcg, phi);
        // Rotation um x (Stb tiefer): y_w = y·cosφ − z·sinφ. Für G auf der Mittellinie: y_w(G) = −kg·sinφ
        let yw_b = e.yb * phi.cos() - e.zb * phi.sin();
        let yw_g = -kg * phi.sin();
        (w, yw_g - yw_b)
    }).collect()
}

/// Hydrostatische Rückstellkräfte im Seegang für eine Lage; liefert (Kraft nach oben N, Rollmoment um G Nm (+ = aufrichtend
/// gegen φ>0), Stampfmoment um G Nm (+ = hebt den Bug), Eintauchung)
pub fn kraefte(r: &Rumpf, rho: f64, t_ref: f64, x_ref: f64, trimm: f64, kraengung: f64, lcg: f64, kg: f64,
               welle: impl Fn(f64, f64) -> f64) -> (f64, f64, f64, Eintauchung) {
    // t_ref bezieht sich auf den Schwerpunkt: das Schiff dreht um G (Hoehe kg), nicht um den Kiel. Nur so ist die
    // Hydrostatik energieerhaltend; sonst gewinnt ein rollendes Schiff Energie.
    let (c, sf, ct, st) = (kraengung.cos(), kraengung.sin(), trimm.cos(), trimm.sin());
    let hy = 0.25 * r.breite();
    let e = eintauchung_ebene(r, |x| {
        // Wellenhoehe und Querneigung je Spant aus drei Punkten (Mitte, +-Viertelbreite): unempfindlich gegen kurze Krabbelwellen
        let (hp, h0, hm) = (welle(x, hy), welle(x, 0.0), welle(x, -hy));
        let hq = (hp - hm) / (2.0 * hy);
        // Hoehe eines Punktes ueber G: [(z-kg)*cos(phi) + y*sin(phi)]*cos(th) - (x-lcg)*sin(th). t_ref = Wasserstand ueber Basis bei x_ref
        // (hier muss x_ref = lcg uebergeben werden). Unter Wasser, wenn <= t_ref - kg + Welle + Querneigung*y_w.
        let h = t_ref - kg + (x - x_ref) * st + (hp + h0 + hm) / 3.0;
        let (ny, nz) = (sf * ct - hq * c, c * ct + hq * sf);
        (ny, nz, h + nz * kg)
    });
    let f = rho * G * e.volumen;
    // In der Welle wirkt der Auftrieb senkrecht zur Wasseroberflaeche (scheinbares Lot): Hebel gegen die Wellenneigung messen.
    // Flaeche nach Backbord ansteigend (sl > 0) entspricht einer Gleichlage mit phi > 0.
    let lr = r.laenge();
    let sl = (0..5).map(|i| { let x = x_ref + lr * (i as f64 - 2.0) / 6.0; (welle(x, hy) - welle(x, -hy)) / (2.0 * hy) }).sum::<f64>() / 5.0;
    let ph = kraengung - sl.atan();
    let yw_b = e.yb * ph.cos() - e.zb * ph.sin();
    let yw_g = -kg * ph.sin();
    let roll = f * (yw_g - yw_b);
    // Laengshebel des Auftriebs um G (Ableitung derselben Hoehenfunktion nach theta -> energieerhaltend)
    let hoch = (e.zb - kg) * c + e.yb * sf;
    let stampf = f * ((e.xb - lcg) * ct + hoch * st);
    (f, roll, stampf, e)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ponton_kennwerte_analytisch() {
        // Quader 100 × 20 × 10 m, T = 5 m: V = 10 000 m³, KB = 2,5, BM = B²/(12T) = 6,6667, LCB = 50
        let r = Rumpf::quader(100.0, 20.0, 10.0, 41);
        let k = kennwerte(&r, 5.0, 1025.0);
        assert!((k.volumen - 10_000.0).abs() < 1e-6, "V {}", k.volumen);
        assert!((k.kb - 2.5).abs() < 1e-9);
        assert!((k.bm - 400.0 / 60.0).abs() < 1e-9, "BM {}", k.bm);
        assert!((k.lcb - 50.0).abs() < 1e-9);
    }
    #[test]
    fn ponton_gleichgewicht_und_gz() {
        let r = Rumpf::quader(100.0, 20.0, 10.0, 41);
        let m = 10_000.0 * 1025.0;
        let (t, th, _) = gleichgewicht(&r, 1025.0, m, 50.0, 0.0);
        assert!((t - 5.0).abs() < 1e-6 && th.abs() < 1e-8, "T {t} θ {th}");
        // Wandseitige Formel: GZ = sinφ·(GM + ½·BM·tan²φ), gültig bis Deck eintaucht (tanφ < 0,5)
        let kg = 6.0;
        let gm = 2.5 + 400.0 / 60.0 - kg;
        for (w, gz) in gz_kurve(&r, 1025.0, m, 50.0, kg, &[5.0, 10.0, 20.0, 25.0]) {
            let p = w.to_radians();
            let soll = p.sin() * (gm + 0.5 * (400.0 / 60.0) * p.tan().powi(2));
            assert!((gz - soll).abs() < 1e-6, "φ {w}: GZ {gz} soll {soll}");
        }
    }
    #[test]
    fn trimm_durch_lastverschiebung() {
        // Ponton, G um 1 m nach vorn: Trimm t = Δ·Δx/MCT (MCT in t·m/cm) → θ = Δx·L/(BML·L) = Δx/BML
        let r = Rumpf::quader(100.0, 20.0, 10.0, 81);
        let m = 10_000.0 * 1025.0;
        let (_, th, _) = gleichgewicht(&r, 1025.0, m, 51.0, 0.0);
        let bml = 20.0 * 100f64.powi(3) / 12.0 / 10_000.0; // IL/V
        let soll = (1.0 / bml).atan();
        assert!((th - soll).abs() / soll < 0.01, "θ {th} soll {soll}");
    }
}
