//! Bug- und Heckwellen, Kielwasser, Schaumspur: echte Wellensimulation statt nachgebildeter Muster.
//!
//! Verfahren (lineare Tiefwasserwellen, spektral geloest): Auf einem 512 x 512-Gitter, das mit dem
//! eigenen Schiff mitfaehrt, werden Wasserhoehe h und Geschwindigkeitspotential phi gefuehrt. Jeder
//! Rumpf wirkt als Druckverteilung auf die Oberflaeche (p / rho = g * Tauchtiefe). Pro Bild:
//!   phi -= g * Tauchtiefe * dt                    (Druck der Ruempfe)
//!   FFT -> jede Wellenkomponente dreht exakt mit omega = sqrt(g k) weiter -> inverse FFT
//! Daraus entstehen von selbst, physikalisch richtig und abhaengig von der Geschwindigkeit:
//! Bugwelle, Heckwelle, Quer- und Schraegwellen im Kelvin-Keil (19,5 Grad), Absenkung unter dem
//! Rumpf, Ueberlagerung mehrerer Schiffe. Da jede Komponente exakt gedreht wird, ist das Verfahren
//! fuer jede Bildzeit stabil.
//!
//! Zwei getrennte Felder: "eigen" (Wellen des eigenen Schiffs) und "fremd" (Wellen der KI-Schiffe).
//! Die Grafik zeigt beide; die Physik des eigenen Bootes und der Tonnen spuert die fremden Wellen
//! (das eigene Boot reitet nicht auf seiner eigenen Absenkung).
//!
//! Schaum: entsteht im Schraubenwasser hinter dem Heck, an steilen/brechenden Wellen und am Bug,
//! bleibt an seiner Stelle im Wasser liegen, verlaeuft langsam und zerfaellt (Schaumspur).

use bevy::prelude::*;

use crate::boat::Boat;
use crate::ocean::{Ocean, G};
use crate::ocean_fft::{Fft, C};
use crate::traffic::AiShip;

/// Gitterpunkte je Seite (Zweierpotenz)
pub const WN: usize = 512;
/// Breite des Daempfungsrands (Zellen): Wellen laufen dort aus, statt auf der Gegenseite
/// wieder hereinzukommen
const SPONGE: usize = 28;

/// Ein Rumpf als Druckquelle.
#[derive(Clone, Copy)]
pub struct Hull {
    pub pos: Vec2,
    /// Vorausrichtung (x, z), normiert
    pub dir: Vec2,
    pub length: f32,
    pub beam: f32,
    /// wirksame Tauchtiefe (m)
    pub draft: f32,
    /// Fahrt voraus (m/s)
    pub speed: f32,
}

struct Field {
    h: Vec<f32>,
    phi: Vec<f32>,
    buf: Vec<C>,
    tmp: Vec<C>,
    /// noch nie eine Quelle: Feld ist leer, nichts zu rechnen
    quiet: bool,
}

impl Field {
    fn new() -> Self {
        Self { h: vec![0.0; WN * WN], phi: vec![0.0; WN * WN], buf: vec![C::default(); WN * WN], tmp: vec![C::default(); WN * WN], quiet: true }
    }
    fn clear(&mut self) {
        self.h.fill(0.0);
        self.phi.fill(0.0);
        self.quiet = true;
    }
}

pub struct WakeSim {
    /// Gitterweite (m)
    pub dx: f32,
    /// Weltzelle (Index) des Gitterpunkts (0, 0): Punkt (i, j) liegt bei ((origin + (i, j)) * dx)
    pub origin: IVec2,
    own: Field,
    others: Field,
    /// weisser Schaum (kurzlebig)
    pub foam: Vec<f32>,
    /// Luftblasen unter der Oberflaeche (tuerkis, lange sichtbar)
    pub bubbles: Vec<f32>,
    foam_tmp: Vec<f32>,
    fft: Fft,
    /// Daempfung je Gitterpunkt am Rand
    sponge: Vec<f32>,
    pub active: bool,
    /// Zellen unter einem Rumpf (dort entsteht kein Brecher-Schaum)
    under: Vec<bool>,
    /// Laenge/Breite des eigenen Rumpfs im letzten Schritt (Schiffswechsel erkennen)
    last_own: Vec2,
}

