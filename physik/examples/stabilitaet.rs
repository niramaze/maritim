// Stabilitaetsbericht aller Plaene -> ../Bootsplaene/STABILITAET.md (wird erzeugt, nicht von Hand aendern)
use maritim_physik::{schiff::*, wasser::*, hydrostatik};
fn main() {
    let mut ids: Vec<String> = std::fs::read_dir("../Bootsplaene/daten").unwrap().filter_map(|e| { let n = e.ok()?.file_name().into_string().ok()?;
        (n.ends_with(".txt") && !n.ends_with("_material.txt") && !n.ends_with("_teile.txt") && n != "materialbibliothek.txt").then(|| n.trim_end_matches(".txt").to_string()) }).collect();
    ids.sort();
    let w: Vec<f64> = (0..=18).map(|i| i as f64 * 5.0).collect();
    let mut md = String::from("# Stabilität der Pläne\n\nErzeugt mit `cargo run --release --example stabilitaet` (Physik ");
    md += env!("CARGO_PKG_VERSION");
    md += "). Leerschiff bzw. Plan-Beladung, Seewasser 1025 kg/m³, freie Trimmung.\n\
GZ = aufrichtender Hebelarm aus den Spanten (Rumpf bis Deck dicht, Aufbauten ohne Auftrieb, freie Oberflächen in den Spalten *korr*).\n\
Kenterwinkel = erster Winkel, ab dem GZ ≤ 0 (bis 90° gerechnet). Deck taucht ein = Deckskante beim Schwerpunkt erreicht das Wasser (Ruhelage).\n\
Eigenperioden ohne Dämpfung, Zusatzmassen geschätzt (Tauchen 0,8, Rollen 0,2, Stampfen 0,8). Massgebend für Spielphysik sind die Plan-Werte.\n\
Freie Oberflächen: alle Tanks aus `[tanks]` teilgefüllt, Tank = Rechteck aus der Plan-Box, GG' = Σ ρ·l·b³/12 / Masse, GZ korr = GZ − GG'·sin φ \
(Dichten Diesel 840, Benzin 740, Wasser/Abwasser 1000 kg/m³). Ohne Längsschotte im Tank gerechnet: obere Schranke der Wirkung.\n\n\
| Schiff | L m | Masse t | GM m | GZ 10° | GZ 20° | GZ 30° | GZ 45° | GZ 60° | GZ max m bei ° | Kenterwinkel ° | Deck taucht ein ° | T Tauchen s | T Rollen s | T Stampfen s | GG' frei m | GM korr m | GZ 30° korr | Kenterwinkel korr ° |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n";
    for id in ids {
        let txt = std::fs::read_to_string(format!("../Bootsplaene/daten/{id}.txt")).unwrap();
        let Ok(s) = Schiff::aus_plan(&txt, &Umgebung::default()) else { continue };
        let gz = hydrostatik::gz_kurve(&s.rumpf, s.rho, s.masse, s.lcg, s.kg, &w);
        let g = |a: f64| gz.iter().find(|p| p.0 == a).map(|p| p.1).unwrap_or(f64::NAN);
        let (wm, gm_) = gz.iter().fold((0.0, f64::MIN), |m, p| if p.1 > m.1 { (p.0, p.1) } else { m });
        let kenter = gz.iter().skip(1).find(|p| p.1 <= 0.0).map(|p| format!("{:.0}", p.0)).unwrap_or("> 90".into());
        let deck = (s.d - s.t0).max(0.0) / (s.b / 2.0); let deck = deck.atan().to_degrees();
        let (t3, t4, t5) = s.eigenperioden();
        // Freie Oberflaechen: alle Tanks teilgefuellt angenommen (Plan: 90 %), Rechteck l*b^3/12 aus der Tank-Box.
        let mut fsm = 0.0; let mut in_t = false;
        for z in txt.lines() { let z = z.trim();
            if z.starts_with('[') { in_t = z.starts_with("[tanks]"); continue; }
            if !in_t || z.is_empty() || z.starts_with('#') { continue; }
            let f: Vec<&str> = z.split(';').map(|x| x.trim()).collect(); if f.len() < 6 { continue; }
            let zahl = |s: &str| -> Vec<f64> { s.split_whitespace().filter_map(|v| v.parse().ok()).collect() };
            let (xs, ys) = (zahl(f[3]), zahl(f[4])); if xs.len() < 2 || ys.len() < 2 { continue; }
            let rho_t = match f[1] { "Diesel" => 840.0, "Benzin" => 740.0, _ => 1000.0 };
            fsm += rho_t * (xs[1] - xs[0]).abs() * (ys[1] - ys[0]).abs().powi(3) / 12.0; }
        let gg = fsm / s.masse;
        let kk = gz.iter().skip(1).find(|p| p.1 - gg * p.0.to_radians().sin() <= 0.0).map(|p| format!("{:.0}", p.0)).unwrap_or("> 90".into());
        md += &format!("| {id} | {:.1} | {:.1} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} bei {wm:.0} | {kenter} | {deck:.0} | {t3:.1} | {t4:.1} | {t5:.1} | {gg:.2} | {:.2} | {:.2} | {kk} |\n",
            s.l, s.masse / 1000.0, s.gm, g(10.0), g(20.0), g(30.0), g(45.0), g(60.0), gm_, s.gm - gg, g(30.0) - gg * 0.5);
    }
    md += "\nHinweis: Kenterwinkel unter etwa 50° oder GZ max unter 0,2 m gelten bei Seeschiffen als knapp (IMO-Kriterien verlangen u. a. GZ ≥ 0,2 m bei ≥ 30°, \
GZ-Maximum bei ≥ 25°, GM ≥ 0,15 m; Quelle: IMO IS-Code 2008, Teil A 2.2, aus Fachwissen, nicht abgerufen). Binnen- und Kleinfahrzeuge haben andere Regeln.\n";
    std::fs::write("../Bootsplaene/STABILITAET.md", md).unwrap();
    println!("geschrieben");
}
