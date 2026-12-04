//! Schiffskörper mit 6 Freiheitsgraden: führt alle Module zusammen. Aufbau direkt aus einer Maritim-Plandatei.
//!
//! Horizontalebene (u, v, r): Bewegungsgleichungen der MMG-Standardmethode (Schwerpunkt x_G vor Mitte),
//!   Kräfte relativ zum Wasser (Strömung), Rumpf nach Clarke + Querströmung, Widerstand nach Holtrop/Savitsky
//!   mit Flachwasserkorrektur (Lackenby), Propeller (B-Serie) + Diesel, Ruder (MMG), Querstrahl, Wind (Isherwood),
//!   Seegangs-Zusatzwiderstand (STAWAVE-1), Segel/Kiel.
//! Vertikal (Tauchen ζ, Rollen φ, Stampfen θ): Auftrieb durch Streifenintegration der echten Spanten in der
//!   momentanen Wasseroberfläche (inkl. Wellen) → Rückstellung, Krängung durch Wind/Ruder/Drehkreis, Seegangsbewegung.
//!   Zusatzmassen und Dämpfung (Schätzungen, siehe Konstanten unten):
//!   a33 = 0,8·m, a44 = 0,2·I_xx, a55 = 0,8·I_yy; Dämpfungsgrade ζ_33 = ζ_55 = 0,2, ζ_44 = 0,05 + quadratischer Anteil.
//!   Trägheitsradien k_xx = 0,40·B, k_yy = k_zz = 0,25·L (übliche Entwurfswerte, ITTC 7.5-02-07-04.1).
//! Squat (Barrass) senkt die Schwimmlage im Flachwasser ab; Grundberührung über Federmodell mit Reibung.

use crate::{antrieb, flachwasser, geometrie::Rumpf, hydrostatik, kollision, konst::*, manoever::ClarkeRumpf, propeller::Propeller,
    ruder::Ruder, seegang, segel, wasser::{Stroemungsfeld, Tiefenfeld, Umgebung}, widerstand, wind};
use std::collections::HashMap;

const A33: f64 = 0.8;
const A44: f64 = 0.2;
const A55: f64 = 0.8;
const ZETA33: f64 = 0.2;
const ZETA44: f64 = 0.05;
/// kleine, kantige Ruempfe daempfen staerker (Schaetzung)
const ZETA44_KLEIN: f64 = 0.12;
const ZETA55: f64 = 0.2;

/// Plandatei in Abschnitte zerlegen: Abschnitt → Liste von Zeilen
fn abschnitte(text: &str) -> HashMap<String, Vec<String>> {
    let mut m: HashMap<String, Vec<String>> = HashMap::new();
    let mut akt = String::new();
    for z in text.lines() {
        let t = z.trim();
        if t.starts_with('[') { akt = t.trim_start_matches('[').split(']').next().unwrap_or("").split_whitespace().next().unwrap_or("").to_string(); continue; }
        if t.is_empty() || t.starts_with('#') { continue; }
        m.entry(akt.clone()).or_default().push(t.to_string());
    }
    m
}
fn wert(m: &HashMap<String, Vec<String>>, ab: &str, key: &str) -> Option<String> {
    m.get(ab)?.iter().find_map(|z| { let (k, v) = z.split_once('=')?; if k.trim() == key { Some(v.trim().to_string()) } else { None } })
}
fn zahl(s: &str) -> Option<f64> {
    let t: String = s.chars().skip_while(|c| !(c.is_ascii_digit() || *c == '-')).take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-' || *c == ',').collect();
    t.replace(',', ".").parse().ok()
}

#[derive(Clone, Debug)]
pub enum Schub { Welle { prop: Propeller, y: f64, w: f64, t: f64, motor: antrieb::Diesel },
                 /// Aussenborder, Azimut, Voith-Schneider, Schaufelrad: Schubgerät mit Pfahlzug und Lenkbarkeit
                 Geraet { art: String, x: f64, y: f64, pfahlzug: f64, leistung: f64, lenkbar: bool, stellung: f64 } }

#[derive(Clone, Debug, Default)]
pub struct Zustand {
    pub n: f64, pub o: f64, pub psi: f64,
    pub u: f64, pub v: f64, pub r: f64,
    /// Einsinken gegenüber der Ruheschwimmlage (m, + = tiefer), Rollwinkel (+ = Stb tiefer), Stampfwinkel (+ = Bug tiefer)
    pub zeta: f64, pub phi: f64, pub theta: f64,
    pub w: f64, pub p: f64, pub q: f64,
    pub delta: Vec<f64>,
    pub t: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Steuer { pub ruder: f64, pub hebel: f64, pub bugstrahl: f64 }

#[derive(Clone, Debug, Default)]
pub struct Umwelt {
    pub umgebung: Umgebung,
    pub wind_u10: f64,
    /// Richtung, AUS der der Wind weht (rad, von Nord im Uhrzeigersinn)
    pub wind_aus: f64,
    pub wellen: Option<seegang::Wellenfeld>,
    /// Abstand zum Ufer (m, + = Stb-Seite, − = Bb-Seite, INFINITY = frei)
    pub ufer: f64,
    pub grund: Option<kollision::Grund>,
}

/// Ortsabhaengige Felder des Spiels (alle optional): Wasserflaeche, Stroemung, Tiefe
#[derive(Clone, Copy, Default)]
pub struct Felder<'a> {
    pub wellen: Option<&'a dyn seegang::Wasserflaeche>,
    pub stroemung: Option<&'a dyn Stroemungsfeld>,
    pub tiefe: Option<&'a dyn Tiefenfeld>,
}

/// Ergebnisse eines Schrittes (für Anzeige, Ton, Schadensmodell)
#[derive(Clone, Copy, Debug, Default)]
pub struct Anzeige { pub fahrt_wasser: f64, pub fahrt_grund: f64, pub drehzahl: f64, pub squat: f64, pub grundkraft: f64,
    pub windkraft_y: f64, pub tiefgang_mitte: f64, pub ruderkraft: f64 }

#[derive(Clone, Debug)]
pub struct Schiff {
    pub name: String,
    pub rumpf: Rumpf,
    pub l: f64, pub b: f64, pub d: f64, pub t0: f64, pub th0: f64, pub cb: f64,
    pub masse: f64, pub lcg: f64, pub kg: f64,
    pub ixx: f64, pub iyy: f64, pub izz: f64,
    pub rho: f64,
    pub clarke: ClarkeRumpf,
    pub mx: f64, pub my: f64, pub jz: f64,
    pub widerstand: Vec<(f64, f64)>,
    pub gleit: bool,
    /// Totholz/Skeg/Schaft des Aussenborders: (Flaeche m2, x im Koerperrahmen)
    pub flosse: (f64, f64),
    /// Aufkimmung des Bodens beim Schwerpunkt (rad), aus dem Spant bei lcg
    pub aufkimmung: f64,
    /// Anteil des eingetauchten Volumens (0 = in der Luft), und Zahl der abgefangenen ungueltigen Schritte
    pub nass: f64, pub stoerungen: u32,
    /// Eingedrungenes Wasser (m3), Rauminhalt des Rumpfs bis Deck (m3), wirksame Oeffnungsflaeche (m2, Schaetzung)
    pub wasser_innen: f64, pub raum: f64, pub oeffnung: f64,
    pub schub: Vec<Schub>,
    pub ruder: Vec<(Ruder, f64)>,
    pub bugstrahl_w: f64,
    pub isher: wind::IsherwoodSchiff, pub wind_z: f64,
    pub segel: Option<(segel::Flügel, f64, segel::Flügel)>,
    pub v_entwurf: f64,
    pub awl: f64, pub gm: f64, pub gml: f64,
    pub zustand: Zustand,
    pub anzeige: Anzeige,
    /// externe Kräfte für den nächsten Schritt (Körperrahmen X, Y, N) – z. B. Fender, Schlepper
    pub extern_kraft: (f64, f64, f64),
    /// Groesste Kiel-Eindringung in den Grund im vorigen Teilschritt (m), um Spruenge zu erkennen
    grund_e_alt: f64,
}

