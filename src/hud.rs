//! Anzeige oben links. Nur ASCII-Zeichen, weil die eingebaute Schrift
//! keine Umlaute/Gradzeichen enthaelt (eigene Schrift kommt spaeter).

use bevy::prelude::*;

use crate::boat::Boat;
use crate::chart::{ChartMode, ChartView};
use crate::coast::Coast;
use crate::daynight::DayTime;
use crate::geo;
use crate::ocean::Ocean;
use crate::seamarks::Seamark;

#[derive(Component)]
pub struct HudText;

/// H schaltet: kompakt -> ausfuehrlich (mit Hilfe) -> aus
#[derive(Resource, Default, PartialEq, Eq, Clone, Copy)]
pub enum HudMode {
    #[default]
    Compact,
    Full,
    Off,
}

pub fn hud_input(keys: Res<ButtonInput<KeyCode>>, mut mode: ResMut<HudMode>) {
    if keys.just_pressed(KeyCode::KeyH) {
        *mode = match *mode {
            HudMode::Compact => HudMode::Full,
            HudMode::Full => HudMode::Off,
            HudMode::Off => HudMode::Compact,
        };
    }
}

pub fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: 15.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(12.0),
            left: Val::Px(12.0),
            padding: UiRect::all(Val::Px(10.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.05, 0.1, 0.55)),
        HudText,
    ));
}

