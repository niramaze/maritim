//! Anbindung der Schiffsphysik aus `physik/` (Lieferung vom Schullaptop) an das Spiel.
//!
//! Eingeschaltet mit MARITIM_PHYSIK=neu (bzw. `./starten.sh --physik-neu`); sonst gilt das alte Modell.
//! Koordinaten: Spiel x = Ost, -z = Nord, y = oben. Physik n/o = Nord/Ost, psi von Nord im Uhrzeigersinn,
//! zeta + = tiefer, phi + = Steuerbord tiefer, theta + = Bug tiefer. Gerechnet wird in f64, erst das
//! Transform ist f32. Hoehe ueber Wasser: Wasserspiegel - zeta (Wellen stecken schon in zeta).

use bevy::prelude::*;
use maritim_physik::{kollision, schiff, seegang, wasser};

use crate::coast::Coast;
use crate::ocean::Ocean;

pub fn plan_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("MARITIM_PHYSIK").is_ok_and(|v| v == "neu"))
}

macro_rules! plaene {
    ($($id:literal),* $(,)?) => {
        /// Plantext zu einer id (einkompiliert aus assets/plaene)
        pub fn plan_text(id: &str) -> Option<&'static str> {
            match id { $($id => Some(include_str!(concat!("../assets/plaene/", $id, ".txt"))),)* _ => None }
        }
        #[cfg(test)]
        const ALLE: &[&str] = &[$($id),*];
    };
}
plaene!(
    "motorboot_65", "schlepper_asd_32", "feeder_140", "produktentanker_183", "ropax_186", "raddampfer_59",
    "kursschiff_see_56", "zollkreuzer_28", "foerdefaehre_38", "fischkutter_20", "europaschiff_85",
);

/// Ostsee: brackig (Kieler Bucht etwa 16 g/kg)
fn umgebung() -> wasser::Umgebung {
    let mut w = wasser::Wasser::see(12.0);
    w.salz = 16.0;
    wasser::Umgebung { wasser: w, ..Default::default() }
}

pub fn schiff_aus_plan(id: &str) -> Option<schiff::Schiff> {
    match schiff::Schiff::aus_plan(plan_text(id)?, &umgebung()) {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!("Plan {id}: {e}");
            None
        }
    }
}

/// Halbspant: Punkte (halbe Breite, Hoehe ueber Basis) vom Kiel zur Deckskante, nach Bogenlaenge auf
/// `n` Punkte gebracht (die Punktzahl wechselt im Plan von Spant zu Spant).
pub fn spanten(id: &str, n: usize) -> Option<Vec<(f32, Vec<Vec2>)>> {
    let mut out = Vec::new();
    let mut drin = false;
    for z in plan_text(id)?.lines().map(str::trim) {
        if z.starts_with('[') {
            drin = z.starts_with("[spanten]");
            continue;
        }
        if !drin || z.is_empty() || z.starts_with('#') {
            continue;
        }
        let (x, rest) = z.split_once(';')?;
        let pts: Vec<Vec2> = rest
            .split_whitespace()
            .filter_map(|p| p.split_once(',').and_then(|(a, b)| Some(Vec2::new(a.parse().ok()?, b.parse().ok()?))))
            .collect();
        if pts.len() < 2 {
            continue;
        }
        let mut s = vec![0.0f32];
        for w in pts.windows(2) {
            s.push(s[s.len() - 1] + w[0].distance(w[1]).max(1e-5));
        }
        let total = s[s.len() - 1];
        let mut k = 0;
        let neu = (0..n)
            .map(|i| {
                let q = total * i as f32 / (n - 1) as f32;
                while k + 2 < s.len() && s[k + 1] < q {
                    k += 1;
                }
                pts[k].lerp(pts[k + 1], ((q - s[k]) / (s[k + 1] - s[k])).clamp(0.0, 1.0))
            })
            .collect();
        out.push((x.trim().parse().ok()?, neu));
    }
    (out.len() >= 2).then_some(out)
}