impl Schiff {
    /// Schiff aus Plandatei (`Bootsplaene/daten/<id>.txt`) aufbauen
    pub fn aus_plan(text: &str, umgebung: &Umgebung) -> Result<Self, String> {
        let a = abschnitte(text);
        let rumpf = Rumpf::aus_plantext(text).ok_or("keine Spanten")?;
        let f = |ab: &str, k: &str| wert(&a, ab, k).and_then(|s| zahl(&s));
        let name = text.lines().next().unwrap_or("").trim_start_matches('#').trim().to_string();
        let l = rumpf.laenge(); let b = rumpf.breite();
        let d = f("haupt", "seitenhoehe").unwrap_or(b * 0.5);
        let rho = umgebung.wasser.dichte();
        let masse = f("gewichte", "summe_t").map(|t| t * 1000.0).ok_or("summe_t fehlt")?;
        let lcg = f("gewichte", "lcg").unwrap_or(l / 2.0);
        let kg = f("gewichte", "kg_gewichtsliste").unwrap_or(d * 0.6);
        let (t0, th0, e) = hydrostatik::gleichgewicht(&rumpf, rho, masse, lcg, 0.0);
        let cb = e.volumen / (l * b * t0.max(0.01));
        let kw = hydrostatik::kennwerte(&rumpf, t0, rho);
        let gm = kw.km - kg;
        let ee = hydrostatik::ruhig(&rumpf, t0, l / 2.0, 0.0, 0.0);
        // Vollaufen: Rauminhalt bis Deck; Oeffnungen (Cockpit, Luken, Lueftung) als Flaeche geschaetzt:
        // offene Boote (L < 12 m) 0,05*L*B, gedeckte Schiffe 0,002*L*B (Schaetzung, keine Quelle)
        let raum = hydrostatik::ruhig(&rumpf, d, l / 2.0, 0.0, 0.0).volumen;
        let oeffnung = if l < 12.0 { 0.05 } else { 0.002 } * l * b;
        let gml = ee.il / ee.volumen + ee.zb - kg;
        let (ixx, iyy) = (masse * (0.40 * b).powi(2), masse * (0.25 * l).powi(2));
        // Querströmung: Tiefgang je Streifen aus den Spanten
        let st: Vec<f64> = (0..20).map(|i| {
            let x = l * (i as f64 + 0.5) / 20.0;
            let s = rumpf.spanten.iter().min_by(|p, q| (p.x - x).abs().partial_cmp(&(q.x - x).abs()).unwrap()).unwrap();
            (t0 - s.kiel_z()).max(0.02)
        }).collect();
        let clarke = ClarkeRumpf::neu(l, b, t0, cb.clamp(0.3, 0.9), Some(st));
        let (mx, my, jz) = clarke.zusatzmassen(rho, masse);
        // Kursstabilitaet: Clarke gilt fuer grosse Schiffe ohne ausgepraegtes Totholz. Kleinfahrzeuge (L < 40 m) haben Skeg, Kiel
        // oder Aussenborderschaft; Flaeche = 0,04..0,30*L*T, kleinste mit positivem Stabilitaetskriterium
        // Y_v(N_r - m x_G u) - N_v(Y_r - (m+m_x) u) > 0 samt 20 % Reserve (Schaetzung). Grosse Schiffe bleiben unveraendert.
        let x_fl = -0.42 * l; let mut a_fl = 0.0;
        if l < 40.0 { for i in 0..=26 {
            a_fl = (0.04 + 0.01 * i as f64) * l * t0;
            let (yv, yr, nv, nr) = clarke.linear(rho);
            let f = 0.5 * rho * a_fl * segel::helmbold((2.0 * t0 * t0 / a_fl).max(0.3));
            let (yv, yr, nv, nr) = (yv - f, yr - f * x_fl, nv - f * x_fl, nr - f * x_fl * x_fl);
            let links = yv * (nr - masse * (lcg - l / 2.0)); let rechts = nv * (yr - masse - mx);
            if links > 1.2 * rechts { break; }
        } }
        let flosse = (a_fl, x_fl);
        // Aufkimmung: mittlere Bodenneigung vom Kiel bis 40 % der halben Breite, Spant beim Schwerpunkt
        let aufkimmung = { let s = rumpf.spanten.iter().min_by(|p, q| (p.x - lcg).abs().partial_cmp(&(q.x - lcg).abs()).unwrap()).unwrap();
            let y1 = 0.4 * s.halbbreite_max(); let n = s.poly.len(); let mut zb = f64::MAX;
            for i in 0..n { let (p, q) = (s.poly[i], s.poly[(i + 1) % n]); if (p.0 - y1) * (q.0 - y1) <= 0.0 && (q.0 - p.0).abs() > 1e-12 { zb = zb.min(p.1 + (y1 - p.0) / (q.0 - p.0) * (q.1 - p.1)); } }
            if zb < f64::MAX && y1 > 1e-6 { ((zb - s.kiel_z()) / y1).atan().max(0.0) } else { 0.0 } };
        // Entwurfsgeschwindigkeit
        let v_entwurf = a.get("haupt").and_then(|z| z.iter().find(|s| s.starts_with("daten.Geschwindigkeit") || s.starts_with("daten.Höchstgeschwindigkeit")).cloned())
            .and_then(|s| { let v = s.split_once('=')?.1.to_string(); let n = zahl(&v)?; let p_kn = v.find("kn").unwrap_or(usize::MAX); let p_km = v.find("km/h").unwrap_or(usize::MAX);
                Some(if p_km < p_kn { n / 3.6 } else { n * KNOTEN }) })
            .unwrap_or((G * l).sqrt() * 0.25);
        let gleit = wert(&a, "rumpfdetail", "gleitrumpf").map(|s| s == "true").unwrap_or(false)
            || v_entwurf / (G * l).sqrt() > 0.8;   // Entwurf jenseits Fn 0,8 ist nur gleitend erreichbar
        let nu = umgebung.wasser.zaehigkeit();
        // Widerstandskurve
        let s_benetzt = l * (2.0 * t0 + b) * (0.453 + 0.4425 * cb.clamp(0.3, 0.9) + 0.3696 * (ee.awl / (l * b)) - 0.2862 * 0.9 - 0.003467 * b / t0.max(0.05)).max(0.4);
        let cm = if cb > 0.7 { 0.98 } else { 0.90 };
        // Holtrop gilt fuer 0,55 <= Cp <= 0,85. Voellere Ruempfe (Rheinschiffe) werden fuer die Formel auf Cp = 0,85 begrenzt
        // (Extrapolation, unsicher; ausserhalb werden Wurzeln negativ -> NaN). lcb ebenso auf +-5 % begrenzt.
        let vol_h = e.volumen.min(0.85 * cm * l * b * t0);
        let hol = widerstand::HoltropEingabe { l, b, tf: t0, ta: t0, vol: vol_h, lcb: ((e.xb - l / 2.0) / l * 100.0).clamp(-5.0, 5.0),
            abt: if l > 80.0 { 0.08 * b * t0 } else { 0.0 }, hb: 0.4 * t0, cm, cwp: (ee.awl / (l * b)).clamp(0.5, 0.95),
            at: if gleit || l < 30.0 { 0.6 * b * t0 * 0.5 } else { 0.0 }, s_app: 0.02 * l * t0, k2_app: 1.5, c_stern: 0.0, s: Some(s_benetzt), rho, nu };
        let v_max = (v_entwurf * 1.6).max(3.0);
        let widerstand: Vec<(f64, f64)> = (0..=120).map(|i| {
            let v = v_max * i as f64 / 120.0;
            if v < 1e-6 { return (0.0, 0.0); }
            let fnr = v / (G * l).sqrt();
            let einfach = widerstand::verdraenger_einfach(v, l, s_benetzt, e.volumen, rho, nu);
            // Holtrop gilt fuer L/B >= 3,9; gedrungene Ruempfe (Schlepper, Arbeitsboote): groesserer der beiden Werte
            let verdr = if l >= 20.0 && l / b < 3.9 { widerstand::holtrop_1984(&hol, v).rtotal.max(einfach) } else if l >= 20.0 && (0.4..=0.9).contains(&cb) { widerstand::holtrop_1984(&hol, v).rtotal } else { widerstand::verdraenger_einfach(v, l, s_benetzt, e.volumen, rho, nu) };
            // Uebergangsbereich vor dem Gleiten: Holtrop und die einfache Schaetzkurve gelten dort nicht; Buckelwiderstand auf
            // 0,16 * Gewicht begrenzt (Schaetzung, uebliche Groessenordnung 0,10-0,18)
            let verdr = if gleit && fnr > 0.35 { verdr.min(0.16 * masse * G) } else { verdr };
            let r = if gleit && fnr > 0.45 {
                let sv = widerstand::savitsky(masse, v, 0.8 * b, 18.0, lcg, rho, nu).map(|s| s.0);
                match sv { Some(rs) => { let f = ((fnr - 0.45) / 0.35).clamp(0.0, 1.0); verdr * (1.0 - f) + rs * f }, None => verdr }
            } else { verdr };
            (v, r)
        }).collect();
        if let Some((v, _)) = widerstand.iter().find(|p| !p.1.is_finite()) { return Err(format!("Widerstand bei {v} m/s nicht endlich")); }
        // Antrieb
        let p_kw = f("antrieb", "leistung_kw").unwrap_or(0.0);
        let maschinen = f("antrieb", "maschinen").unwrap_or(1.0);
        let mut schub = Vec::new();
        let organe: Vec<(String, f64, f64)> = a.get("antrieb").map(|z| z.iter().filter(|s| s.starts_with("antriebsorgan")).filter_map(|s| {
            let teile: Vec<&str> = s.split(';').map(|t| t.trim()).collect();
            let art = teile.first()?.split('=').nth(1)?.trim().to_string();
            let x = teile.iter().find(|t| t.starts_with("x "))?.trim_start_matches("x ").trim().parse().ok()?;
            let r = teile.iter().find(|t| t.starts_with("r ")).and_then(|t| t.trim_start_matches("r ").trim().parse().ok()).unwrap_or(0.0);
            Some((art, x, r))
        }).collect()).unwrap_or_default();
        if p_kw > 0.0 {
            let prop_org = organe.iter().find(|o| o.0 == "prop");
            if let Some(&(_, xp, rp)) = prop_org {
                let n_wellen = if maschinen >= 2.0 && l > 10.0 { 2 } else { 1 };
                let dp = (2.0 * rp).max(0.2);
                let res = widerstand::holtrop_1982(&hol, v_entwurf);
                let (w, tt, _) = if n_wellen == 1 && l > 30.0 { widerstand::propulsion_einschrauber(&hol, &res, dp, 0.55) } else if l > 30.0 { widerstand::propulsion_zweischrauber(&hol, &res, dp, 1.0) } else { (0.08, 0.08, 1.0) };
                if !w.is_finite() || !tt.is_finite() { return Err("Propulsionsziffern nicht endlich".into()); }
                let (w, tt) = (w.clamp(0.02, 0.45), tt.clamp(0.02, 0.3));
                let p_welle = p_kw * 1000.0 / n_wellen as f64;
                // Steigung und Nenndrehzahl je Schiff auslegen (Leistung bei Entwurfsfahrt, Wellenwirkungsgrad 0,99)
                let (prop, n_nenn) = Propeller::auslegen(dp, 0.65, 4.0, rho, 0.99 * p_welle, v_entwurf * (1.0 - w));
                let _ = xp;
                for k in 0..n_wellen {
                    let y = if n_wellen == 1 { 0.0 } else if k == 0 { -0.22 * b } else { 0.22 * b };
                    schub.push(Schub::Welle { prop, y, w, t: tt, motor: antrieb::Diesel::neu(p_welle, n_nenn, None, if l > 60.0 { antrieb::Umsteuern::Direkt } else { antrieb::Umsteuern::Wendegetriebe }) });
                }
            } else {
                // Schubgeräte: Pfahlzug nach Strahltheorie T = (2ρ·A·(η·P)²)^(1/3), η = 0,75 (Gütegrad, Schätzung)
                let geraete: Vec<&(String, f64, f64)> = organe.iter().filter(|o| o.0 != "prop").collect();
                // Azimut/Aussenborder stehen im Plan einmal, bei zwei Maschinen sind es zwei
                let mut liste: Vec<(String, f64, f64)> = geraete.iter().map(|g| (*g).clone()).collect();
                if liste.len() == 1 && maschinen >= 2.0 { liste.push(liste[0].clone()); }
                let n_g = liste.len().max(1) as f64;
                for (i, g) in liste.iter().enumerate() {
                    let dd = if g.2 > 0.0 && g.0 != "paddle" { 2.0 * g.2 } else if g.0 == "outboard" { 0.38 } else if g.0 == "vsp" { 0.12 * b } else { (0.08 * b).max(0.3) };
                    // Schaufelraeder: 2 Raeder, je 2 eingetauchte Schaufeln 2,6 x 0,6 m (Plan)
                    let area = if g.0 == "paddle" { 6.2 } else { PI * dd * dd / 4.0 };
                    let p = p_kw * 1000.0 / n_g;
                    let pfahl = (2.0 * rho * area * (if g.0 == "paddle" { 0.5 } else { 0.75 } * p).powi(2)).cbrt();
                    let x = g.1 - l / 2.0;
                    let y = if liste.len() == 2 && (liste[0].1 - liste[1].1).abs() < 0.1 { if i == 0 { -0.25 * b } else { 0.25 * b } } else { 0.0 };
                    schub.push(Schub::Geraet { art: g.0.clone(), x, y, pfahlzug: pfahl, leistung: p, lenkbar: g.0 != "paddle", stellung: 0.0 });
                }
            }
        }
        // Ruder aus den Anhängen (JSON-Zeilen)
        let mut ruder = Vec::new();
        if let Some(z) = a.get("anhaenge") { for s in z { if s.contains("\"k\":\"rudder\"") {
            let g = |k: &str| s.split(&format!("\"{k}\":")).nth(1).and_then(|r| zahl(r.split(',').next().unwrap_or("")));
            let (x, c, z0, z1) = (g("x").unwrap_or(1.0), g("c").unwrap_or(0.3), g("z0").unwrap_or(-0.3), g("z1").unwrap_or(0.3));
            let h = (z1 - z0).abs().max(0.1);
            let r = Ruder { flaeche: c * h, hoehe: h, x_r: x - l / 2.0, t_r: 0.3, a_h: 0.25, x_h: -0.45 * l, gamma_minus: 0.4, gamma_plus: 0.6, l_r_dash: -0.7,
                epsilon: 1.05, kappa: 0.5, alpha_stall: 35f64.to_radians(), delta_max: 35f64.to_radians(), rate: if l > 30.0 { 2.5f64.to_radians() } else { 15f64.to_radians() }, f_alpha_fest: None };
            let wellen_y: Vec<f64> = schub.iter().filter_map(|s| if let Schub::Welle { y, .. } = s { Some(*y) } else { None }).collect();
            if wellen_y.len() >= 2 { for y in wellen_y { ruder.push((r, y)); } } else { ruder.push((r, 0.0)); }
        } } }
        let bugstrahl_w = if l > 15.0 { (0.06 * p_kw * 1000.0).clamp(20_000.0, 2_500_000.0) } else { 0.0 };
        // Wind: Flächen aus den Aufbauten
        let fb = (d - t0).max(0.1);
        let (mut al, mut af, mut ass, mut mz, mut mxs) = (l * fb, b * fb, 0.0, l * fb * (fb / 2.0), l * fb * (l / 2.0));
        if let Some(z) = a.get("aufbauten") { for s in z {
            let t: Vec<&str> = s.split(';').collect(); if t.len() < 3 { continue; }
            let k: Vec<f64> = t[1].split_whitespace().filter_map(|x| x.parse().ok()).collect(); if k.len() < 4 { continue; }
            let hw = zahl(t[2]).unwrap_or(b / 2.0).min(b / 2.0);
            let (lx, h) = ((k[1] - k[0]).max(0.0), (k[3] - k[2]).max(0.0));
            if h < 0.15 { continue; }
            al += lx * h; ass += lx * h; af += 2.0 * hw * h * 0.5;
            mz += lx * h * ((k[2] + k[3]) / 2.0 - t0); mxs += lx * h * (k[0] + k[1]) / 2.0;
        } }
        let wind_z = t0 + mz / al;   // über Basis
        let isher = wind::IsherwoodSchiff { loa: l, b, a_l: al, a_f: af, a_ss: ass.max(1e-3), s: 2.0 * l + 2.0 * (al / l), c: l - mxs / al, m: 1.0 };
        // Segel (Segelyacht)
        let segel = if name.contains("Segel") {
            let fin = a.get("anhaenge").and_then(|z| z.iter().find(|s| s.contains("\"k\":\"fin\"")).cloned());
            let (c, dd) = fin.map(|s| { let g = |k: &str| s.split(&format!("\"{k}\":")).nth(1).and_then(|r| zahl(r.split(',').next().unwrap_or(""))); (g("c").unwrap_or(1.2), g("d").unwrap_or(1.8)) }).unwrap_or((1.2, 1.8));
            Some((segel::Flügel { flaeche: 115.0, ar: 3.5, cl_max: 1.5, cd0: 0.05, e: 0.85 }, d + 0.4 * 21.0,
                  segel::Flügel { flaeche: c * dd, ar: 2.0 * dd * dd / (c * dd), cl_max: 1.0, cd0: 0.008, e: 0.9 }))
        } else { None };
        let n_ruder = ruder.len();
        Ok(Self { name, l, b, d, t0, th0, cb, masse, lcg, kg, ixx, iyy, izz: iyy, rho, clarke, mx, my, jz, widerstand, gleit, flosse, aufkimmung, nass: 1.0, stoerungen: 0, wasser_innen: 0.0, raum, oeffnung, schub, ruder, bugstrahl_w, isher, wind_z, segel,
            v_entwurf, awl: ee.awl, gm, gml, rumpf, zustand: Zustand { delta: vec![0.0; n_ruder], ..Default::default() }, anzeige: Anzeige::default(), extern_kraft: (0.0, 0.0, 0.0), grund_e_alt: 0.0 })
    }