#[allow(clippy::too_many_arguments)]
pub fn update_hud(
    ocean: Res<Ocean>,
    coast: Res<Coast>,
    daytime: Res<DayTime>,
    mode: Res<HudMode>,
    chart: Option<Res<ChartView>>,
    boat_q: Query<(&Transform, &Boat)>,
    marks: Query<(&Transform, &Seamark)>,
    mut text_q: Query<(&mut Text, &mut Node), With<HudText>>,
) {
    let Ok((tf, boat)) = boat_q.single() else {
        return;
    };
    let Ok((mut text, mut node)) = text_q.single_mut() else {
        return;
    };
    // Bei grosser Seekarte und im Modus "aus" ausblenden
    let chart_full = chart.is_some_and(|c| c.mode == ChartMode::Full);
    let display = if *mode == HudMode::Off || chart_full { Display::None } else { Display::Flex };
    if node.display != display {
        node.display = display;
    }
    if display == Display::None {
        return;
    }

    let horiz = Vec2::new(boat.velocity.x, boat.velocity.z);
    let knots = horiz.length() * 1.943_844;
    let f = tf.forward();
    let heading = compass(f.x, f.z);
    let cog = if horiz.length() > 0.3 { compass(horiz.x, horiz.y) } else { heading };
    let (lat, lon) = geo::local_to_latlon(tf.translation.x, tf.translation.z);
    // Echolot: Steine/Wracks unter dem Boot eingerechnet
    let depth = coast.hard_depth(tf.translation.x, tf.translation.z);
    let shore = -coast.signed_distance(tf.translation.x, tf.translation.z);
    let source = if coast.has_real_depth() { "EMODnet" } else { "Schätzung" };
    let depth_text = if depth > 0.0 {
        format!("{depth:4.1} m ({source}), Küste {:.0} m", shore.max(0.0))
    } else {
        "AUF GRUND / an Land".to_string()
    };

    // Naechstes Seezeichen (Dalben/Pfaehle ueberspringen, die sind zu zahlreich)
    let here = Vec2::new(tf.translation.x, tf.translation.z);
    let nearest = marks
        .iter()
        .filter(|(_, m)| !m.label.starts_with("Pfahl") && !m.label.starts_with("Dalben"))
        .map(|(t, m)| {
            let rel = Vec2::new(t.translation.x, t.translation.z) - here;
            (rel.length(), compass(rel.x, rel.y), &m.label)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let mark_text = match nearest {
        Some((dist, bearing, label)) if dist < 3_000.0 => {
            format!("{label}\n          {dist:.0} m in Peilung {bearing:03.0}")
        }
        _ => "keins in der Nähe".to_string(),
    };

    let rudder_deg = boat.rudder * 35.0;
    let rudder_side = if rudder_deg > 0.5 {
        "Stb"
    } else if rudder_deg < -0.5 {
        "Bb"
    } else {
        ""
    };
    let throttle = if boat.throttle.abs() < 0.01 {
        "Leerlauf".to_string()
    } else if boat.throttle > 0.0 {
        format!("{:.0} % voraus", boat.throttle * 100.0)
    } else {
        format!("{:.0} % zurück", -boat.throttle * 100.0)
    };

    // Stroemung (nur in Fluessen): Staerke und Richtung, wohin sie setzt
    let cur = coast.current(tf.translation.x, tf.translation.z);
    let current_text = if cur.length() > 0.1 {
        format!("   Strom {:.1} kn nach {:03.0}", cur.length() * 1.943_844, compass(cur.x, cur.y))
    } else {
        String::new()
    };
    if *mode == HudMode::Compact {
        let s = format!(
            "{knots:4.1} kn   Kurs {heading:03.0}   Gas {throttle}   Ruder {:.0} {rudder_side}\n\
             Tiefe {}   {} {}{current_text}\n\
             H Hilfe & Steuerung",
            rudder_deg.abs(),
            if depth > 0.0 { format!("{depth:.1} m") } else { "AUF GRUND".into() },
            daytime.clock(),
            daytime.phase_name(),
        );
        if text.0 != s {
            text.0 = s;
        }
        return;
    }

    text.0 = format!(
        "MARITIM  Prototyp                                   (H: weniger)\n\
         \n\
         Fahrt     {knots:5.1} kn\n\
         Kurs      {heading:03.0}   (KueG {cog:03.0})\n\
         Gas       {throttle}\n\
         Ruder     {:2.0} {rudder_side}\n\
         Position  {}\n\
         Tiefe     {depth_text}\n\
         Seezeichen {mark_text}\n\
         Uhrzeit   {} ({}){}\n\
         Seegang   {} (Hs {:.1} m), Wind aus {:03.0}\n\
         Daten: Küste, Seezeichen, Gebäude © OpenStreetMap-Mitwirkende / OpenSeaMap (ODbL),\n\
         Tiefen EMODnet Bathymetry (CC BY 4.0), Gelände Copernicus DEM © DLR/Airbus, EU/ESA,\n\
         Satellitenbild Sentinel-2 cloudless 2016 by EOX (CC BY 4.0), Luftbilder © GeoBasis-DE/LVermGeo SH/CC BY 4.0\n\
         \n\
         W/S Gas   A/D Ruder   Q/E Bugstrahlruder   Leertaste Leerlauf   R Reset\n\
         0-6 Seegang   N Tageszeit   T Zeitraffer   M Seekarte (aus/mini/gross)   K Karte gross\n\
         V Steuerstand   P Blick auf Plotter   Bild auf/ab Kartenzoom\n\
         Karte: U Kurs oben   Rechtsklick Wegpunkt   Ruecktaste/Entf Route loeschen   I Peillinie   , . Flachwasser-Alarm\n\
         Maus ziehen Kamera   Mausrad Zoom   C Kamera zurücksetzen   Esc Einstellungen\n\
         O Radar (1,5 / 3 / 6 sm / aus)   L Ton an/aus   B Schiff wechseln (im Stillstand)   F5 Spielstand speichern   F9 Spielstand laden   J Auftragsbrett (F1-F4, F6, F7 annehmen)   X Auftrag abbrechen",
        rudder_deg.abs(),
        geo::format_position(lat, lon),
        daytime.clock(),
        daytime.phase_name(),
        if daytime.running { ", Zeitraffer" } else { "" },
        ocean.sea_state,
        ocean.significant_height(),
        ocean.wind_from_deg,
    );
}

/// Richtungsvektor (x = Ost, z = Sued) -> Kompasskurs 0..360.
fn compass(x: f32, z: f32) -> f32 {
    let deg = x.atan2(-z).to_degrees();
    if deg < 0.0 {
        deg + 360.0
    } else {
        deg
    }
}