/// Rumpf als Mesh aus `rumpf.netz` (Physik): Planrahmen (x ab Heck, y Bb +, z ueber Basis) in
/// Modellachsen (x Stb, y oben, z achtern), Ursprung mittschiffs auf der Wasserlinie + `offset`.
/// Unterwasser (bis 10 cm ueber der Konstruktionswasserlinie) dunkles Antifouling, darueber weisses Gelcoat.
pub fn rumpf_netz(id: &str, offset: f32) -> Option<Mesh> {
    use bevy::render::mesh::{Indices, PrimitiveTopology};
    let s = schiff_aus_plan(id)?;
    let netz = s.rumpf.netz(24);
    let (l, t0) = (s.l as f32, s.t0 as f32);
    let pos: Vec<Vec3> = netz
        .punkte
        .iter()
        .map(|p| Vec3::new(-p[1] as f32, p[2] as f32 - t0 - offset, l * 0.5 - p[0] as f32))
        .collect();
    // glatte Normalen aus den Dreiecken
    let mut nrm = vec![Vec3::ZERO; pos.len()];
    for d in &netz.dreiecke {
        let [a, b, c] = d.map(|i| i as usize);
        let n = (pos[b] - pos[a]).cross(pos[c] - pos[a]);
        for i in [a, b, c] {
            nrm[i] += n;
        }
    }
    let weiss = Color::srgb(0.95, 0.95, 0.95).to_linear().to_f32_array();
    let unten = Color::srgb(0.2, 0.25, 0.4).to_linear().to_f32_array();
    let col: Vec<[f32; 4]> = netz.punkte.iter().map(|p| if (p[2] as f32) < t0 + 0.1 { unten } else { weiss }).collect();
    let idx: Vec<u32> = netz.dreiecke.iter().flat_map(|d| *d).collect();
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, bevy::render::render_asset::RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos.iter().map(|p| p.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm.iter().map(|n| n.normalize_or(Vec3::Y).to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
            .with_inserted_indices(Indices::U32(idx)),
    )
}

/// Deckskante (z Modell, halbe Breite, Hoehe) je Spant vom Heck zum Bug, wenn die neue Physik an ist
/// und der Plan vorliegt (gleiche Achsen wie `rumpf_netz`).
pub fn deckskante(id: &str, offset: f32) -> Option<Vec<(f32, f32, f32)>> {
    if !plan_on() || std::env::var("MARITIM_MOTORBOOT_ALT").is_ok() {
        return None;
    }
    let s = schiff_aus_plan(id)?;
    let (l, t0) = (s.l as f32, s.t0 as f32);
    Some(spanten(id, 24)?.iter().map(|(x, p)| (l * 0.5 - x, p[p.len() - 1].x, p[p.len() - 1].y - t0 - offset)).collect())
}

/// Wasseroberflaeche des Spiels fuer die Physik (fester Zeitstand innerhalb eines Bildes).
struct Feld<'a> {
    ocean: &'a Ocean,
    coast: &'a Coast,
    /// Wellendaempfung im Flachwasser, einmal am Schiff genommen (konstant ueber die Schiffslaenge)
    faktor: f32,
}

impl seegang::Wasserflaeche for Feld<'_> {
    fn hoehe(&self, n: f64, o: f64, _t: f64) -> f64 {
        (self.ocean.height(o as f32, -n as f32) * self.faktor) as f64
    }
    fn vertikal(&self, n: f64, o: f64, _t: f64) -> f64 {
        // offen: ohne die Wellen fremder Schiffe
        (self.ocean.vertical_velocity(o as f32, -n as f32) * self.coast.wave_factor(o as f32, -n as f32)) as f64
    }
    fn hoehe_tief(&self, n: f64, o: f64, _t: f64, z: f64) -> f64 {
        (self.ocean.height_deep(o as f32, -n as f32, z as f32) * self.faktor) as f64
    }
    fn hs(&self) -> f64 {
        (self.ocean.significant_height() * self.faktor) as f64
    }
    fn laufrichtung(&self) -> f64 {
        (self.ocean.wind_from_deg as f64 + 180.0).to_radians()
    }
}

/// Wind zum Seegang (Beaufort-Mittelwerte zur Douglas-Skala, Schaetzung).
fn wind_u10(sea_state: u8) -> f64 {
    [0.5, 2.0, 4.5, 7.5, 11.0, 15.0, 19.0][sea_state.min(6) as usize]
}

/// Lage des Modells aus der Physik (`lage_g`: Schwerpunkt G, Rollen, Nicken + = Bug hoch inkl.
/// Ruhetrimm, Gieren). Modellachsen: x Stb, y oben, z achtern; Ursprung mittschiffs auf der
/// Konstruktionswasserlinie (+ `offset` beim Motorboot-Modell).
pub fn pose(s: &schiff::Schiff, offset: f32, level: f32) -> Transform {
    let ([gn, go, gh], [roll, nick, gier]) = s.lage_g();
    let rot = Quat::from_rotation_y(-gier as f32) * Quat::from_rotation_x(nick as f32) * Quat::from_rotation_z(-roll as f32);
    let g_lokal = Vec3::new(0.0, (s.kg - s.t0) as f32 - offset, -(s.x_g() as f32));
    let g_welt = Vec3::new(go as f32, level + gh as f32, -gn as f32);
    Transform { translation: g_welt - rot * g_lokal, rotation: rot, ..default() }
}