    pub fn widerstand_bei(&self, v: f64) -> f64 {
        let va = v.abs();
        let w = &self.widerstand;
        let vmax = w.last().unwrap().0;
        if va >= vmax { let (v1, r1) = w[w.len() - 1]; return r1 * (va / v1).powi(3) * v.signum(); }
        let i = ((va / vmax) * (w.len() - 1) as f64) as usize;
        let (v0, r0) = w[i]; let (v1, r1) = w[(i + 1).min(w.len() - 1)];
        let f = if v1 > v0 { (va - v0) / (v1 - v0) } else { 0.0 };
        (r0 + (r1 - r0) * f) * v.signum() * if v < 0.0 { 1.4 } else { 1.0 }   // Rückwärtsfahrt: ungünstigere Form (Schätzung)
    }

    pub fn x_g(&self) -> f64 { self.lcg - self.l / 2.0 }
    /// Eigenperioden ungedaempft (s): Tauchen, Rollen, Stampfen. Mit den Zusatzmassen des Modells (A33 0,8, A44 0,2, A55 0,8: Schaetzungen).
    pub fn eigenperioden(&self) -> (f64, f64, f64) {
        let mg = self.masse * G;
        (2.0 * PI * (self.masse * (1.0 + A33) / (self.rho * G * self.awl)).sqrt(),
         2.0 * PI * (self.ixx * (1.0 + A44) / (mg * self.gm.max(1e-3))).sqrt(),
         2.0 * PI * (self.iyy * (1.0 + A55) / (mg * self.gml.max(1e-3))).sqrt())
    }
    /// Eintauchung am Schwerpunkt gegenueber dem ungestoerten Wasserspiegel (m): t0 + Trimm + zeta
    pub fn tiefgang_bei_g(&self) -> f64 { self.t0 + (self.lcg - self.l / 2.0) * self.th0.tan() + self.zustand.zeta }
    /// Lage fuer die Grafik: Schwerpunkt G im Erdrahmen (n Nord, o Ost, h Hoehe ueber ungestoertem Wasser, m) und
    /// Winkel nach Fossen/Luftfahrt-Norm (rad): Rollen + = Steuerbord tiefer, Nicken + = BUG HOCH, Gieren + = im Uhrzeigersinn von Nord.
    /// Achtung: `zustand.theta` zaehlt Bug tief positiv und ohne Ruhetrimm; hier ist der Ruhetrimm th0 enthalten.
    /// Drehreihenfolge: Gieren, dann Nicken, dann Rollen (z-y-x), Drehpunkt G.
    pub fn lage_g(&self) -> ([f64; 3], [f64; 3]) {
        let z = &self.zustand; let xg = self.x_g();
        ([z.n + xg * z.psi.cos(), z.o + xg * z.psi.sin(), self.kg - self.tiefgang_bei_g()], [z.phi, -(self.th0 + z.theta), z.psi])
    }
    /// Punkt im Planrahmen (x ab Heck nach vorn, y Backbord +, z ueber Basis, m) -> Erdrahmen (n Nord, o Ost, h nach oben, m).
    /// Gleiche Rechnung wie die Hydrostatik; damit muss das Spiel nicht selbst um G drehen.
    pub fn punkt_erde(&self, x: f64, y: f64, z: f64) -> [f64; 3] {
        let ([gn, go, gh], [phi, th, psi]) = self.lage_g();
        // relativ zu G im Koerperrahmen vorn, Steuerbord, unten
        let (dx, dy, dz) = (x - self.lcg, -y, -(z - self.kg));
        let (cf, sf, ct, st, cp, sp) = (phi.cos(), phi.sin(), th.cos(), th.sin(), psi.cos(), psi.sin());
        let n = cp * ct * dx + (cp * st * sf - sp * cf) * dy + (cp * st * cf + sp * sf) * dz;
        let o = sp * ct * dx + (sp * st * sf + cp * cf) * dy + (sp * st * cf - cp * sf) * dz;
        let d = -st * dx + ct * sf * dy + ct * cf * dz;
        [gn + n, go + o, gh - d]
    }

    /// Ein Zeitschritt (dt wird intern in Teilschritte ≤ 0,02 s zerlegt)
    pub fn schritt(&mut self, dt: f64, steuer: &Steuer, welt: &Umwelt) {
        let feld = welt.wellen.as_ref().map(|w| w as &dyn seegang::Wasserflaeche);
        self.schritt_mit(dt, steuer, welt, feld)
    }

    /// Wie `schritt`, aber mit fremder Wasseroberflaeche (Spiel-Ozean); `welt.wellen` wird dann nicht benutzt.
    pub fn schritt_mit(&mut self, dt: f64, steuer: &Steuer, welt: &Umwelt, feld: Option<&dyn seegang::Wasserflaeche>) {
        self.schritt_voll(dt, steuer, welt, feld, None)
    }
    /// Wie `schritt_mit`, zusaetzlich mit oertlich veraenderlicher Stroemung (ersetzt die gleichfoermige aus `Umgebung`).
    /// Mittel aus Bug und Heck = Versatz; Unterschied quer zwischen Bug und Heck = Drehung (wirkt wie Gieren gegen das Wasser).
    pub fn schritt_voll(&mut self, dt: f64, steuer: &Steuer, welt: &Umwelt, feld: Option<&dyn seegang::Wasserflaeche>, stroemung: Option<&dyn Stroemungsfeld>) {
        self.schritt_felder(dt, steuer, welt, &Felder { wellen: feld, stroemung, tiefe: None })
    }

    /// Kielpunkte fuer die Grundberuehrung: 7 Punkte laengs (x im Plan), Kielhoehe aus dem naechsten Spant
    fn kielpunkte(&self) -> Vec<(f64, f64)> {
        let sp = &self.rumpf.spanten;
        let (x0, x1) = (sp.first().map(|s| s.x).unwrap_or(0.0), sp.last().map(|s| s.x).unwrap_or(self.l));
        (0..7).map(|i| { let xp = x0 + (i as f64 + 0.5) / 7.0 * (x1 - x0);
            (xp, sp.iter().min_by(|a, b| (a.x - xp).abs().total_cmp(&(b.x - xp).abs())).map(|s| s.kiel_z()).unwrap_or(0.0)) }).collect()
    }

    /// Wie `schritt_voll`, zusaetzlich mit Tiefenfeld: Flachwasser nach der Tiefe unter G, Grundberuehrung je Kielpunkt
    /// (7 Punkte laengs, Kielhoehe aus den Spanten). `welt.umgebung.tiefe` wird dann nicht benutzt.
    pub fn schritt_felder(&mut self, dt: f64, steuer: &Steuer, welt: &Umwelt, felder: &Felder) {
        let n = (dt / 0.02).ceil().max(1.0) as usize;
        let h = dt / n as f64;
        for _ in 0..n { self.teilschritt(h, steuer, welt, felder.wellen, felder.stroemung, felder.tiefe); }
        self.extern_kraft = (0.0, 0.0, 0.0);
    }