impl Default for WakeSim {
    fn default() -> Self {
        let mut sponge = vec![1.0f32; WN * WN];
        for j in 0..WN {
            for i in 0..WN {
                let d = i.min(j).min(WN - 1 - i).min(WN - 1 - j);
                if d < SPONGE {
                    let t = (SPONGE - d) as f32 / SPONGE as f32;
                    sponge[j * WN + i] = 1.0 - 0.12 * t * t;
                }
            }
        }
        Self {
            dx: 0.5,
            origin: IVec2::ZERO,
            own: Field::new(),
            others: Field::new(),
            foam: vec![0.0; WN * WN],
            bubbles: vec![0.0; WN * WN],
            foam_tmp: vec![0.0; WN * WN],
            fft: Fft::new(WN),
            sponge,
            active: false,
            under: vec![false; WN * WN],
            last_own: Vec2::ZERO,
        }
    }
}

fn threads() -> usize {
    // zwei Felder rechnen gleichzeitig: je die Haelfte der Kerne
    (std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4) / 2).clamp(1, 8)
}

/// Zeilen parallel transformieren (inverse Richtung, ohne Normierung).
fn fft_rows(fft: &Fft, d: &mut [C]) {
    std::thread::scope(|sc| {
        for chunk in d.chunks_mut(WN.div_ceil(threads()) * WN) {
            sc.spawn(move || {
                for row in chunk.chunks_exact_mut(WN) {
                    fft.run(row);
                }
            });
        }
    });
}

/// Transponieren in 32er-Bloecken (schont den Zwischenspeicher), parallel.
fn transpose(src: &[C], dst: &mut [C]) {
    const B: usize = 32;
    let rows = WN.div_ceil(threads()).next_multiple_of(B);
    std::thread::scope(|sc| {
        for (ci, chunk) in dst.chunks_mut(rows * WN).enumerate() {
            sc.spawn(move || {
                let j0 = ci * rows;
                let n = chunk.len() / WN;
                for jb in (0..n).step_by(B) {
                    for ib in (0..WN).step_by(B) {
                        for j in jb..(jb + B).min(n) {
                            for i in ib..ib + B {
                                chunk[j * WN + i] = src[i * WN + j0 + j];
                            }
                        }
                    }
                }
            });
        }
    });
}

impl WakeSim {
    /// Weltposition des Gitterpunkts (i, j)
    #[inline]
    fn world(&self, i: usize, j: usize) -> Vec2 {
        Vec2::new((self.origin.x + i as i32) as f32, (self.origin.y + j as i32) as f32) * self.dx
    }

    /// Kantenlaenge des Gitters (m)
    pub fn size(&self) -> f32 {
        WN as f32 * self.dx
    }

    /// Gitter auf neue Mitte verschieben (ganze Zellen), Neues mit 0 fuellen.
    fn recenter(&mut self, center: Vec2) {
        let c = IVec2::new((center.x / self.dx).round() as i32, (center.y / self.dx).round() as i32);
        let new_origin = c - IVec2::splat(WN as i32 / 2);
        let shift = new_origin - self.origin;
        if shift == IVec2::ZERO {
            return;
        }
        self.origin = new_origin;
        if shift.x.unsigned_abs() as usize >= WN || shift.y.unsigned_abs() as usize >= WN {
            self.own.clear();
            self.others.clear();
            self.foam.fill(0.0);
            self.bubbles.fill(0.0);
            return;
        }
        let mv = |v: &mut Vec<f32>, tmp: &mut Vec<f32>| {
            tmp.clear();
            tmp.resize(WN * WN, 0.0);
            for j in 0..WN {
                let sj = j as i32 + shift.y;
                if sj < 0 || sj >= WN as i32 {
                    continue;
                }
                for i in 0..WN {
                    let si = i as i32 + shift.x;
                    if si < 0 || si >= WN as i32 {
                        continue;
                    }
                    tmp[j * WN + i] = v[sj as usize * WN + si as usize];
                }
            }
            std::mem::swap(v, tmp);
        };
        let mut tmp = std::mem::take(&mut self.foam_tmp);
        mv(&mut self.own.h, &mut tmp);
        mv(&mut self.own.phi, &mut tmp);
        mv(&mut self.others.h, &mut tmp);
        mv(&mut self.others.phi, &mut tmp);
        mv(&mut self.foam, &mut tmp);
        mv(&mut self.bubbles, &mut tmp);
        self.foam_tmp = tmp;
    }