/// Stroemung der Flussdaten (Pegelgefaelle) fuer die Physik: Bug und Heck einzeln abgefragt.
struct Strom<'a>(&'a Coast);

impl wasser::Stroemungsfeld for Strom<'_> {
    fn stroemung(&self, n: f64, o: f64) -> (f64, f64) {
        let c = self.0.current(o as f32, -n as f32);
        (-c.y as f64, c.x as f64)
    }
}

/// Wassertiefe je Punkt (Grund, Steine, Wracks; Land negativ) fuer die Grundberuehrung der Physik.
struct Tiefe<'a>(&'a Coast);

impl wasser::Tiefenfeld for Tiefe<'_> {
    fn tiefe(&self, n: f64, o: f64) -> f64 {
        let (x, z) = (o as f32, -n as f32);
        (self.0.water_level(x, z) - self.0.hard_height(x, z)) as f64
    }
}

pub struct PlanBoot {
    pub schiff: schiff::Schiff,
    /// Abstand Modellursprung - Wasserlinie (Motorboot-Modell: Ursprung liegt etwas hoeher)
    offset: f32,
    /// zuletzt gesetzte Lage; weicht das Transform ab, wurde das Boot von aussen versetzt
    letzte: Option<Transform>,
}

/// Lage der Physik -> Drehung im Spiel.
pub fn drehung(psi: f64, theta: f64, phi: f64) -> Quat {
    Quat::from_rotation_y(-psi as f32) * Quat::from_rotation_x(-theta as f32) * Quat::from_rotation_z(-phi as f32)
}

impl PlanBoot {
    pub fn neu(id: &str, offset: f32) -> Option<Box<Self>> {
        Some(Box::new(Self { schiff: schiff_aus_plan(id)?, offset, letzte: None }))
    }