    fn teilschritt(&mut self, dt: f64, steuer: &Steuer, welt: &Umwelt, wellen: Option<&dyn seegang::Wasserflaeche>, stroemfeld: Option<&dyn Stroemungsfeld>, tiefenfeld: Option<&dyn Tiefenfeld>) {
        // Tief im Grund entsteht nicht durch Bewegung, sondern durch Versetzen, Laden oder einen Sprung im Tiefenfeld:
        // dann das Schiff ohne Energie bis auf die Grenze anheben (unelastischer Stoss) (sonst schleudert die Grundfeder es heraus)
        if let Some(feld) = tiefenfeld {
            let e = self.kielpunkte().iter().map(|&(xp, kz)| { let [pn, po, ph] = self.punkt_erde(xp, 0.0, kz); -ph - feld.tiefe(pn, po) }).fold(f64::MIN, f64::max);
            // Grenze: dreifache statische Eindringung (Grund traegt dann hoechstens ~3-faches Gewicht, kein Wegschleudern)
            let k_ges = welt.grund.unwrap_or(kollision::Grund::Sand).steifigkeit() * self.l * self.b * 0.3;
            let e_lim = 3.0 * self.masse * G / k_ges;
            // Nur bei einem Sprung (> 0,1 m in einem Teilschritt, d. h. > 5 m/s senkrecht): Hangauffahrt bleibt Physik (Hubarbeit, Reibung)
            let sprung = e > e_lim && e - self.grund_e_alt.max(0.0) > 0.1;
            if sprung { self.zustand.zeta -= e - e_lim; self.zustand.w = self.zustand.w.min(0.0); }
            self.grund_e_alt = if sprung { e_lim } else { e };
        }
        let rho = self.rho; let (l, b) = (self.l, self.b);
        let z = self.zustand.clone();
        let (c, s) = (z.psi.cos(), z.psi.sin());
        let um = &welt.umgebung;
        // Wassertiefe unter G (Flachwassereffekte); mit Tiefenfeld je Ort, sonst eine Zahl fuer das ganze Schiff
        let tiefe_g = match tiefenfeld { Some(f) => { let ([gn, go, _], _) = self.lage_g(); f.tiefe(gn, go).max(0.01) } None => um.tiefe };
        // Strömung im Körperrahmen und Relativgeschwindigkeit
        let koerper = |sn: f64, so: f64| (sn * c + so * s, -sn * s + so * c);
        // Stroemung an Bug und Heck (je 0,4 L von der Mitte); Mittel = Versatz, Quergefaelle g = dv_c/dx (1/s)
        let (uc, vc, g_quer) = match stroemfeld {
            None => { let (a, b) = koerper(um.stroemung_n, um.stroemung_o); (a, b, 0.0) }
            Some(f) => { let xb = 0.4 * self.l;
                let (bn, bo) = f.stroemung(z.n + xb * c, z.o + xb * s); let (hn, ho) = f.stroemung(z.n - xb * c, z.o - xb * s);
                let ((ub, vb), (uh, vh)) = (koerper(bn, bo), koerper(hn, ho));
                let g = (vb - vh) / (2.0 * xb);
                (0.5 * (ub + uh), 0.5 * (vb + vh), if g.is_finite() { g } else { 0.0 }) } };
        // Drehung gegen das Wasser: die Querstroemung aendert sich laengs um g, wirkt auf Rumpf, Flosse und Ruder wie Gieren r - g
        let r_w = z.r - g_quer;
        let (ur, vr) = (z.u - uc, z.v - vc);
        let flach = flachwasser::querkraft_faktor(self.t0, tiefe_g);
        // ---------- Rumpf ----------
        // Lackenby gilt fuer Verdraenger unterhalb der kritischen Geschwindigkeit. Gleiter fahren ueberkritisch: kein Zuschlag.
        let v_tief = if self.gleit { ur.abs() } else { flachwasser::tiefwasser_aequivalent(b * self.t0 * 0.95, tiefe_g, ur.abs()) };
        let mut xx = -self.widerstand_bei(ur.signum() * v_tief);
        // Rueckwaerts stemmt sich das Spiegelheck der Gleiter flach gegen das Wasser: C_D = 1,0 auf B*T (Schaetzung, stumpfer Koerper)
        if self.gleit && ur < 0.0 { xx += 0.5 * rho * ur * ur * b * self.t0; }
        let nass = self.nass.clamp(0.0, 1.0);
        // Laengswiderstand erst kleiner, wenn mehr als die Haelfte des Rumpfs aus dem Wasser ist (Springen, Kentern).
        // Linear mit dem auf 1 begrenzten Anteil zaehlten im Seegang nur die Phasen geringer Eintauchung: das Gleitboot
        // wurde in Hs 0,3 m 2 kn schneller als in ruhigem Wasser (Schaetzung der Grenze 0,5).
        xx *= (self.nass / 0.5).clamp(0.0, 1.0);
        let (yh, nh) = self.clarke.kraefte(rho, ur, vr, r_w, flach);
        let (yh, mut nh) = (yh * nass, nh * nass);
        let mut y_flosse = 0.0;
        if self.flosse.0 > 0.0 {
            let (af, xf) = self.flosse; let vl = vr + xf * r_w; let uq = ur * ur + vl * vl;
            let fl = segel::Flügel { flaeche: af, ar: (2.0 * self.t0 * self.t0 / af).max(0.3), cl_max: 0.9, cd0: 0.0, e: 0.9 };
            // Normalkraft senkrecht zur Flosse: Auftrieb und Widerstand zusammen (quer angestroemt ist es reiner Widerstand)
            let alpha = (vl / ur.abs().max(1e-3)).atan(); let (cl, cd) = fl.beiwerte(alpha);
            let y = -0.5 * rho * uq * af * (cl * alpha.cos() + cd * alpha.sin()) * nass; y_flosse = y; nh += xf * y;
        }
        let mut yy = yh + y_flosse; let mut nn = nh;
        // Hoehe, in der die Rumpfquerkraft angreift (ueber Basis). Verdraenger: etwa halber Tiefgang.
        // Gleitboot in Fahrt: die Querkraft entsteht als Druck senkrecht auf die geneigten Bodenflaechen (Aufkimmung beta).
        // Fuer eine Bodenflaeche mit Mitte im Abstand a von der Mittellinie schneidet ihre Wirkungslinie die Mittelebene in
        // der Hoehe a*(tan beta + 1/tan beta) = 2a/sin(2 beta) ueber dem Kiel; das liegt ueber G -> Krängung in die Kurve.
        // a = 0,2 B (Mitte einer Bodenhaelfte bis zur Kimm). Uebergang Fn_L 0,4 -> 1,0 (Schaetzung, Beginn des Gleitens).
        // Gleitwirkung braucht einen Boden, der zum Wasser zeigt: voll bis Kraengung = Aufkimmung, auslaufend bis Aufkimmung + 20 Grad
        // (dann taucht die Kimm ein bzw. der innere Boden hebt aus; Schaetzung)
        let k_lage = ((self.aufkimmung + 20f64.to_radians() - z.phi.abs()) / 20f64.to_radians()).clamp(0.0, 1.0);
        let z_quer = { let z0 = 0.5 * self.t0;
            if self.gleit && self.aufkimmung > 0.05 { let fnl = ur.abs() / (G * l).sqrt(); let f = ((fnl - 0.4) / 0.6).clamp(0.0, 1.0) * k_lage;
                let zg = (0.4 * b / (2.0 * self.aufkimmung).sin()).min(1.5 * b); z0 * (1.0 - f) + zg * f } else { z0 } };
        let f_gleit = if self.gleit { ((ur.abs() / (G * l).sqrt() - 0.4) / 0.6).clamp(0.0, 1.0) * k_lage } else { 0.0 };
        // Flosse/Skeg bzw. Antriebsschaft: Angriff etwa auf Kielhoehe (Schaetzung)
        let mut k_ext = yh * (z_quer - self.kg) + y_flosse * (0.0 - self.kg);
        // ---------- Antrieb ----------
        let mut drehzahl = 0.0;
        let mut prop_strahl: Vec<(f64, f64, f64, f64, f64)> = Vec::new();
        let mut schub_neu = self.schub.clone();
        // Antrieb aus: gekentert, aufgelaufen (Propeller/Ansaugung ausser Wasser, weich zwischen 80 und 90 Grad) oder Maschine abgesoffen
        // (mehr als 30 % des Rumpfraums voll Wasser). Beides Schaetzung.
        let k_antrieb = ((self.zustand.phi.cos() * self.zustand.theta.cos()) / 0.17).clamp(0.0, 1.0)
            * if self.wasser_innen > 0.3 * self.raum { 0.0 } else { 1.0 }
            // Propeller/Ansaugung ausser Wasser (aufgelaufen, gesprungen): Schub faellt mit dem eingetauchten Anteil unter 20 % (Schaetzung)
            * (self.nass / 0.2).clamp(0.0, 1.0);
        for sb in schub_neu.iter_mut() {
            match sb {
                Schub::Welle { prop, y, w, t, motor } => {
                    let va = ur * (1.0 - *w);
                    let (th, q) = prop.kraefte(rho, motor.n, va);
                    let nn_ = motor.schritt(steuer.hebel, q, dt);
                    drehzahl = nn_;
                    let thrust = k_antrieb * if th > 0.0 { th * (1.0 - *t) } else { th };
                    xx += thrust; nn += -*y * thrust;
                    let j = if nn_.abs() > 1e-3 { va / (nn_.abs() * prop.d) } else { 0.0 };
                    prop_strahl.push((prop.kt(j.max(0.0)) * nn_.signum(), j, *w, prop.d, nn_));
                }
                Schub::Geraet { art: _, x, y, pfahlzug, leistung, lenkbar, stellung } => {
                    // Schub = Pfahlzug, bei Fahrt begrenzt durch Leistung: T <= 0,55*P/u (Guetegrad, Schaetzung); zurueck 60 %
                    // Stellzeit: voll voraus bis neutral 3 s, neutral bis voll zurueck 4 s (Schalten, Gasannahme; Schaetzung)
                    let soll = steuer.hebel.clamp(-1.0, 1.0);
                    let rate = if soll * *stellung < 0.0 || soll.abs() < stellung.abs() { 1.0 / 3.0 } else { 1.0 / 4.0 };
                    *stellung += (soll - *stellung).clamp(-rate * dt, rate * dt);
                    let h = *stellung;
                    let vorwaerts = (ur * h.signum()).max(0.0);
                    let t_ = k_antrieb * h * h.abs() * pfahlzug.min(0.55 * *leistung / vorwaerts.max(0.1)) * if h < 0.0 { 0.6 } else { 1.0 };
                    // Schubrichtung dreht mit; vor Mitte gegensinnig
                    let ang = if *lenkbar { steuer.ruder.clamp(-0.6, 0.6) * -x.signum() } else { 0.0 };
                    let (fx, fy) = (t_ * ang.cos(), -t_ * ang.sin());
                    xx += fx; yy += fy; nn += *x * fy - *y * fx;
                    // Querschub greift am Propeller an, etwa auf Hoehe des Kiels (Schaetzung)
                    k_ext += fy * (0.0 - self.kg);
                    drehzahl = steuer.hebel;
                }
            }
        }
        self.schub = schub_neu;
        // ---------- Ruder ----------
        let mut ruderkraft = 0.0;
        for (i, (rd, _y)) in self.ruder.clone().iter().enumerate() {
            let soll = steuer.ruder;
            self.zustand.delta[i] = rd.nachfuehren(self.zustand.delta[i], soll, dt);
            let strahl = prop_strahl.get(i).or(prop_strahl.first()).copied().filter(|p| p.4 > 0.0);
            let (xr, yr, nr) = rd.kraefte(rho, l, ur, vr, r_w, self.zustand.delta[i], strahl);
            xx += xr; yy += yr; nn += nr; ruderkraft += yr;
            k_ext += yr * (0.4 * self.t0 - self.kg);  // Ruderdruckpunkt etwa auf halber Ruderhöhe unter WL
        }
        // ---------- Querstrahl ----------
        if self.bugstrahl_w > 0.0 { let fy = antrieb::bugstrahl(self.bugstrahl_w, steuer.bugstrahl, ur); yy += fy; nn += 0.42 * l * fy; }
        // ---------- Wind ----------
        let (wn, wo) = (-welt.wind_u10 * welt.wind_aus.cos(), -welt.wind_u10 * welt.wind_aus.sin());
        let (sn, so) = (z.u * c - z.v * s, z.u * s + z.v * c);
        let (rn, ro) = (wn - sn, wo - so);
        let (ax, ay) = (rn * c + ro * s, -rn * s + ro * c);
        let vrel = (ax * ax + ay * ay).sqrt() * (wind::profil(1.0, (self.wind_z - self.t0).max(1.0)));
        let gamma = ay.atan2(-ax);
        let (wx, wy, wnm) = wind::isherwood(&self.isher, gamma, vrel);
        xx += wx; yy += wy; nn += wnm;
        k_ext += wy * (self.wind_z - self.kg);
        // ---------- Segel und Kiel ----------
        if let Some((sg, ce, kiel)) = &self.segel {
            // Segel steht viel hoeher als der Rumpf: Wind in Hoehe des Druckpunkts; Schot auf groessten Vortrieb
            let vs = (ax * ax + ay * ay).sqrt() * wind::profil(1.0, (*ce - self.t0).max(1.0));
            let (_, sx, sy) = segel::bester_trimm(sg, vs, gamma, z.phi);
            xx += sx; yy += sy; k_ext += sy * (ce - self.kg);
            let uu = (ur * ur + vr * vr).sqrt();
            if uu > 0.05 { let beta = (vr / ur.abs().max(0.05)).atan(); let (ky, kx) = segel::kielkraft(kiel, rho, uu, beta);
                yy += ky * z.phi.cos(); xx -= kx; k_ext += ky * (-0.6 * self.t0 - 1.0 - self.kg); }
        }
        // ---------- Seegang: Zusatzwiderstand ----------
        if let Some(wf) = wellen {
            let kopf = (-(wf.laufrichtung() - z.psi).cos()).max(0.0);
            if ur > 0.0 { xx -= seegang::zusatzwiderstand_stawave1(rho, wf.hs(), b, 0.25 * l) * kopf; }
        }
        // ---------- Ufer ----------
        if welt.ufer.is_finite() {
            let (fy, fn_) = flachwasser::ufereffekt(rho, l, b, self.t0, ur, welt.ufer.abs());
            yy += fy * welt.ufer.signum(); nn -= fn_ * welt.ufer.signum();
        }
        // ---------- externe Kräfte ----------
        xx += self.extern_kraft.0; yy += self.extern_kraft.1; nn += self.extern_kraft.2;
        // ---------- Squat ----------
        let s2 = flachwasser::blockage(b, self.t0, 0.95, um.kanalbreite, tiefe_g);
        let squat = if tiefe_g.is_finite() && tiefe_g < 4.0 * self.t0 { (flachwasser::squat_barrass(self.cb, ur.abs(), s2) * flachwasser::squat_gueltigkeit(tiefe_g, self.t0)).min(0.5 * (tiefe_g - self.t0).max(0.0) + 0.2) } else { 0.0 };
        // ---------- Vertikal: Hydrostatik im Seegang ----------
        let (pn, po, psi, t) = (z.n, z.o, z.psi, z.t);
        let l2 = l / 2.0;
        let t_smith = self.t0;
        let hoehe = |x: f64, y: f64| -> f64 {
            match wellen { None => 0.0, Some(wf) => { let (xb, yb) = (x - l2, -y); wf.hoehe_tief(pn + xb * psi.cos() - yb * psi.sin(), po + xb * psi.sin() + yb * psi.cos(), t, t_smith) } }
        };
        let (fb, roll_auf, stampf, ein) = hydrostatik::kraefte(&self.rumpf, rho, self.t0 + (self.lcg - l2) * self.th0.tan() + z.zeta - squat, self.lcg, self.th0 + z.theta, z.phi, self.lcg, self.kg, hoehe);
        self.nass = ein.volumen / (self.masse / rho);
        let mg = self.masse * G;
        // ---------- Vollaufen ----------
        // Massgebend ist der tiefste Deckspunkt beim Schwerpunkt. Offene Boote (L < 12 m, Cockpit): Bb-Kante, Mitte, Stb-Kante.
        // Gedeckte Schiffe haben wetterdichte Luken: ueberspuelte Deckskante fuellt den Rumpf nicht, nur die Deckmitte zaehlt
        // (Schiff liegt auf der Seite, gekentert oder sinkt), und erst 1 m unter Wasser (Suellhoehe von Tueren/Lueftern, Schaetzung).
        // Liegt er um e unter dem oertlichen Wasser, stroemt Q = 0,6*A*sqrt(2 g e) ein. Kein Auslaufen; Wasser wirkt als Gewicht in G
        // (freie Oberflaeche nicht gerechnet).
        { let tg = self.t0 + (self.lcg - l2) * self.th0.tan() + z.zeta - squat; let (ph, th) = (z.phi, self.th0 + z.theta);
          let mut e = 0.0f64;
          let punkte: &[f64] = if l < 12.0 { &[0.5, 0.0, -0.5] } else { &[0.0] };
          for &y in punkte.iter().map(|f| f * b).collect::<Vec<_>>().iter() {
              let h = self.kg - tg + ((self.d - self.kg) * ph.cos() + y * ph.sin()) * th.cos();
              e = e.max(hoehe(self.lcg, y) - h - if l < 12.0 { 0.0 } else { 1.0 }); }
          if e > 0.0 && self.oeffnung > 0.0 { self.wasser_innen = (self.wasser_innen + 0.6 * self.oeffnung * (2.0 * G * e).sqrt() * dt).min(0.95 * self.raum); } }
        let m_wasser = rho * self.wasser_innen;
        // Hangabtrieb auf der Wellenflaeche (horizontale Froude-Krylov-Kraft)
        if wellen.is_some() {
            let mg = mg * self.nass.clamp(0.0, 1.0);
            xx -= mg * (hoehe(l2 + 0.25 * l, 0.0) - hoehe(l2 - 0.25 * l, 0.0)) / (0.5 * l);
            yy += mg * (hoehe(l2, 0.25 * b) - hoehe(l2, -0.25 * b)) / (0.5 * b);
        }
        // Grundberührung an Bug, Mitte, Heck (Kiel unter Wasserspiegel tiefer als Wassertiefe)
        let mut f_grund = 0.0; let mut m_grund_pitch = 0.0;
        if let Some(feld) = tiefenfeld {
            // Je Kielpunkt eigene Tiefe: der Bug laeuft zuerst auf, das Heck schwimmt noch
            let gr = welt.grund.unwrap_or(kollision::Grund::Sand);
            let kp = self.kielpunkte(); let np = kp.len() as f64;
            for &(xp, kz) in &kp {
                let [pn, po, ph] = self.punkt_erde(xp, 0.0, kz);
                let e = -ph - feld.tiefe(pn, po);
                if e > 0.0 {
                    let vz = z.w + (xp - self.lcg) * z.q;
                    let (fz, reib) = kollision::grundkraft(gr, e, l * b * 0.3 / np, vz, (ur * ur + vr * vr).sqrt());
                    f_grund += fz; m_grund_pitch += fz * (xp - self.lcg);
                    let uu = (ur * ur + vr * vr).sqrt().max(1e-6);
                    xx += reib * ur / uu; yy += reib * vr / uu;
                }
            }
        } else if um.tiefe.is_finite() {
            let gr = welt.grund.unwrap_or(kollision::Grund::Sand);
            for &(xp, anteil) in &[(0.08 * l, 0.3), (0.5 * l, 0.4), (0.92 * l, 0.3)] {
                let tief = self.t0 + (self.lcg - l2) * self.th0.tan() + z.zeta + (xp - self.lcg) * (self.th0 + z.theta).tan();
                let e = tief - um.tiefe;
                if e > 0.0 {
                    let vz = z.w + (xp - self.lcg) * z.q;
                    let (fz, reib) = kollision::grundkraft(gr, e, anteil * l * b * 0.3, vz, (ur * ur + vr * vr).sqrt());
                    f_grund += fz; m_grund_pitch += fz * (xp - self.lcg);
                    let uu = (ur * ur + vr * vr).sqrt().max(1e-6);
                    xx += reib * ur / uu; yy += reib * vr / uu;
                }
            }
        }
        // ---------- Gleitfahrt: dynamischer Auftrieb steht senkrecht auf dem Boden und kippt mit der Krängung ----------
        // Getragener Anteil des Gewichts = f_gleit (Schaetzung: voll gleitend traegt der Auftrieb das Boot). Die waagrechte
        // Komponente L*sin(phi) zeigt zur tiefen Seite; die Wirkungslinie geht durch die Mittelebene -> kein Rollmoment um G.
        // Folge: das Boot legt sich in die Kurve wie ein Flugzeug; der Rumpf muss weniger quer treiben.
        if f_gleit > 0.0 { yy += f_gleit * mg * self.nass.clamp(0.0, 1.0) * z.phi.sin(); }
        // ---------- Bewegungsgleichungen Horizontal (MMG) ----------
        let (m, xg) = (self.masse, self.x_g());
        let (mx, my, jz) = (self.mx * flach.sqrt(), self.my * flach, self.jz * flach);
        let (u, v, r) = (ur, vr, z.r);   // relativ zum Wasser (Fossen, gleichfoermige Stroemung)
        let du = (xx + (m + my) * v * r + xg * m * r * r) / (m + mx);
        let izz = self.izz + jz + xg * xg * m;
        let dv = (xg * xg * m * m * u * r - nn * xg * m + (yy - (m + mx) * u * r) * izz) / (izz * (m + my) - xg * xg * m * m);
        let dr = (nn - xg * m * (dv + u * r)) / izz;
        // ---------- Vertikal ----------
        let (m33, i44, i55) = (m * (1.0 + A33), self.ixx * (1.0 + A44), self.iyy * (1.0 + A55));
        let c33 = rho * G * self.awl; let c44 = (mg * self.gm).max(mg * 0.05); let c55 = (mg * self.gml).max(mg);
        let (b33, b44, b55) = (2.0 * ZETA33 * (c33 * m33).sqrt(), 2.0 * (if l < 30.0 { ZETA44_KLEIN } else { ZETA44 }) * (c44 * i44).sqrt() * self.nass.clamp(0.0, 1.0), 2.0 * ZETA55 * (c55 * i55).sqrt());
        // Daempfung relativ zur Wellenbewegung
        let w_welle = wellen.map(|wf| wf.vertikal(pn, po, t)).unwrap_or(0.0);
        let dw = (mg + m_wasser * G - fb - f_grund - b33 * (z.w + w_welle)) / (m33 + m_wasser);
        // Gleitfahrt: Rollen aendert den Anstellwinkel der Bodenflaeche um p*y/U -> Auftriebsdaempfung
        // B44 = 1/2 rho U CL_alpha L_w B^3/12, CL_alpha = 1/rad (kleines Seitenverhaeltnis), L_w = 0,6 L (Schaetzungen)
        let b44 = b44 + f_gleit * 0.5 * rho * ur.abs() * 1.0 * 0.6 * l * b.powi(3) / 12.0;
        let dp = (-roll_auf + k_ext - b44 * z.p - 0.1 * i44 * z.p * z.p.abs()) / i44;
        let dq = (-stampf - m_grund_pitch - b55 * z.q) / i55;
        // ---------- Integration (semi-implizit) ----------
        let sicher = self.zustand.clone();
        let zs = &mut self.zustand;
        zs.u += (du + r * vc) * dt; zs.v += (dv - r * uc) * dt; zs.r += dr * dt;
        zs.w += dw * dt; zs.p += dp * dt; zs.q += dq * dt;
        zs.n += (zs.u * zs.psi.cos() - zs.v * zs.psi.sin()) * dt;
        zs.o += (zs.u * zs.psi.sin() + zs.v * zs.psi.cos()) * dt;
        zs.psi += zs.r * dt;
        zs.zeta += zs.w * dt; zs.phi += zs.p * dt; zs.theta += zs.q * dt;
        zs.t += dt;
        // Garantie: endlicher, beschraenkter Zustand. Grenzen weit ausserhalb jedes Normalbetriebs.
        let endlich = [zs.u, zs.v, zs.r, zs.w, zs.p, zs.q, zs.n, zs.o, zs.psi, zs.zeta, zs.phi, zs.theta].iter().all(|x| x.is_finite());
        if !endlich {
            let t = zs.t; *zs = sicher; zs.t = t; zs.u = 0.0; zs.v = 0.0; zs.r = 0.0; zs.w = 0.0; zs.p = 0.0; zs.q = 0.0;
            self.stoerungen += 1;
        }
        zs.u = zs.u.clamp(-60.0, 60.0); zs.v = zs.v.clamp(-40.0, 40.0); zs.r = zs.r.clamp(-3.0, 3.0);
        zs.w = zs.w.clamp(-25.0, 25.0); zs.p = zs.p.clamp(-6.0, 6.0); zs.q = zs.q.clamp(-4.0, 4.0);
        if zs.phi.abs() > PI { zs.phi -= 2.0 * PI * zs.phi.signum(); }
        if zs.theta.abs() > 1.2 { zs.theta = 1.2 * zs.theta.signum(); zs.q = 0.0; }
        zs.zeta = zs.zeta.clamp(-60.0, 200.0);
        self.anzeige = Anzeige { fahrt_wasser: ur, fahrt_grund: (zs.u * zs.u + zs.v * zs.v).sqrt(), drehzahl, squat, grundkraft: f_grund,
            windkraft_y: wy, tiefgang_mitte: self.t0 + zs.zeta, ruderkraft };
    }