    /// Tauchtiefen-Profil eines Rumpfs: voll im Mittelschiff, Bug spitz, weiche Raender (2 Zellen).
    fn hull_depth(h: &Hull, p: Vec2, dx: f32) -> f32 {
        let rel = p - h.pos;
        let lz = rel.dot(h.dir); // voraus positiv
        let lx = rel.perp_dot(h.dir);
        let hl = h.length * 0.5;
        let soft = (dx * 1.5).max(h.beam * 0.12);
        if lz.abs() > hl + soft {
            return 0.0;
        }
        // 0 = Heck, 1 = Bug
        let t = ((lz / hl + 1.0) * 0.5).clamp(0.0, 1.0);
        let bow = ((t - 0.55) / 0.45).max(0.0);
        let hw = h.beam * 0.5 * (1.0 - bow * bow).max(0.02).sqrt();
        // Uebergang ganz innerhalb des Rumpfs: neben der Bordwand bleibt das Wasser auf Hoehe
        // (sonst laege das Schiff sichtbar in einer Mulde)
        let across = crate::ocean::smoothstep(hw, hw - 2.0 * soft, lx.abs());
        let along = crate::ocean::smoothstep(hl, hl - 2.0 * soft, lz.abs());
        // Rumpfquerschnitt: in der Mitte tief, zu den Seiten flacher
        let section = 1.0 - (lx / (hw + soft)).powi(2) * 0.5;
        h.draft * across * along * section.max(0.0)
    }

