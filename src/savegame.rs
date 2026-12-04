//! Spielstand: F5 speichert, F9 laedt (Position, Kurs, Datum/Uhrzeit, Route).
//! Datei: spielstand.txt im Startordner, einfaches Textformat "schluessel = wert".

use bevy::prelude::*;

use crate::boat::Boat;
use crate::chart::nav::Route;
use crate::chart::to_chart;
use crate::daynight::DayTime;
use crate::geo;

const FILE: &str = "spielstand.txt";
const TOAST_SECS: f32 = 2.5;

#[derive(Component)]
pub struct Toast {
    until: f32,
}

pub fn spawn_toast(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: 20.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(60.0),
            left: Val::Percent(42.0),
            padding: UiRect::all(Val::Px(10.0)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.05, 0.1, 0.75)),
        GlobalZIndex(9),
        Toast { until: 0.0 },
    ));
}

/// Kurze Meldung unten in der Mitte (auch fuer andere Module, z. B. walk.rs).
pub fn show_toast(toast: &mut Query<(&mut Text, &mut Node, &mut Toast)>, now: f32, msg: String) {
    show(toast, now, msg);
}

fn show(toast: &mut Query<(&mut Text, &mut Node, &mut Toast)>, now: f32, msg: String) {
    if let Ok((mut t, mut n, mut toast)) = toast.single_mut() {
        t.0 = msg;
        n.display = Display::Flex;
        toast.until = now + TOAST_SECS;
    }
}

fn save_text(tf: &Transform, day: &DayTime, route: &Route, money: f32, ship: Option<usize>) -> String {
    let (lat, lon) = geo::local_to_latlon(tf.translation.x, tf.translation.z);
    let f = tf.forward();
    let heading = f.x.atan2(-f.z).to_degrees().rem_euclid(360.0);
    let mut s = format!(
        "# Maritim Spielstand\nbreite = {lat:.7}\nlaenge = {lon:.7}\nkurs = {heading:.1}\n\
         uhrzeit = {:.4}\njahr = {}\ntag = {}\n",
        day.hour, day.year, day.day_of_year
    );
    for p in &route.points {
        let (lat, lon) = geo::local_to_latlon(p.x, -p.y);
        s += &format!("wegpunkt = {lat:.7} {lon:.7}\n");
    }
    s += &format!("aktiver_wegpunkt = {}\n", route.active);
    s += &format!("geld = {money:.0}\n");
    // Schiff als Nummer in der Typenliste, -1 = Motorboot
    s += &format!("schiff = {}\n", ship.map(|i| i as i64).unwrap_or(-1));
    s
}

#[allow(clippy::too_many_arguments)]
pub fn savegame_input(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut day: ResMut<DayTime>,
    mut route: ResMut<Route>,
    mut econ: ResMut<crate::missions::Economy>,
    mut player: ResMut<crate::ships::PlayerShip>,
    mut boat: Query<(&mut Boat, &mut Transform)>,
    mut toast: Query<(&mut Text, &mut Node, &mut Toast)>,
) {
    let now = time.elapsed_secs();
    // Meldung nach einiger Zeit ausblenden
    if let Ok((_, mut n, t)) = toast.single_mut() {
        if n.display != Display::None && now > t.until {
            n.display = Display::None;
        }
    }
    let Ok((mut b, mut tf)) = boat.single_mut() else {
        return;
    };

    if keys.just_pressed(KeyCode::F5) {
        let msg = match std::fs::write(FILE, save_text(&tf, &day, &route, econ.money, player.index())) {
            Ok(()) => "Spielstand gespeichert (F9 laedt)".to_string(),
            Err(e) => format!("Speichern fehlgeschlagen: {e}"),
        };
        show(&mut toast, now, msg);
    }

    if keys.just_pressed(KeyCode::F9) {
        let Ok(text) = std::fs::read_to_string(FILE) else {
            show(&mut toast, now, "Kein Spielstand vorhanden (F5 speichert)".into());
            return;
        };
        let (mut lat, mut lon, mut heading) = (None, None, 0.0f32);
        let mut points = Vec::new();
        let mut active = 0usize;
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "breite" => lat = v.parse::<f64>().ok(),
                "laenge" => lon = v.parse::<f64>().ok(),
                "kurs" => heading = v.parse().unwrap_or(0.0),
                "uhrzeit" => day.hour = v.parse::<f32>().unwrap_or(day.hour).rem_euclid(24.0),
                "jahr" => day.year = v.parse().unwrap_or(day.year),
                "tag" => day.day_of_year = v.parse::<u32>().unwrap_or(day.day_of_year).clamp(1, 366),
                "aktiver_wegpunkt" => active = v.parse().unwrap_or(0),
                "geld" => econ.money = v.parse().unwrap_or(econ.money),
                "schiff" => {
                    let i: i64 = v.parse().unwrap_or(-1);
                    // Wechsel uebernimmt das System switch_ship im naechsten Bild
                    player.request = Some((i >= 0).then_some(i as usize));
                }
                "wegpunkt" => {
                    let n: Vec<f64> = v.split_whitespace().filter_map(|s| s.parse().ok()).collect();
                    if n.len() == 2 {
                        let (x, z) = geo::latlon_to_local(n[0], n[1]);
                        points.push(to_chart(x, z));
                    }
                }
                _ => {}
            }
        }
        let (Some(lat), Some(lon)) = (lat, lon) else {
            show(&mut toast, now, "Spielstand fehlerhaft".into());
            return;
        };
        b.reset(&mut tf);
        let (x, z) = geo::latlon_to_local(lat, lon);
        // Drehung um die Hochachse: Kompasskurs k -> Winkel -k
        *tf = Transform::from_xyz(x, 0.3, z).with_rotation(Quat::from_rotation_y(-heading.to_radians()));
        let n = points.len();
        route.set(points, active.min(n));
        show(&mut toast, now, format!("Spielstand geladen ({} {})", geo::format_position(lat, lon), day.clock()));
    }
}