    /// Ebener Körper für Kollisionen (Schwerpunkt, Massen inkl. Zusatzmassen)
    pub fn koerper(&self) -> kollision::Koerper2D {
        let z = &self.zustand; let xg = self.x_g();
        kollision::Koerper2D { m_x: self.masse + self.mx, m_y: self.masse + self.my, i_z: self.izz + self.jz,
            n: z.n + xg * z.psi.cos(), o: z.o + xg * z.psi.sin(), psi: z.psi,
            vn: z.u * z.psi.cos() - z.v * z.psi.sin() - z.r * xg * z.psi.sin(), vo: z.u * z.psi.sin() + z.v * z.psi.cos() + z.r * xg * z.psi.cos(), r: z.r }
    }
    /// Umriss (groesste Breite je Spant) im Erdrahmen
    pub fn umriss(&self) -> Vec<(f64, f64)> {
        let z = &self.zustand; let (c, s) = (z.psi.cos(), z.psi.sin());
        let w = |x: f64, y: f64| { let xb = x - self.l / 2.0; (z.n + xb * c - y * s, z.o + xb * s + y * c) };
        let sp = &self.rumpf.spanten;
        sp.iter().map(|q| w(q.x, q.halbbreite_max())).chain(sp.iter().rev().map(|q| w(q.x, -q.halbbreite_max()))).collect()
    }
    /// Geschwindigkeiten nach einem Stoss zurückschreiben
    pub fn uebernehmen(&mut self, k: &kollision::Koerper2D) {
        let xg = self.x_g(); let z = &mut self.zustand; let (c, s) = (z.psi.cos(), z.psi.sin());
        z.r = k.r;
        let (vn, vo) = (k.vn + k.r * xg * s, k.vo - k.r * xg * c);
        z.u = vn * c + vo * s; z.v = -vn * s + vo * c;
    }
}