    /// Druck der Ruempfe. `settle`: statt Druck direkt die Ruhelage setzen (Absenkung = Tauchtiefe),
    /// damit ein neu eingesetztes Schiff keine Ringwellen aussendet. `under` markiert Rumpfzellen.
    fn apply_pressure(field: &mut Field, hulls: &[Hull], origin: IVec2, dx: f32, dt: f32, settle: bool, under: &mut [bool]) {
        for h in hulls {
            let r = h.length * 0.5 + h.beam + dx * 3.0;
            let i0 = (((h.pos.x - r) / dx).floor() as i32 - origin.x).clamp(0, WN as i32 - 1) as usize;
            let i1 = (((h.pos.x + r) / dx).ceil() as i32 - origin.x).clamp(0, WN as i32 - 1) as usize;
            let j0 = (((h.pos.y - r) / dx).floor() as i32 - origin.y).clamp(0, WN as i32 - 1) as usize;
            let j1 = (((h.pos.y + r) / dx).ceil() as i32 - origin.y).clamp(0, WN as i32 - 1) as usize;
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let p = Vec2::new((origin.x + i as i32) as f32, (origin.y + j as i32) as f32) * dx;
                    let d = Self::hull_depth(h, p, dx);
                    if d > 0.0 {
                        field.quiet = false;
                        if settle {
                            field.h[j * WN + i] = -d;
                        } else {
                            field.phi[j * WN + i] -= G * d * dt;
                        }
                        under[j * WN + i] = true;
                    }
                }
            }
        }
    }

    /// Ein Zeitschritt fuer ein Feld (spektral exakt). Im Spektrum bleibt das Feld transponiert
    /// (kx/kz vertauscht, omega haengt nur von |k| ab) - das spart zwei Umsortierungen.
    fn evolve(field: &mut Field, fft: &Fft, sponge: &[f32], dx: f32, dt: f32) {
        let _t = crate::profil::span("kw_wellen");
        if field.quiet {
            return;
        }
        let n = WN;
        let Field { h, phi, buf, tmp, .. } = field;
        // h + i phi -> Vorwaerts-FFT ueber konjugierte Inverse
        for ((c, h), p) in buf.iter_mut().zip(h.iter()).zip(phi.iter()) {
            *c = C::new(*h, -*p);
        }
        fft_rows(fft, buf);
        transpose(buf, tmp);
        fft_rows(fft, tmp);
        // Spektren trennen (h, phi reell), drehen, wieder zusammensetzen
        let dk = std::f32::consts::TAU / (n as f32 * dx);
        // Zaehigkeit: sehr kurze Wellen verschwinden in Sekunden, lange laufen weit
        let nu = 0.0025f32;
        let z: &[C] = tmp;
        let rows = n.div_ceil(threads());
        std::thread::scope(|sc| {
            for (ci, chunk) in buf.chunks_mut(rows * n).enumerate() {
                sc.spawn(move || {
                    for (r, row) in chunk.chunks_exact_mut(n).enumerate() {
                        let m = ci * rows + r;
                        let mm = if m < n / 2 { m as f32 } else { m as f32 - n as f32 };
                        let mi = (n - m) % n;
                        for (l, out) in row.iter_mut().enumerate() {
                            let ll = if l < n / 2 { l as f32 } else { l as f32 - n as f32 };
                            let li = (n - l) % n;
                            // tmp haelt conj(Z)
                            let zk = z[m * n + l].conj();
                            let zmk = z[mi * n + li];
                            // H = (Z(k) + conj Z(-k)) / 2 ; P = (Z(k) - conj Z(-k)) / (2i)
                            let hk = zk.add(zmk).scale(0.5);
                            let pk = zk.sub(zmk).scale(0.5);
                            let pk = C::new(pk.im, -pk.re);
                            let k = (ll * ll + mm * mm).sqrt() * dk;
                            let (h2, p2) = if k < 1e-6 {
                                (hk, C::default())
                            } else {
                                let w = (G * k).sqrt();
                                let (s, c) = (w * dt).sin_cos();
                                // exp(-x) fuer kleines x (x < 0,03)
                                let x = (nu * k * k + 0.01) * dt;
                                let damp = 1.0 / (1.0 + x + 0.5 * x * x);
                                (
                                    hk.scale(c).add(pk.scale(k / w * s)).scale(damp),
                                    hk.scale(-w / k * s).add(pk.scale(c)).scale(damp),
                                )
                            };
                            *out = h2.add(p2.i());
                        }
                    }
                });
            }
        });
        fft_rows(fft, buf);
        transpose(buf, tmp);
        fft_rows(fft, tmp);
        let norm = 1.0 / (n * n) as f32;
        for (k, c) in tmp.iter().enumerate() {
            let s = sponge[k] * norm;
            h[k] = c.re * s;
            phi[k] = c.im * s;
        }
    }

    /// Schaum: Entstehung, Verlaufen, Zerfall.
    fn update_foam(&mut self, hulls: &[Hull], dt: f32) {
    let _t = crate::profil::span("kw_schaum");
        // weisser Schaum zerfaellt in wenigen Sekunden, die Blasenspur bleibt lange
        let decay = (-dt / 2.5).exp();
        let n = WN;
        let dx = self.dx;
        // verlaufen (leichte Diffusion) und zerfallen
        self.foam_tmp.clear();
        self.foam_tmp.resize(n * n, 0.0);
        let diff = (dt * 0.25 / (dx * dx)).min(0.2);
        for j in 1..n - 1 {
            for i in 1..n - 1 {
                let k = j * n + i;
                let f = self.foam[k];
                let lap = self.foam[k - 1] + self.foam[k + 1] + self.foam[k - n] + self.foam[k + n] - 4.0 * f;
                self.foam_tmp[k] = (f + lap * diff) * decay;
            }
        }
        std::mem::swap(&mut self.foam, &mut self.foam_tmp);
        // brechende Wellen: sehr steile Flanken erzeugen Schaum
        for j in 1..n - 1 {
            for i in 1..n - 1 {
                let k = j * n + i;
                let h = |k: usize| self.own.h[k] + self.others.h[k];
                let gx = (h(k + 1) - h(k - 1)) / (2.0 * dx);
                let gz = (h(k + n) - h(k - n)) / (2.0 * dx);
                let steep = (gx * gx + gz * gz).sqrt();
                // erst wirklich brechende Kaemme (Steigung > ~25 Grad) schaeumen, nicht unter Ruempfen
                if steep > 0.45 && !self.under[k] {
                    self.foam[k] = (self.foam[k] + (steep - 0.45) * 4.0 * dt).min(1.0);
                }
            }
        }
        // Schraubenwasser hinter dem Heck und Gischt am Bug
        for hl in hulls {
            if hl.speed < 0.6 {
                continue;
            }
            let strength = (hl.speed / 7.0).min(1.0);
            let half = hl.length * 0.5;
            let wash_len = hl.beam * 1.5 + hl.speed * 0.35;
            let r = half + wash_len + hl.beam;
            let i0 = (((hl.pos.x - r) / dx).floor() as i32 - self.origin.x).clamp(0, n as i32 - 1) as usize;
            let i1 = (((hl.pos.x + r) / dx).ceil() as i32 - self.origin.x).clamp(0, n as i32 - 1) as usize;
            let j0 = (((hl.pos.y - r) / dx).floor() as i32 - self.origin.y).clamp(0, n as i32 - 1) as usize;
            let j1 = (((hl.pos.y + r) / dx).ceil() as i32 - self.origin.y).clamp(0, n as i32 - 1) as usize;
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let p = self.world(i, j);
                    let rel = p - hl.pos;
                    let lz = rel.dot(hl.dir);
                    let lx = rel.perp_dot(hl.dir).abs();
                    let k = j * n + i;
                    // hinter dem Spiegel: Breite waechst etwas nach hinten
                    let behind = -half - lz;
                    if behind > -hl.beam * 0.2 && behind < wash_len {
                        let w = hl.beam * (0.42 + 0.25 * behind.max(0.0) / wash_len);
                        if lx < w {
                            let edge = 1.0 - (lx / w).powi(2);
                            let along = 1.0 - (behind.max(0.0) / wash_len).powi(2);
                            self.foam[k] = self.foam[k].max(strength * edge * along * 0.95);
                        }
                    }
                    // Bug: Gischtsaum entlang der vorderen Wasserlinie (nur bei Fahrt)
                    let t = ((lz / half + 1.0) * 0.5).clamp(0.0, 1.0);
                    if t > 0.6 && lz < half + hl.beam * 0.3 {
                        let bow = ((t - 0.55) / 0.45).max(0.0);
                        let hw = hl.beam * 0.5 * (1.0 - bow * bow).max(0.02).sqrt();
                        let d = (lx - hw).abs();
                        if d < hl.beam * 0.25 + dx {
                            let a = (1.0 - d / (hl.beam * 0.25 + dx)) * strength * (t - 0.6) * 2.5;
                            self.foam[k] = self.foam[k].max(a.min(0.9));
                        }
                    }
                }
            }
        }
    }

    fn update_bubbles(&mut self, dt: f32) {
        let decay_b = (-dt / 25.0).exp();
        for (b, f) in self.bubbles.iter_mut().zip(&self.foam) {
            // nur kraeftiger Schaum (Schraubenwasser, Brecher) hinterlaesst eine Blasenspur
            *b = (*b * decay_b).max(((*f - 0.3) / 0.7).max(0.0));
        }
    }

    /// Ganzer Schritt: Gitter nachfuehren, Druck, Wellen, Schaum.
    pub fn step(&mut self, center: Vec2, dx: f32, own: &[Hull], others: &[Hull], dt: f32) {
        // Schiffswechsel: Rumpf springt in der Groesse -> neu einschwingen lassen
        let dims = own.first().map(|h| Vec2::new(h.length, h.beam)).unwrap_or(Vec2::ZERO);
        let jumped = (dims - self.last_own).abs().max_element() > 0.1 * dims.max_element().max(1.0);
        self.last_own = dims;
        if (dx - self.dx).abs() > 1e-3 || !self.active || jumped {
            self.dx = dx;
            self.origin = IVec2::new((center.x / dx).round() as i32, (center.y / dx).round() as i32) - IVec2::splat(WN as i32 / 2);
            self.own.clear();
            self.others.clear();
            self.foam.fill(0.0);
            self.bubbles.fill(0.0);
            self.active = true;
            // Ruhelage sofort setzen: kein "Hineinfallen" mit Ringwellen
            self.under.fill(false);
            Self::apply_pressure(&mut self.own, own, self.origin, self.dx, 0.0, true, &mut self.under);
            Self::apply_pressure(&mut self.others, others, self.origin, self.dx, 0.0, true, &mut self.under);
        }
        self.recenter(center);
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 {
            return;
        }
        self.under.fill(false);
        Self::apply_pressure(&mut self.own, own, self.origin, self.dx, dt, false, &mut self.under);
        Self::apply_pressure(&mut self.others, others, self.origin, self.dx, dt, false, &mut self.under);
        let (fft, sponge, dx) = (&self.fft, &self.sponge, self.dx);
        let (a, b) = (&mut self.own, &mut self.others);
        std::thread::scope(|sc| {
            sc.spawn(|| Self::evolve(a, fft, sponge, dx, dt));
            Self::evolve(b, fft, sponge, dx, dt);
        });
        let mut all: Vec<Hull> = own.to_vec();
        all.extend_from_slice(others);
        self.update_foam(&all, dt);
        self.update_bubbles(dt);
    }

    fn bilinear(&self, f: &[f32], x: f32, z: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        let u = x / self.dx - self.origin.x as f32;
        let v = z / self.dx - self.origin.y as f32;
        if u < 0.0 || v < 0.0 || u >= (WN - 1) as f32 || v >= (WN - 1) as f32 {
            return 0.0;
        }
        let (i, j) = (u as usize, v as usize);
        let (tx, tz) = (u - i as f32, v - j as f32);
        let k = j * WN + i;
        let top = f[k] + (f[k + 1] - f[k]) * tx;
        let bot = f[k + WN] + (f[k + WN + 1] - f[k + WN]) * tx;
        top + (bot - top) * tz
    }

    pub fn own_max(&self) -> f32 {
        self.own.h.iter().fold(0.0f32, |m, v| m.max(v.abs()))
    }

    /// Hoehe der fremden Wellen (fuer Physik des eigenen Bootes und der Tonnen).
    pub fn others_height(&self, x: f32, z: f32) -> f32 {
        self.bilinear(&self.others.h, x, z)
    }

    /// Fuer die Grafik: Gesamthoehe und Schaum je Gitterpunkt.
    pub fn texel(&self, k: usize) -> (f32, f32, f32) {
        (self.own.h[k] + self.others.h[k], self.foam[k], self.bubbles[k])
    }
}