    /// Ein Bild rechnen. Rueckgabe: Geschwindigkeit (Welt) und Drehraten (Bootsachsen).
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        tf: &mut Transform,
        ocean: &Ocean,
        coast: &Coast,
        outline: &[Vec3],
        (hebel, ruder, bug): (f32, f32, f32),
        dt: f32,
    ) -> (Vec3, Vec3) {
        let s = &mut self.schiff;
        let versetzt = self.letzte.is_none_or(|l| {
            // (verglichen wird die zuletzt gesetzte Lage, nicht der Ursprung der Physik)
            l.translation.distance(tf.translation) > 0.02 || l.rotation.angle_between(tf.rotation) > 0.01
        });
        if versetzt {
            let f = tf.forward();
            let z = &mut s.zustand;
            let (delta, t) = (z.delta.iter().map(|_| 0.0).collect(), z.t);
            *z = schiff::Zustand {
                n: -tf.translation.z as f64,
                o: tf.translation.x as f64,
                psi: (f.x as f64).atan2(-f.z as f64),
                delta,
                t,
                ..Default::default()
            };
            // Auf Land/ins Flache versetzt: Kiel auf den Grund stellen statt hinein (sonst startet der
            // Rumpf metertief im Boden; wie beim alten Modell, FEHLER.md Nr. 40/56)
            let (x, zz) = (tf.translation.x, tf.translation.z);
            let d = coast.water_level(x, zz) - coast.hard_height(x, zz);
            if (d as f64) < s.t0 {
                z.zeta = d as f64 - s.t0;
            }
        }
        let mut rest = dt.clamp(0.0, 0.1);
        while rest > 1e-6 {
            let h = rest.min(0.01);
            rest -= h;
            let z = &s.zustand;
            let (x, zz) = (z.o as f32, -z.n as f32);
            let rot = drehung(z.psi, 0.0, 0.0);
            let level = coast.water_level(x, zz);
            // flachste Stelle unter Bug, Mitte und Heck (Grund, Steine, Wracks), Mitte zaehlt immer
            let fwd = rot * Vec3::NEG_Z;
            let tiefe = [-0.42f32, 0.0, 0.42]
                .iter()
                .map(|k| {
                    let p = Vec3::new(x, 0.0, zz) + fwd * (*k * s.l as f32);
                    level - coast.hard_height(p.x, p.z)
                })
                // nur Punkte ueber Wasser: Land unter Bug/Heck (Kaimauer, Ufer) ist Sache der
                // Kollision, nicht der Wassertiefe - sonst hebt die Grundkraft das Schiff aus dem Wasser
                .filter(|d| *d > 0.0)
                .fold(f32::MAX, f32::min)
                .min(level - coast.hard_height(x, zz));
            let mut um = umgebung();
            um.tiefe = tiefe.max(0.05) as f64;
            let welt = schiff::Umwelt {
                umgebung: um,
                wind_u10: wind_u10(ocean.sea_state),
                wind_aus: (ocean.wind_from_deg as f64).to_radians(),
                wellen: None,
                ufer: f64::INFINITY,
                grund: Some(kollision::Grund::Sand),
            };
            // Molen, Stege, Dalben, Tonnen: Feder + Daempfung wie im alten Modell, mit der Masse skaliert
            let (mut fx, mut fy, mut mz) = (0.0f64, 0.0f64, 0.0f64);
            let m = s.masse;
            for p in outline {
                let r = rot * *p;
                if let Some((nrm, pen)) = coast.obstacle_push(Vec2::new(x + r.x, zz + r.z)) {
                    // Koerperrahmen: X voraus, Y Steuerbord
                    let (bx, by) = (-p.z as f64, p.x as f64);
                    let nb = rot.inverse() * Vec3::new(nrm.x, 0.0, nrm.y);
                    let (nx, ny) = (-nb.z as f64, nb.x as f64);
                    let (vx, vy) = (z.u - z.r * by, z.v + z.r * bx);
                    let vn = vx * nx + vy * ny;
                    let f = (m * (12.0 * pen as f64 - 1.5 * vn)).max(0.0);
                    let (tx, ty) = (vx - vn * nx, vy - vn * ny);
                    let (gx, gy) = (f * nx - 0.3 * m * tx, f * ny - 0.3 * m * ty);
                    fx += gx;
                    fy += gy;
                    mz += bx * gy - by * gx;
                }
            }
            s.extern_kraft = (fx, fy, mz);
            let steuer = schiff::Steuer {
                hebel: hebel as f64,
                // Hart Ruder = 35 Grad, + = Steuerbord
                ruder: ruder as f64 * 35f64.to_radians(),
                bugstrahl: bug as f64,
            };
            let feld = Feld { ocean, coast, faktor: coast.wave_factor(x, zz) };
            let felder = schiff::Felder { wellen: Some(&feld), stroemung: Some(&Strom(coast)), tiefe: Some(&Tiefe(coast)) };
            s.schritt_felder(h as f64, &steuer, &welt, &felder);
        }
        let z = &s.zustand;
        let level = coast.water_level(z.o as f32, -z.n as f32);
        *tf = pose(s, self.offset, level);
        self.letzte = Some(*tf);
        // MARITIM_FAHRT=1 und jeder Testlauf: jede Sekunde Fahrtwerte ausgeben (Probefahrten)
        if z.t.floor() != (z.t - dt as f64).floor() && (std::env::var("MARITIM_FAHRT").is_ok() || std::env::var("MARITIM_SCRIPT").is_ok()) {
            println!(
                "FAHRT {} tiefe {:.1} welle {:.2} kiel_unter_welle {:.2} t {:.0} kn {:.1} kurs {:.0} zeta {:.2} roll {:.1} stampf {:.1} grund {:.0} nass {:.2} stoer {}",
                s.name,
                coast.depth(tf.translation.x, tf.translation.z),
                ocean.height(tf.translation.x, tf.translation.z) * coast.wave_factor(tf.translation.x, tf.translation.z),
                // Kiel mittschiffs (Modell: Wasserlinie bei -offset, Kiel t0 darunter) gegen die Welle dort
                ocean.height(tf.translation.x, tf.translation.z) - (tf.translation.y - self.offset - s.t0 as f32 - coast.water_level(tf.translation.x, tf.translation.z)),
                z.t, s.anzeige.fahrt_grund / 0.5144, z.psi.to_degrees().rem_euclid(360.0), z.zeta,
                z.phi.to_degrees(), z.theta.to_degrees(), s.anzeige.grundkraft / 1000.0, s.nass, s.stoerungen
            );
        }
        let (c, sn) = (z.psi.cos(), z.psi.sin());
        let (vn, vo) = (z.u * c - z.v * sn, z.u * sn + z.v * c);
        (
            Vec3::new(vo as f32, -z.w as f32, -vn as f32),
            Vec3::new(-z.q as f32, -z.r as f32, -z.p as f32),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vorzeichen jeder Achse: Physik (Nord/Ost, Stb tiefer, Bug tiefer) gegen Bevy.
    #[test]
    fn drehsinn_stimmt() {
        let d = 0.2;
        // Kurs Ost: Bug zeigt nach +x
        let b = drehung(std::f64::consts::FRAC_PI_2, 0.0, 0.0) * Vec3::NEG_Z;
        assert!(b.x > 0.99, "{b}");
        // theta + = Bug tiefer, in jedem Kurs
        for psi in [0.0, 1.0, 3.0, 5.0] {
            assert!((drehung(psi, d, 0.0) * Vec3::NEG_Z).y < -0.1);
            // phi + = Steuerbord tiefer
            assert!((drehung(psi, 0.0, d) * Vec3::X).y < -0.1);
        }
    }

    /// Modellpunkt ueber `pose` muss genau dort landen, wo die Physik (`punkt_erde`) ihn sieht.
    #[test]
    fn lage_wie_physik() {
        let mut s = schiff_aus_plan("zollkreuzer_28").unwrap();
        let z = &mut s.zustand;
        (z.n, z.o, z.psi, z.zeta, z.phi, z.theta) = (120.0, -40.0, 0.7, 0.3, 0.25, -0.08);
        let tf = pose(&s, 0.0, 0.0);
        for (x, y, zb) in [(0.0, 0.0, 0.0), (28.0, 0.0, 3.4), (14.0, 3.1, 3.4), (5.0, -2.0, 1.0)] {
            let lokal = Vec3::new(-y as f32, (zb - s.t0) as f32, (s.l * 0.5 - x) as f32);
            let welt = tf.transform_point(lokal);
            let [n, o, h] = s.punkt_erde(x, y, zb);
            let soll = Vec3::new(o as f32, h as f32, -n as f32);
            assert!(welt.distance(soll) < 0.01, "Punkt ({x},{y},{zb}): Spiel {welt} Physik {soll}");
        }
    }

    /// Alle Plaene ergeben ein schwimmendes, aufrecht stabiles Schiff und einen Rumpf.
    #[test]
    fn plaene_lesbar() {
        for id in ALLE {
            let s = schiff_aus_plan(id).unwrap_or_else(|| panic!("{id}"));
            assert!(s.gm > 0.0, "{id}: GM {}", s.gm);
            assert!(s.t0 > 0.05 && s.t0 < s.d, "{id}: T {} D {}", s.t0, s.d);
            let sp = spanten(id, 24).unwrap();
            assert_eq!(sp.len(), 41, "{id}");
            assert!(sp.iter().all(|(_, p)| p.len() == 24));
            println!("{id}: L {:.1} B {:.2} T {:.2} Freibord {:.2} GM {:.2} Trimm {:.2} Grad", s.l, s.b, s.t0, s.d - s.t0, s.gm, s.th0.to_degrees());
        }
    }
}

#[cfg(test)]
mod suche {
    use super::*;

    /// Sucht einen Startpunkt fuer den Auflauf-Test: 3 m Wasser, in Fahrtrichtung binnen 60-150 m
    /// unter 0,2 m (Strand), ohne Mole/Steg dazwischen. Gibt goto-Werte aus.
    #[test]
    #[ignore]
    fn flache_stelle() {
        let coast = crate::coast::Coast::load_default().unwrap();
        let mut gefunden = 0;
        'aussen: for r in (1500..9000).step_by(100) {
            for k in 0..72 {
                let a = k as f32 * 5f32.to_radians();
                let p = Vec2::new(a.sin(), -a.cos()) * r as f32;
                let d0 = coast.depth(p.x, p.y);
                if !(2.5..3.5).contains(&d0) {
                    continue;
                }
                for h in 0..36 {
                    let kurs = h as f32 * 10f32.to_radians();
                    let dir = Vec2::new(kurs.sin(), -kurs.cos());
                    let mut ok = false;
                    let mut frei = true;
                    let mut vorher = d0;
                    for s in 1..30 {
                        let q = p + dir * (s as f32 * 5.0);
                        let d = coast.depth(q.x, q.y);
                        // Strand: gleichmaessig flacher (keine Mauer, keine Mole, kein Kai-Uferstreifen)
                        if coast.obstacle_push(q).is_some() || coast.walkway_near(q, 8.0) || d > vorher + 0.05 || vorher - d > 0.4 {
                            frei = false;
                            break;
                        }
                        vorher = d;
                        if coast.depth(q.x, q.y) < 0.2 && s >= 12 {
                            ok = true;
                            break;
                        }
                    }
                    if ok && frei {
                        let (lat, lon) = crate::geo::local_to_latlon(p.x, p.y);
                        println!("goto:{lat:.5},{lon:.5},{} (Tiefe {d0:.1}, r {r})", h * 10);
                        gefunden += 1;
                        if gefunden >= 3 {
                            break 'aussen;
                        }
                        continue 'aussen;
                    }
                }
            }
        }
        assert!(gefunden > 0);
    }
}