/// Prueft zwei Schiffe auf Beruehrung, rechnet den Stoss und trennt sie (Verschiebung nach Massenanteil)
pub fn kollidieren(a: &mut Schiff, b: &mut Schiff, e: f64, mu: f64) -> Option<kollision::Stoss> {
    let (pn, po, nn, no, tief) = kollision::kontakt(&a.umriss(), &b.umriss())?;
    let fa = b.masse / (a.masse + b.masse);
    a.zustand.n += nn * tief * fa; a.zustand.o += no * tief * fa;
    b.zustand.n -= nn * tief * (1.0 - fa); b.zustand.o -= no * tief * (1.0 - fa);
    let (mut ka, mut kb) = (a.koerper(), b.koerper());
    let s = kollision::stoss(&mut ka, &mut kb, pn, po, nn, no, e, mu)?;
    a.uebernehmen(&ka); b.uebernehmen(&kb);
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wasser::Wasser;

    fn plan(id: &str) -> Option<String> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Bootsplaene/daten").join(format!("{id}.txt"));
        std::fs::read_to_string(p).ok()
    }
    fn see() -> Umgebung { Umgebung { wasser: Wasser::see(15.0), ..Default::default() } }

    #[test]
    fn alle_plaene_schwimmen_aufrecht() {
        let ids = ["motorboot_65", "foerdefaehre_38", "fischkutter_20", "europaschiff_85", "weidling_pontonier", "weidling_fischer", "weidling_motor", "sportboot_mahagoni_68", "sportboot_mahagoni_75", "kabinenyacht_13", "motoryacht_24", "segelyacht_15", "schlepper_asd_32", "lotsenboot_17",
            "hafenservice_18", "polizei_see_11", "feuerloeschboot_16", "seenotretter_20", "zollkreuzer_28", "autofaehre_see_50", "kursschiff_see_56",
            "raddampfer_59", "gms_110", "tankmotorschiff_110", "kuemo_90", "feeder_140", "produktentanker_183", "ropax_186"];
        let mut gefunden = 0;
        for id in ids {
            let Some(t) = plan(id) else { continue };
            gefunden += 1;
            let mut s = Schiff::aus_plan(&t, &see()).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(s.gm > 0.0, "{id}: GM {}", s.gm);
            for _ in 0..600 { s.schritt(0.05, &Steuer::default(), &Umwelt { umgebung: see(), ..Default::default() }); }
            let z = &s.zustand;
            assert!(z.zeta.abs() < 0.05 * s.t0.max(0.2) + 0.02, "{id}: Einsinken {}", z.zeta);
            assert!(z.phi.abs() < 0.02 && z.theta.abs() < 0.02, "{id}: φ {} θ {}", z.phi, z.theta);
        }
        assert!(gefunden == 28, "Plandateien nicht gefunden");
    }

    #[test]
    fn kuemo_faehrt_und_dreht() {
        let Some(t) = plan("kuemo_90") else { return };
        let mut s = Schiff::aus_plan(&t, &see()).unwrap();
        let welt = Umwelt { umgebung: see(), ..Default::default() };
        for _ in 0..2400 { s.schritt(0.5, &Steuer { hebel: 1.0, ..Default::default() }, &welt); }
        let v = s.zustand.u;
        println!("Kümo: Endfahrt {:.2} kn (Entwurf {:.2} kn), n = {:.2}/s", v / KNOTEN, s.v_entwurf / KNOTEN, s.anzeige.drehzahl);
        assert!((v - s.v_entwurf).abs() / s.v_entwurf < 0.25, "Fahrt {v} vs {}", s.v_entwurf);
        // Drehkreis 35° Stb: Kurs dreht nach Stb, Schiff krängt nach aussen (Bb tiefer → φ < 0)
        let psi0 = s.zustand.psi; let (n0, o0) = (s.zustand.n, s.zustand.o);
        let mut tak = 0.0; let mut phi_min = 0.0f64;
        for _ in 0..3000 { s.schritt(0.2, &Steuer { hebel: 1.0, ruder: 35f64.to_radians(), ..Default::default() }, &welt);
            phi_min = phi_min.min(s.zustand.phi);
            if s.zustand.psi - psi0 >= PI && tak == 0.0 { tak = ((s.zustand.n - n0).powi(2) + (s.zustand.o - o0).powi(2)).sqrt(); } }
        println!("Kümo: taktischer Durchmesser {:.2} L, grösste Krängung {:.2}°", tak / s.l, phi_min.to_degrees());
        assert!(tak / s.l > 1.5 && tak / s.l < 6.0, "taktischer Durchmesser {} L", tak / s.l);
        assert!(phi_min < -0.1f64.to_radians(), "keine Krängung nach aussen");
    }

    #[test]
    fn rollperiode_wie_theorie() {
        let Some(t) = plan("schlepper_asd_32") else { return };
        let mut s = Schiff::aus_plan(&t, &see()).unwrap();
        s.zustand.phi = 5f64.to_radians();
        let welt = Umwelt { umgebung: see(), ..Default::default() };
        let mut nulldurchgaenge = Vec::new(); let mut alt = s.zustand.phi;
        for i in 0..20000 { s.schritt(0.01, &Steuer::default(), &welt); let p = s.zustand.phi; if alt > 0.0 && p <= 0.0 { nulldurchgaenge.push(i as f64 * 0.01); } alt = p; }
        assert!(nulldurchgaenge.len() >= 3, "keine Rollschwingung");
        let periode = nulldurchgaenge[2] - nulldurchgaenge[1];
        let theorie = 2.0 * PI * (s.ixx * (1.0 + A44) / (s.masse * G * s.gm)).sqrt();
        println!("Schlepper: Rollperiode {:.2} s, Theorie {:.2} s, GM {:.2} m", periode, theorie, s.gm);
        assert!((periode - theorie).abs() / theorie < 0.12, "T_φ {periode} vs {theorie}");
    }

    #[test]
    fn segelyacht_kraengt_im_wind() {
        let Some(t) = plan("segelyacht_15") else { return };
        let mut s = Schiff::aus_plan(&t, &see()).unwrap();
        // 20 kn Wind von Backbord querab (Kurs Nord, Wind aus West = 270°)
        let welt = Umwelt { umgebung: see(), wind_u10: 20.0 * KNOTEN, wind_aus: 270f64.to_radians(), ..Default::default() };
        // Kurs Nord halten (ungesteuert luvt die Yacht an)
        for _ in 0..3000 { let z = &s.zustand; let d = (-1.5 * z.psi - 4.0 * z.r).clamp(-0.6, 0.6); s.schritt(0.05, &Steuer { ruder: d, ..Default::default() }, &welt); }
        println!("Segelyacht: Krängung {:.1}°, Fahrt {:.2} kn", s.zustand.phi.to_degrees(), s.zustand.u / KNOTEN);
        assert!(s.zustand.phi > 3f64.to_radians() && s.zustand.phi < 35f64.to_radians(), "Krängung {}", s.zustand.phi.to_degrees());
        assert!(s.zustand.u > 0.5, "Segel treiben vorwärts");
    }

    #[test]
    fn grundberuehrung_bremst() {
        let Some(t) = plan("gms_110") else { return };
        let mut tiefes = Umgebung { wasser: Wasser::suess(12.0), ..Default::default() };
        let mut s = Schiff::aus_plan(&t, &tiefes).unwrap();
        s.zustand.u = 4.0;
        tiefes.tiefe = s.t0 - 0.3;   // zu flach
        let welt = Umwelt { umgebung: tiefes, grund: Some(kollision::Grund::Sand), ..Default::default() };
        for _ in 0..400 { s.schritt(0.05, &Steuer::default(), &welt); }
        assert!(s.anzeige.grundkraft > 0.0, "keine Grundkraft");
        assert!(s.zustand.u < 1.0, "nicht abgebremst: {}", s.zustand.u);
    }

    #[test]
    fn stroemung_versetzt() {
        let Some(t) = plan("lotsenboot_17") else { return };
        let mut s = Schiff::aus_plan(&t, &see()).unwrap();
        let mut um = see(); um.stroemung_o = 1.0;   // 1 m/s nach Osten
        let welt = Umwelt { umgebung: um, ..Default::default() };
        // Nach dem Beschleunigen aus dem Stand muss das treibende Schiff die Stroemungsgeschwindigkeit annehmen
        for _ in 0..24000 { s.schritt(0.05, &Steuer::default(), &welt); }
        let z = &s.zustand;
        let (vn, vo) = (z.u * z.psi.cos() - z.v * z.psi.sin(), z.u * z.psi.sin() + z.v * z.psi.cos());
        assert!((vo - 1.0).abs() < 0.05 && vn.abs() < 0.05, "Drift N {vn} O {vo}");
    }

    #[test]
    fn squat_senkt_ab() {
        let Some(t) = plan("kuemo_90") else { return };
        let mut s = Schiff::aus_plan(&t, &see()).unwrap();
        let mut um = see(); um.tiefe = 2.0 * s.t0;
        let welt = Umwelt { umgebung: um, ..Default::default() };
        for _ in 0..1200 { s.schritt(0.5, &Steuer { hebel: 0.7, ..Default::default() }, &welt); }
        println!("Kuemo flach: {:.2} kn, Squat {:.3} m, Einsinken {:.3} m", s.zustand.u / KNOTEN, s.anzeige.squat, s.zustand.zeta);
        assert!(s.anzeige.squat > 0.05);
        assert!((s.zustand.zeta - s.anzeige.squat).abs() < 0.1 * s.anzeige.squat, "zeta {} squat {}", s.zustand.zeta, s.anzeige.squat);
    }

    fn fahre(s: &mut Schiff, hebel: f64, ruder: f64, sek: f64, w: &Umwelt) { let n = (sek / 0.2) as usize; for _ in 0..n { s.schritt(0.2, &Steuer { hebel, ruder, ..Default::default() }, w); } }

    #[test]
    fn alle_motorschiffe_fahren_und_stoppen() {
        // IMO MSC.137(76): Stoppweg mit voll zurueck <= 15 L (grosse Schiffe bis 20 L)
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Bootsplaene/daten");
        let mut fehler = Vec::new();
        for e in std::fs::read_dir(dir).unwrap() { let p = e.unwrap().path(); let f = p.file_stem().unwrap().to_string_lossy().to_string();
            if f.ends_with("_teile") || f.ends_with("_material") || f == "materialbibliothek" { continue; }
            let mut s = Schiff::aus_plan(&std::fs::read_to_string(&p).unwrap(), &see()).unwrap();
            if s.schub.is_empty() || f == "segelyacht_15" { continue; }
            let w = Umwelt { umgebung: see(), ..Default::default() };
            fahre(&mut s, 1.0, 0.0, 600.0, &w);
            let v = s.zustand.u; let n0 = s.zustand.n;
            let mut t = 0.0; while s.zustand.u > 0.0 && t < 1500.0 { s.schritt(0.2, &Steuer { hebel: -1.0, ..Default::default() }, &w); t += 0.2; }
            let stopp = (s.zustand.n - n0) / s.l;
            fahre(&mut s, -1.0, 0.0, 120.0, &w);
            println!("{f:24} {:5.1} kn (Plan {:4.1})  Stopp {:5.1} L {:4.0} s  zurueck {:5.1} kn", v / KNOTEN, s.v_entwurf / KNOTEN, stopp, t, s.zustand.u / KNOTEN);
            if s.zustand.u >= -0.2 { fehler.push(format!("{f}: faehrt nicht rueckwaerts")); }
            if s.l > 30.0 && stopp > 15.0 { fehler.push(format!("{f}: Stoppweg {stopp:.1} L")); }
            if (v - s.v_entwurf).abs() / s.v_entwurf > 0.30 { fehler.push(format!("{f}: {:.1} statt {:.1} kn", v / KNOTEN, s.v_entwurf / KNOTEN)); }
        }
        assert!(fehler.is_empty(), "{fehler:#?}");
    }
    #[test]
    fn azimut_pfahlzug_und_lenkung() {
        let Some(t) = plan("schlepper_asd_32") else { return };
        let mut s = Schiff::aus_plan(&t, &see()).unwrap();
        let zug: f64 = s.schub.iter().map(|x| if let Schub::Geraet { pfahlzug, .. } = x { *pfahlzug } else { 0.0 }).sum();
        println!("Schlepper Pfahlzug {:.1} t (Plan 80 t)", zug / 1000.0 / G);
        assert!((zug / 1000.0 / G - 80.0).abs() < 16.0);
        let w = Umwelt { umgebung: see(), ..Default::default() };
        fahre(&mut s, 1.0, 0.3, 20.0, &w); assert!(s.zustand.r > 0.0, "Ruder Stb muss nach Stb drehen");
    }
    #[test]
    fn lange_wellen_schiff_folgt() {
        // Laenge >> Schiff: Tauchen = Wellenhoehe, Stampfen bzw. Rollen = Wellenneigung
        let Some(t) = plan("kuemo_90") else { return };
        let (a, per) = (1.0f64, 30.0f64); let k = (2.0 * PI / per).powi(2) / G;
        for (lauf, quer) in [(PI, false), (PI / 2.0, true)] {
            let mut s = Schiff::aus_plan(&t, &see()).unwrap();
            let wf = seegang::Wellenfeld::regulaer(2.0 * a, per, lauf, f64::INFINITY);
            let w = Umwelt { umgebung: see(), wellen: Some(wf), ..Default::default() };
            let (mut zm, mut pm, mut tm) = (0.0f64, 0.0f64, 0.0f64);
            for i in 0..4000 { s.schritt(0.05, &Steuer::default(), &w); if i > 2400 { zm = zm.max(s.zustand.zeta.abs()); pm = pm.max(s.zustand.phi.abs()); tm = tm.max(s.zustand.theta.abs()); } }
            println!("Welle {per} s quer {quer}: Tauchen {zm:.3} m (a = {a}), Rollen {:.2} Grad, Stampfen {:.2} Grad, Neigung {:.2} Grad", pm.to_degrees(), tm.to_degrees(), (k * a).atan().to_degrees());
            assert!((zm - a).abs() < 0.15, "Tauchen {zm}");
            let w = if quer { pm } else { tm };
            assert!((w - k * a).abs() / (k * a) < 0.25, "Winkel {w} vs {}", k * a);
        }
    }
    #[test]
    fn schiff_folgt_welle_phasenrichtig() {
        let Some(t) = plan("kuemo_90") else { return };
        let mut s = Schiff::aus_plan(&t, &see()).unwrap();
        let wf = seegang::Wellenfeld::regulaer(2.0, 30.0, PI, f64::INFINITY);
        let w = Umwelt { umgebung: see(), wellen: Some(wf.clone()), ..Default::default() };
        let mut summe = 0.0;
        for i in 0..4000 { s.schritt(0.05, &Steuer::default(), &w); if i > 2400 { summe += s.zustand.zeta * wf.hoehe(s.zustand.n, s.zustand.o, s.zustand.t); } }
        assert!(summe < 0.0, "Wellenberg muss das Schiff heben");
    }
    #[test]
    fn seegang_bleibt_endlich() {
        for id in ["kuemo_90", "lotsenboot_17", "feeder_140", "weidling_motor"] {
            let Some(t) = plan(id) else { continue };
            let mut s = Schiff::aus_plan(&t, &see()).unwrap();
            let hs = if s.l < 12.0 { 0.2 } else if s.l < 30.0 { 1.0 } else { 3.0 };
            let wf = seegang::Wellenfeld::jonswap(hs, 4.0 * hs.sqrt().max(0.7), 3.3, 2.5, 2.0, f64::INFINITY, 12, 5, 7);
            let w = Umwelt { umgebung: see(), wellen: Some(wf), wind_u10: 8.0, ..Default::default() };
            let mut pm = 0.0f64; for _ in 0..3000 { s.schritt(0.04, &Steuer { hebel: 0.6, ..Default::default() }, &w); pm = pm.max(s.zustand.phi.abs()); }
            println!("{id}: Hs {hs} m, groesstes Rollen {:.1} Grad", pm.to_degrees());
            assert!(pm.is_finite() && pm < 1.0 && s.zustand.u.is_finite(), "{id}: Rollen {pm}");
        }
    }
    #[test]
    fn zwei_schiffe_kollidieren() {
        let (Some(ta), Some(tb)) = (plan("kuemo_90"), plan("feeder_140")) else { return };
        let mut a = Schiff::aus_plan(&ta, &see()).unwrap(); let mut b = Schiff::aus_plan(&tb, &see()).unwrap();
        a.zustand.u = 4.0; b.zustand.psi = PI / 2.0; b.zustand.n = 0.5 * a.l + 0.5 * b.b + 1.0; b.zustand.o = 20.0;
        let w = Umwelt { umgebung: see(), ..Default::default() };
        let mut treffer = None;
        for _ in 0..2000 {
            a.schritt(0.02, &Steuer::default(), &w); b.schritt(0.02, &Steuer::default(), &w);
            let (ka, kb) = (a.koerper(), b.koerper());
            let vor = ka.m_x * ka.vn + kb.m_y * kb.vn;
            if let Some(s) = kollidieren(&mut a, &mut b, 0.1, 0.3) { if treffer.is_none() {
                let (na, nb) = (a.koerper(), b.koerper());
                let nach = na.m_x * na.vn + nb.m_y * nb.vn;
                assert!((nach - vor).abs() / vor.abs() < 0.02, "Impuls {vor} -> {nach}");
                assert!(s.energie_verlust > 0.0); treffer = Some(s); } }
        }
        let s = treffer.expect("kein Stoss");
        println!("Kollision: {:.1} MJ, Beule {:.2} m, b dreht r {:.4}", s.energie_verlust / 1e6, s.beule_m, b.zustand.r);
        assert!(a.zustand.u < 2.0 && b.zustand.psi.is_finite());
        assert!(kollision::kontakt(&a.umriss(), &b.umriss()).map(|k| k.4 < 0.1).unwrap_or(true), "Schiffe stecken ineinander");
        // Treffer oestlich der Mitte von b (Bug von b zeigt nach Osten; b.o = 20 -> Treffer liegt hinter der Mitte)
    }
    #[test]
    fn uebrige_formeln() {
        // Blendermann 90 Grad: Y = C_Dt * q * A_L
        let (x, y, _, _) = wind::blendermann(1, PI / 2.0, 10.0, 200.0, 900.0, 5.0, 0.0, 100.0);
        assert!((y - 0.85 * 0.5 * 1.224 * 100.0 * 900.0).abs() < 1e-6 && x.abs() < 1e-6);
        // ICORELS von Hand: 2,4*10000/100^2 * 0,25/sqrt(0,75) bei Fn_h = 0,5
        let v = 0.5 * (G * 10.0).sqrt();
        assert!((flachwasser::squat_icorels(10_000.0, 100.0, v, 10.0) - 2.4 * 0.25 / 0.75f64.sqrt()).abs() < 1e-9);
        // Ufersog: Kraft zum Ufer, waechst bei Annaeherung
        assert!(flachwasser::ufereffekt(1000.0, 100.0, 11.0, 3.0, 4.0, 20.0).0 > flachwasser::ufereffekt(1000.0, 100.0, 11.0, 3.0, 4.0, 40.0).0);
    }
    #[test]
    fn gleiter_rueckwaerts_langsam() {
        for id in ["sportboot_mahagoni_75", "motoryacht_24", "polizei_see_11"] { let Some(t) = plan(id) else { continue };
            let mut s = Schiff::aus_plan(&t, &see()).unwrap(); let w = Umwelt { umgebung: see(), ..Default::default() };
            fahre(&mut s, -1.0, 0.0, 120.0, &w); println!("{id} zurueck {:.1} kn", s.zustand.u / KNOTEN);
            assert!(s.zustand.u < -0.5 && s.zustand.u > -0.5 * s.v_entwurf, "{}", s.zustand.u); }
    }
    #[test]
    fn fremde_wasserflaeche_gleich_eigenem_wellenfeld() {
        struct Fremd(seegang::Wellenfeld);
        impl seegang::Wasserflaeche for Fremd {
            fn hoehe(&self, n: f64, o: f64, t: f64) -> f64 { self.0.hoehe(n, o, t) }
            fn vertikal(&self, n: f64, o: f64, t: f64) -> f64 { self.0.orbital(n, o, t).2 }
            fn hs(&self) -> f64 { self.0.hs }
            fn laufrichtung(&self) -> f64 { 0.7 }
        }
        let Some(t) = plan("kuemo_90") else { return };
        // lange Welle: Druckabnahme fast 1, beide Wege muessen nahezu gleich sein
        let wf = seegang::Wellenfeld::regulaer(2.0, 30.0, 0.7, f64::INFINITY);
        let mut a = Schiff::aus_plan(&t, &see()).unwrap(); let mut b = a.clone();
        let wa = Umwelt { umgebung: see(), wellen: Some(wf.clone()), ..Default::default() };
        let wb = Umwelt { umgebung: see(), ..Default::default() }; let f = Fremd(wf);
        for _ in 0..1200 { a.schritt(0.05, &Steuer::default(), &wa); b.schritt_mit(0.05, &Steuer::default(), &wb, Some(&f)); 
            assert!((a.zustand.zeta - b.zustand.zeta).abs() < 0.08 && (a.zustand.phi - b.zustand.phi).abs() < 0.005, "{} {}", a.zustand.zeta, b.zustand.zeta); }
        assert!(b.zustand.zeta.is_finite());
    }
    fn alle_ids() -> Vec<String> { let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Bootsplaene/daten");
        let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path().file_stem().unwrap().to_string_lossy().to_string())
            .filter(|f| !f.ends_with("_teile") && !f.ends_with("_material") && f != "materialbibliothek").collect(); v.sort(); v }

    #[test]
    fn alle_schiffe_mit_stoerung_kursstabil() {
        // Wunsch der Spiel-Sitzung: 120 s voll voraus, 0,5 m/s Wind, kleine Gierstoerung, tief und 13,6 m
        let mut fehler = Vec::new();
        for id in alle_ids() { for tiefe in [f64::INFINITY, 13.6] {
            let mut s = Schiff::aus_plan(&plan(&id).unwrap(), &see()).unwrap();
            if s.schub.is_empty() || s.t0 > 0.85 * tiefe { continue; }
            s.zustand.r = 0.001; let mut um = see(); um.tiefe = tiefe;
            let w = Umwelt { umgebung: um, wind_u10: 0.5, wind_aus: 240f64.to_radians(), ..Default::default() };
            let (mut pm, mut km, mut sq) = (0.0f64, 0.0f64, 0.0f64);
            for i in 0..6000 { let h = ((i as f64 * 0.02 - 2.0) * 0.25).clamp(0.0, 1.0); s.schritt(0.02, &Steuer { hebel: h, ..Default::default() }, &w);
                pm = pm.max(s.zustand.phi.abs()); km = km.max(s.zustand.psi.abs()); sq = sq.max(s.anzeige.squat); }
            println!("{id:24} Tiefe {tiefe:5.1}: {:5.1} kn Rollen {:5.1} Kurs {:6.1} Squat {sq:.2} Flosse {:.3} LT", s.zustand.u / KNOTEN, pm.to_degrees(), km.to_degrees(), s.flosse.0 / (s.l * s.t0));
            if s.stoerungen > 0 || !s.zustand.u.is_finite() { fehler.push(format!("{id} {tiefe}: ungueltig")); }
            if pm.to_degrees() > 10.0 || km.to_degrees() > 30.0 { fehler.push(format!("{id} {tiefe}: Rollen {:.1} Kurs {:.1}", pm.to_degrees(), km.to_degrees())); }
        } }
        assert!(fehler.is_empty(), "{fehler:#?}");
    }
    #[test]
    fn gekentert_erzeugt_keine_energie() {
        // Aus jeder Startlage ohne Antrieb: bleibt endlich, beruhigt sich, kein Wegfliegen
        for id in ["motorboot_65", "lotsenboot_17", "kuemo_90", "weidling_motor", "seenotretter_20"] { for grad in [60.0f64, 100.0, 150.0, 179.0] {
            let mut s = Schiff::aus_plan(&plan(id).unwrap(), &see()).unwrap(); s.zustand.phi = grad.to_radians();
            s.oeffnung = 0.0;   // Energiepruefung am dichten Rumpf; Vollaufen hat einen eigenen Test
            let w = Umwelt { umgebung: see(), ..Default::default() };
            let mut zm = 0.0f64; for _ in 0..6000 { s.schritt(0.02, &Steuer::default(), &w); zm = zm.max(s.zustand.zeta.abs()); }
            println!("{id} Start {grad}: Ende phi {:.1} zeta {:.2}, groesstes zeta {zm:.2}", s.zustand.phi.to_degrees(), s.zustand.zeta);
            assert!(s.stoerungen == 0 && zm < 3.0 * s.d, "{id} {grad}: zeta {zm}");
            assert!(s.zustand.p.abs() < 0.05 && s.zustand.w.abs() < 0.1, "{id} {grad}: kommt nicht zur Ruhe p {} w {}", s.zustand.p, s.zustand.w);
        } }
    }
    #[test]
    fn wilde_eingaben_bleiben_endlich() {
        for id in alle_ids() { let mut s = Schiff::aus_plan(&plan(&id).unwrap(), &see()).unwrap();
            let hs = (0.06 * s.l).min(6.0);
            let wf = seegang::Wellenfeld::jonswap(hs, 4.5 * hs.sqrt(), 3.3, 1.0, 2.0, f64::INFINITY, 8, 3, 11);
            let mut um = see(); um.tiefe = 1.6 * s.t0 + 0.3; um.stroemung_n = 2.0;
            let w = Umwelt { umgebung: um, wind_u10: 35.0, wind_aus: 2.0, wellen: Some(wf), ufer: 5.0, ..Default::default() };
            for i in 0..1500 { let a = (i as f64 * 0.7).sin(); s.schritt(0.04, &Steuer { hebel: a.signum(), ruder: 2.0 * a, bugstrahl: -3.0 * a }, &w); }
            let z = &s.zustand; assert!(s.stoerungen == 0, "{id}: {} ungueltige Schritte", s.stoerungen);
            assert!(z.u.abs() < 60.0 && z.zeta.abs() < 60.0 && z.n.is_finite() && z.phi.is_finite(), "{id}: {z:?}"); }
    }
    #[test]
    fn grosse_schiffe_volle_fahrt_kursstabil() {
        // Erst 900 s auf Endfahrt, dann 120 s Stoerung. Gleiche Grenzen wie der Anfahrtest (Rollen 10, Kurs 30 Grad)
        let mut fehler = Vec::new();
        for id in alle_ids() { let mut s = Schiff::aus_plan(&plan(&id).unwrap(), &see()).unwrap();
            if s.l < 30.0 || s.schub.is_empty() { continue; }
            fahre(&mut s, 1.0, 0.0, 900.0, &Umwelt { umgebung: see(), ..Default::default() });
            s.zustand.psi = 0.0; s.zustand.r = 0.001;
            let w = Umwelt { umgebung: see(), wind_u10: 0.5, wind_aus: 240f64.to_radians(), ..Default::default() };
            let (mut pm, mut km) = (0.0f64, 0.0f64);
            for _ in 0..2400 { s.schritt(0.05, &Steuer { hebel: 1.0, ..Default::default() }, &w); pm = pm.max(s.zustand.phi.abs()); km = km.max(s.zustand.psi.abs()); }
            println!("{id:24} volle Fahrt {:5.1} kn Rollen {:4.1} Kurs {:5.1}", s.zustand.u / KNOTEN, pm.to_degrees(), km.to_degrees());
            if pm.to_degrees() > 10.0 || km.to_degrees() > 30.0 { fehler.push(format!("{id}: Rollen {:.1} Kurs {:.1}", pm.to_degrees(), km.to_degrees())); } }
        assert!(fehler.is_empty(), "{fehler:#?}");
    }
    #[test]
    fn gleitboot_legt_sich_in_die_kurve() {
        // Fall der Linux-Sitzung 4.12.: Vollgas, ab 20 s Ruder 35 Grad, Wind 4,5 m/s aus 240 Grad. Vorher: Kraengung nach aussen, gekentert.
        // Erwartung (vor dem Lauf festgelegt): nach innen geneigt (Vorzeichen wie Drehung), 5-25 Grad, nicht gekentert, weiter in Fahrt.
        for ruder in [35f64, -35.0] {
            let mut s = Schiff::aus_plan(&plan("motorboot_65").unwrap(), &Umgebung::default()).unwrap();
            let w = Umwelt { wind_u10: 4.5, wind_aus: 240f64.to_radians(), ..Default::default() };
            let mut pm = 0.0f64;
            for i in 0..6000 { let t = i as f64 * 0.01;
                s.schritt(0.01, &Steuer { hebel: ((t - 2.0) * 0.25).clamp(0.0, 1.0), ruder: if t >= 20.0 { ruder.to_radians() } else { 0.0 }, ..Default::default() }, &w);
                if t >= 20.0 { pm = pm.max(s.zustand.phi.abs()); } }
            let z = &s.zustand; let innen = z.phi * z.r;
            println!("Ruder {ruder}: Kraengung {:.1} Grad, max {:.1}, {:.1} kn", z.phi.to_degrees(), pm.to_degrees(), z.u / KNOTEN);
            assert!(innen > 0.0 && (5.0..25.0).contains(&z.phi.to_degrees().abs()) && pm.to_degrees() < 30.0 && z.u / KNOTEN > 15.0);
        }
    }
    #[test]
    fn punkt_erde_stimmt_mit_hydrostatik() {
        let mut s = Schiff::aus_plan(&plan("motorboot_65").unwrap(), &Umgebung::default()).unwrap();
        // G liegt auf G; Kiel bei lcg in Ruhe eine Eintauchung unter Wasser (bis auf den Ruhetrimm)
        let g = s.punkt_erde(s.lcg, 0.0, s.kg); let (pos, _) = s.lage_g();
        assert!((g[0] - pos[0]).abs() < 1e-12 && (g[2] - pos[2]).abs() < 1e-12);
        assert!((s.punkt_erde(s.lcg, 0.0, 0.0)[2] - (s.kg - s.tiefgang_bei_g() - s.kg * s.th0.cos())).abs() < 1e-9 && s.th0.abs() < 0.1);
        // Kurs Ost (psi 90 Grad): Bug liegt oestlich; Rollen 10 Grad Stb tief: Backbord-Deck hoeher als Steuerbord-Deck
        s.zustand.psi = PI / 2.0; s.zustand.phi = 10f64.to_radians(); s.zustand.theta = 0.05;
        let (bug, heck) = (s.punkt_erde(s.l, 0.0, s.kg), s.punkt_erde(0.0, 0.0, s.kg));
        assert!(bug[1] > heck[1] && bug[2] < heck[2], "Bug ostwaerts und (theta > 0) tiefer");
        let (bb, sb) = (s.punkt_erde(s.lcg, 1.0, 1.0), s.punkt_erde(s.lcg, -1.0, 1.0));
        assert!(bb[2] > sb[2]);
        // Hoehe identisch mit der Formel der Hydrostatik (Abschnitt "Lage des Schiffs")
        for &(x, y, zz) in &[(0.5, 0.8, 1.2), (5.0, -1.0, 0.1), (3.0, 0.0, 2.0)] {
            let (ph, th) = (s.zustand.phi, s.th0 + s.zustand.theta);
            let h = s.kg - s.tiefgang_bei_g() + ((zz - s.kg) * ph.cos() + y * ph.sin()) * th.cos() - (x - s.lcg) * th.sin();
            assert!((s.punkt_erde(x, y, zz)[2] - h).abs() < 1e-9);
        }
        // Abstaende bleiben erhalten (reine Drehung)
        let (a, b) = (s.punkt_erde(1.0, 0.5, 0.3), s.punkt_erde(4.0, -0.7, 1.1));
        let d = ((a[0]-b[0]).powi(2) + (a[1]-b[1]).powi(2) + (a[2]-b[2]).powi(2)).sqrt();
        assert!((d - (9.0f64 + 1.44 + 0.64).sqrt()).abs() < 1e-9);
    }
    struct Feld(Box<dyn Fn(f64, f64) -> (f64, f64)>);
    impl Stroemungsfeld for Feld { fn stroemung(&self, n: f64, o: f64) -> (f64, f64) { (self.0)(n, o) } }
    #[test]
    fn stroemungsfeld_gleichfoermig_wie_umgebung_und_scherung_dreht() {
        let id = "kuemo_90";
        // 1) gleichfoermiges Feld = bisherige Umgebungsstroemung
        let mut a = Schiff::aus_plan(&plan(id).unwrap(), &see()).unwrap(); let mut b = a.clone();
        let mut um = see(); um.stroemung_n = 0.6; um.stroemung_o = -0.8;
        let w_a = Umwelt { umgebung: um, ..Default::default() }; let w_b = Umwelt { umgebung: see(), ..Default::default() };
        let f = Feld(Box::new(|_, _| (0.6, -0.8)));
        for _ in 0..1200 { let st = Steuer { hebel: 0.5, ruder: 0.1, ..Default::default() };
            a.schritt(0.05, &st, &w_a); b.schritt_voll(0.05, &st, &w_b, None, Some(&f)); }
        let (za, zb) = (&a.zustand, &b.zustand);
        assert!((za.n - zb.n).abs() < 1e-9 && (za.o - zb.o).abs() < 1e-9 && (za.psi - zb.psi).abs() < 1e-12);
        // 2) Scherstroemung (Erwartung vorher festgelegt): Kurs Nord, ohne Fahrt, Strom nach Osten nur vorn (Bug-Hälfte 1 m/s, Heck 0):
        //    der Bug wird nach Osten gedrückt -> Kurs dreht im Uhrzeigersinn (psi > 0), und das Schiff versetzt nach Osten.
        let mut c = Schiff::aus_plan(&plan(id).unwrap(), &see()).unwrap();
        let f = Feld(Box::new(|n, _| (0.0, if n > 0.0 { 1.0 } else { 0.0 })));
        for _ in 0..1200 { c.schritt_voll(0.05, &Steuer::default(), &w_b, None, Some(&f)); }
        println!("Scherung: Kurs {:.1} Grad, Versatz Ost {:.1} m", c.zustand.psi.to_degrees(), c.zustand.o);
        assert!(c.zustand.psi > 5f64.to_radians() && c.zustand.o > 1.0 && c.stoerungen == 0);
    }
    #[test]
    fn vollaufen_nur_wenn_deck_unter_wasser() {
        // Erwartung vorher festgelegt: aufrecht in ruhigem Wasser dringt bei keinem Schiff Wasser ein;
        // das gekenterte Motorboot laeuft voll und sinkt (zeta > Seitenhoehe), ohne ungueltige Werte.
        let w = Umwelt { umgebung: see(), ..Default::default() };
        for id in alle_ids() { let mut s = Schiff::aus_plan(&plan(&id).unwrap(), &see()).unwrap();
            for _ in 0..600 { s.schritt(0.05, &Steuer { hebel: 0.5, ..Default::default() }, &w); }
            assert!(s.wasser_innen == 0.0, "{id}: {} m3 Wasser aufrecht", s.wasser_innen); }
        let mut s = Schiff::aus_plan(&plan("motorboot_65").unwrap(), &see()).unwrap(); s.zustand.phi = 179f64.to_radians();
        for _ in 0..6000 { s.schritt(0.02, &Steuer::default(), &w); }
        println!("gekentert: {:.2} m3 Wasser von {:.2}, zeta {:.1} m", s.wasser_innen, s.raum, s.zustand.zeta);
        assert!(s.wasser_innen > 0.5 * s.raum && s.zustand.zeta > s.d && s.stoerungen == 0);
    }

    #[test]
    fn eigenperioden_wie_ausschwingen() {
        // Erwartung vorher festgelegt: Ausschwingen aus 0,1 m Tauchen bzw. 3 Grad Rollen in ruhigem Wasser, ohne Fahrt.
        // Gemessene Periode (Abstand der ersten zwei Nulldurchgaenge gleicher Richtung) innerhalb 15 % der Formel
        // (Daempfung verlaengert die Periode nur wenig).
        let w = Umwelt { umgebung: see(), ..Default::default() };
        for id in ["motorboot_65", "fischkutter_20", "kuemo_90", "feeder_140"] {
            let s0 = Schiff::aus_plan(&plan(&id).unwrap(), &see()).unwrap();
            let (t3, t4, _) = s0.eigenperioden();
            for (achse, soll) in [(0, t3), (1, t4)] {
                let mut s = s0.clone();
                if achse == 0 { s.zustand.zeta = 0.1; } else { s.zustand.phi = 3f64.to_radians(); }
                let dt = soll / 400.0; let mut alt = 1.0; let mut nd = vec![]; let mut t = 0.0;
                while nd.len() < 2 && t < 6.0 * soll { s.schritt(dt, &Steuer::default(), &w); t += dt;
                    let v = if achse == 0 { s.zustand.zeta } else { s.zustand.phi };
                    if alt > 0.0 && v <= 0.0 { nd.push(t); } alt = v; }
                assert!(nd.len() == 2, "{id} Achse {achse}: kein Ausschwingen");
                let ist = nd[1] - nd[0];
                println!("{id} Achse {achse}: Formel {soll:.2} s, gemessen {ist:.2} s");
                assert!((ist / soll - 1.0).abs() < 0.15, "{id} Achse {achse}: {ist:.2} statt {soll:.2} s");
            }
        }
    }

    struct Strand(f64);
    impl Tiefenfeld for Strand { fn tiefe(&self, n: f64, _o: f64) -> f64 { (2.7 - (n - 300.0).max(0.0) / self.0).min(2.7) } }

    #[test]
    fn auflaufen_mit_tiefenfeld() {
        // Erwartung vorher festgelegt: Motorboot mit Vollgas auf Sandstrand 1:40 und 1:10 rutscht hinauf und bleibt liegen
        // (Antrieb aus, sobald ausser Wasser); kein Sprung: G steigt hoechstens so hoch wie der Strand am Halteort + 0,5 m,
        // Trimm folgt dem Hang (< 15 Grad), am Ende Stillstand, keine ungueltigen Werte.
        let w = Umwelt::default(); let st = Steuer { hebel: 1.0, ..Default::default() };
        for k in [40.0, 10.0] {
            let mut s = Schiff::aus_plan(&plan("motorboot_65").unwrap(), &see()).unwrap(); let feld = Strand(k);
            let (mut hmax, mut tmax) = (f64::MIN, 0f64);
            for _ in 0..5000 { s.schritt_felder(0.01, &st, &w, &Felder { tiefe: Some(&feld), ..Default::default() });
                let ([_, _, gh], [_, nick, _]) = s.lage_g(); hmax = hmax.max(gh - (s.kg - s.t0)); tmax = tmax.max(nick.abs()); }
            let ([gn, _, _], _) = s.lage_g(); let strand = -feld.tiefe(gn, 0.0);
            println!("1:{k}: liegt bei n {gn:.0} m, Strand {strand:.2} m ueber Wasser, G max {hmax:.2} m, Nicken max {:.1} Grad, u {:.2}", tmax.to_degrees(), s.zustand.u);
            assert!(strand > 0.0, "nicht aufgelaufen");
            assert!(hmax < strand + 0.5 && tmax < 15f64.to_radians() && s.zustand.u.abs() < 0.1 && s.stoerungen == 0);
        }
    }

    #[test]
    fn schiff_im_grund_wird_nicht_geschleudert() {
        // Erwartung vorher festgelegt: Kuemo (Tiefgang 5,8 m) beginnt in 2,7 m Wasser, steckt also 3 m im Grund. Es setzt auf
        // (G hebt sich um etwa Tiefgang - Wassertiefe) und wird nicht geschleudert: G hoechstens 0,5 m darueber.
        struct Flach; impl Tiefenfeld for Flach { fn tiefe(&self, _n: f64, _o: f64) -> f64 { 2.7 } }
        let mut s = Schiff::aus_plan(&plan("kuemo_90").unwrap(), &see()).unwrap(); let w = Umwelt::default();
        let soll = s.t0 - 2.7; let mut hmax = f64::MIN;
        for _ in 0..3000 { s.schritt_felder(0.01, &Steuer::default(), &w, &Felder { tiefe: Some(&Flach), ..Default::default() });
            let ([_, _, gh], _) = s.lage_g(); hmax = hmax.max(gh - (s.kg - s.t0)); }
        println!("aufgesetzt: G max {hmax:.2} m, erwartet etwa {soll:.2} m");
        assert!(hmax < soll + 0.5 && hmax > soll - 0.5 && s.stoerungen == 0);
    }

    #[test]
    fn auf_land_versetzt_wird_nicht_geschleudert() {
        // Meldung Spiel (Szenario bruecke): Motorboot mit zeta 0 auf Land 2,7 m ueber Wasser versetzt -> flog 9 m und stand auf dem Heck.
        // Erwartung vorher festgelegt: es liegt nach 5 s ruhig auf dem Land (G hoechstens 0,3 m ueber der Endlage, Trimm < 10 Grad).
        struct Land; impl Tiefenfeld for Land { fn tiefe(&self, _n: f64, _o: f64) -> f64 { -2.7 } }
        let mut s = Schiff::aus_plan(&plan("motorboot_65").unwrap(), &see()).unwrap(); let w = Umwelt::default();
        let mut hmax = f64::MIN; let mut tmax = 0f64;
        for _ in 0..500 { s.schritt_felder(0.01, &Steuer::default(), &w, &Felder { tiefe: Some(&Land), ..Default::default() });
            let ([_, _, gh], [_, nick, _]) = s.lage_g(); hmax = hmax.max(gh); tmax = tmax.max(nick.abs()); }
        let ([_, _, gh], _) = s.lage_g();
        println!("auf Land: G Ende {gh:.2} m, G max {hmax:.2} m, Nicken max {:.1} Grad", tmax.to_degrees());
        assert!(hmax < gh + 0.3 && tmax < 10f64.to_radians() && s.stoerungen == 0);
    }
}