/// Eigene Fahrt und KI-Schiffe als Druckquellen eintragen und die Simulation weiterrechnen.
pub fn step_wake(
    time: Res<Time>,
    mut ocean: ResMut<Ocean>,
    boat: Query<(&Transform, &Boat)>,
    ships: Query<&AiShip>,
    player: Res<crate::ships::PlayerShip>,
) {
    let _t = crate::profil::span("kielwasser");
    let Ok((tf, b)) = boat.single() else {
        return;
    };
    let dt = time.delta_secs();
    let f = tf.forward();
    let dir = Vec2::new(f.x, f.z).normalize_or(Vec2::NEG_Y);
    let pos = Vec2::new(tf.translation.x, tf.translation.z);
    let speed = Vec2::new(b.velocity.x, b.velocity.z).dot(dir);
    let (length, beam, draft) = player.current.as_ref().map(|t| (t.length, t.beam, t.draft)).unwrap_or((6.5, 2.4, 0.45));
    // Gleitboot: bei Fahrt hebt sich der Rumpf heraus (weniger Verdraengung, schmaler Abdruck)
    let planing = if length < 15.0 { crate::ocean::smoothstep(4.0, 10.0, speed) } else { 0.0 };
    let own = [Hull {
        pos,
        dir,
        length: length * (1.0 - planing * 0.25),
        beam,
        // Gleitboot: Druckspitze an der Spritzwurzel, wirksam tiefer als der Ruhetiefgang
        draft: draft * (1.0 + planing * 0.6),
        speed: speed.max(0.0),
    }];
    // Gitterweite nach Schiffsgroesse: das Motorboot braucht feine Zellen, ein Frachter nicht
    let dx = (length / 13.0).clamp(0.5, 3.0);
    let range = WN as f32 * dx * 0.5;
    let others: Vec<Hull> = ships
        .iter()
        .filter(|s| (s.pos() - pos).length() < range + s.length)
        .map(|s| Hull {
            pos: s.pos(),
            dir: Vec2::new(s.heading().sin(), -s.heading().cos()),
            length: s.length,
            beam: s.beam,
            draft: (s.length * 0.05).clamp(0.6, 8.0) * 0.8,
            speed: s.speed(),
        })
        .collect();
    ocean.wake.step(pos, dx, &own, &others, dt);
    if std::env::var("MARITIM_WAKE_DEBUG").is_ok() {
        let m = ocean.wake.own_max();
        info!("Kielwasser: v {speed:.1} m/s, max Hoehe {m:.2} m, dx {dx:.2}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Motorboot faehrt 30 s geradeaus: es muessen Wellen entstehen, die ueberwiegend im
    /// Kelvin-Keil hinter dem Heck liegen, und die Rumpfabsenkung muss etwa der Tauchtiefe entsprechen.
    /// Ein 60-m-Schiff faehrt in 30 m Abstand vorbei: die Physik muss dort Wellen spueren,
    /// das eigene (stehende) Boot darf dagegen nicht auf seiner eigenen Absenkung liegen.
    #[test]
    fn fremde_wellen_kommen_an() {
        let mut sim = WakeSim::default();
        let dt = 1.0 / 30.0;
        let dir = Vec2::new(0.0, -1.0);
        let own = Hull { pos: Vec2::ZERO, dir, length: 6.5, beam: 2.4, draft: 0.45, speed: 0.0 };
        let mut max = 0.0f32;
        for i in 0..900 {
            let z = 90.0 - i as f32 * dt * 6.0;
            let ship = Hull { pos: Vec2::new(30.0, z), dir, length: 60.0, beam: 10.0, draft: 2.4, speed: 6.0 };
            sim.step(Vec2::ZERO, 0.5, &[own], &[ship], dt);
            let h = sim.others_height(0.0, 0.0);
            if i == 0 {
                assert!(h.abs() < 0.02, "eigene Absenkung in den fremden Wellen: {h}");
            }
            max = max.max(h.abs());
        }
        println!("fremde Wellen am Boot: {max:.2} m");
        assert!(max > 0.05 && max < 1.5, "unplausibel: {max}");
    }

    #[test]
    fn kelvin_keil_entsteht() {
        keil(6.0, 6.5, 0.35, true);
    }

    #[test]
    #[ignore]
    fn kelvin_schnell() {
        keil(12.0, 4.9, 0.31, false);
    }

    fn keil(speed: f32, length: f32, draft: f32, check: bool) {
        let mut sim = WakeSim::default();
        let dt = 1.0 / 60.0;
        let mut pos = Vec2::ZERO;
        let dir = Vec2::new(0.0, -1.0);
        for _ in 0..(20.0 / dt) as usize {
            pos += dir * speed * dt;
            let hull = Hull { pos, dir, length, beam: 2.4, draft, speed };
            sim.step(pos, 0.5, &[hull], &[], dt);
        }
        let mut max_in = 0.0f32;
        let mut max_out = 0.0f32;
        let mut under = 0.0f32;
        for j in 0..WN {
            for i in 0..WN {
                let p = sim.world(i, j);
                let rel = p - pos;
                let behind = -rel.dot(dir) - 3.25;
                let side = rel.perp_dot(dir).abs();
                let h = sim.own.h[j * WN + i];
                if rel.length() < 0.5 {
                    under = h;
                }
                if behind > 10.0 && behind < 80.0 {
                    if side < behind * 0.36 + 2.0 {
                        max_in = max_in.max(h.abs());
                    } else if side > behind * 0.5 + 6.0 {
                        max_out = max_out.max(h.abs());
                    }
                }
            }
        }
        println!("v {speed}: Absenkung unter dem Rumpf {under:.3} m, Keil {max_in:.3} m, ausserhalb {max_out:.3} m");
        if !check {
            return;
        }
        assert!(max_in > 0.03, "keine Wellen im Keil: {max_in}");
        assert!(max_in > max_out * 2.0, "Wellen nicht im Kelvin-Keil: innen {max_in} aussen {max_out}");
        assert!(under < -0.1, "keine Absenkung unter dem Rumpf: {under}");
    }
}
