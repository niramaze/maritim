//! KI-Schiffsverkehr: Schiffe nach echten Typen fahren auf Routen entlang
//! der echten Fahrwasser der Kieler Foerde. Einfaches, robustes Verhalten:
//! Wegpunkt anfahren mit begrenzter Drehrate, an den Enden Liegezeit,
//! dann zurueck (Pendelverkehr). Steht das Spielerboot im Weg, wird langsamer gefahren.
//! In der Seekarte erscheinen die Schiffe als AIS-Dreiecke mit Namen.
//! Namen sind erfunden (keine echten Reedereien).

use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::boat::Boat;
use crate::chart::nav::ChartGizmos;
use crate::chart::{layer, to_chart, ChartView};
use crate::coast::{water_height_base, Coast};
use crate::geo;
use crate::missions::snap_to_water;
use crate::ocean::Ocean;
use crate::ships::{self, Role};

const KN: f32 = 0.514_444;

#[derive(Component)]
pub struct AiShip {
    pub name: String,
    #[allow(dead_code)] // fuer AIS-Details (spaeter)
    pub type_name: &'static str,
    pub length: f32,
    pub beam: f32,
    route: Vec<Vec2>,
    target: usize,
    forward: bool,
    cruise: f32,
    speed: f32,
    /// Kurs in Bogenmass (0 = Nord, im Uhrzeigersinn)
    heading: f32,
    pos: Vec2,
    wait: f32,
    dwell: f32,
}

impl AiShip {
    pub fn pos(&self) -> Vec2 {
        self.pos
    }
    pub fn heading(&self) -> f32 {
        self.heading
    }
    pub fn speed(&self) -> f32 {
        self.speed
    }
}

#[derive(Component)]
pub struct AisLabel(Entity);

/// (Name, Rolle, Route als Breite/Laenge, Liegezeit an den Enden in s)
fn routes() -> Vec<(&'static str, Role, Vec<(f64, f64)>, f32)> {
    // Hauptfahrwasser Kiel - Ostsee (Innenfoerde - Friedrichsort - Aussenfoerde - Leuchtturm)
    let fairway = vec![
        (54.3160, 10.1395),
        (54.3330, 10.1500),
        (54.3520, 10.1600),
        (54.3700, 10.1700),
        (54.3880, 10.1950),
        (54.4100, 10.2050),
        (54.4450, 10.2250),
        (54.4995, 10.2650),
        (54.5450, 10.2900),
    ];
    let mut out = vec![
        ("Nordlicht", Role::Faehre, fairway.clone(), 240.0),
        ("Baltic Feeder", Role::Containerschiff, {
            let mut r = vec![(54.3640, 10.1480), (54.3700, 10.1650)];
            r.extend(fairway[4..].iter().copied());
            r
        }, 180.0),
        ("Skagen Spirit", Role::Tanker, fairway[3..].to_vec(), 200.0),
        // Foerdefaehre: Innenfoerde - Friedrichsort - Laboe
        ("Fjordbus 2", Role::Faehre, vec![(54.3160, 10.1395), (54.3330, 10.1500), (54.3540, 10.1760), (54.3880, 10.1880), (54.4040, 10.2230)], 60.0),
        ("Lotse 3", Role::Lotse, vec![(54.3880, 10.1900), (54.4300, 10.2150), (54.4995, 10.2700)], 120.0),
        ("Bugsier 7", Role::Schlepper, vec![(54.3640, 10.1500), (54.3500, 10.1650), (54.3300, 10.1520)], 90.0),
        ("Hermann R.", Role::Seenotretter, vec![(54.4040, 10.2250), (54.4400, 10.2300), (54.4700, 10.2100)], 300.0),
        ("Zoll Kiel", Role::Zoll, vec![(54.3300, 10.1520), (54.3700, 10.1720), (54.4100, 10.2080)], 150.0),
        ("Feuerwehr 1", Role::Feuerloeschboot, vec![(54.3200, 10.1450), (54.3350, 10.1560)], 400.0),
        ("Rhenus 12", Role::Binnenschiff, vec![(54.3640, 10.1480), (54.3530, 10.1640), (54.3350, 10.1560)], 200.0),
    ];
    // ein paar Segler in der Aussenfoerde
    out.push(("Mira", Role::Segelboot, vec![(54.4300, 10.1900), (54.4600, 10.2300), (54.4500, 10.2600)], 30.0));
    out.push(("Kiel 77", Role::Segelboot, vec![(54.4200, 10.2100), (54.4800, 10.2000)], 30.0));
    out
}

/// Echte Linien aus OSM (route=ferry) der Region. Kiel: nur die Foerdelinien (Kanalfaehre und
/// Schwentine liegen auf Kanal/Fluss, die das Kuestenmodell nicht kennt). Andere Regionen: alle Linien,
/// aber nur das laengste zusammenhaengende Stueck im Wasser (Linien laufen oft ueber Land weiter).
fn osm_ferry_lines(coast: &Coast) -> Vec<(String, Vec<(f64, f64)>)> {
    let path = crate::region::region().find("world");
    let Some(text) = path.and_then(|p| std::fs::read_to_string(p).ok()) else {
        return Vec::new();
    };
    let kiel = crate::region::region().is_kiel();
    let mut out = Vec::new();
    for l in text.lines() {
        let f: Vec<&str> = l.splitn(3, '|').collect();
        if f.len() < 3 || f[0] != "F" || (kiel && !f[1].contains("rdelinie")) {
            continue;
        }
        let v: Vec<f64> = f[2].split_whitespace().filter_map(|s| s.parse().ok()).collect();
        let pts: Vec<(f64, f64)> = v.chunks_exact(2).map(|c| (c[0], c[1])).collect();
        if kiel {
            if pts.len() >= 8 {
                out.push((f[1].to_string(), pts));
            }
            continue;
        }
        // laengstes Stueck im Wasser
        let mut best: Vec<(f64, f64)> = Vec::new();
        let mut cur: Vec<(f64, f64)> = Vec::new();
        for &(lat, lon) in &pts {
            let (x, z) = geo::latlon_to_local(lat, lon);
            if coast.signed_distance(x, z) < -3.0 {
                cur.push((lat, lon));
            } else {
                if cur.len() > best.len() {
                    best = std::mem::take(&mut cur);
                }
                cur.clear();
            }
        }
        if cur.len() > best.len() {
            best = cur;
        }
        let len: f32 = best
            .windows(2)
            .map(|w| {
                let a = geo::latlon_to_local(w[0].0, w[0].1);
                let b = geo::latlon_to_local(w[1].0, w[1].1);
                Vec2::new(a.0 - b.0, a.1 - b.1).length()
            })
            .sum();
        if best.len() >= 3 && len > 300.0 {
            out.push((f[1].to_string(), best));
        }
    }
    out.truncate(14);
    out
}

pub fn spawn_traffic(
    mut commands: Commands,
    coast: Res<Coast>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let types = ships::ship_types();
    let mut n = 0u32;
    let kiel = crate::region::region().is_kiel();
    let mut all: Vec<(String, ships::ShipType, Vec<(f64, f64)>, f32)> = Vec::new();
    // feste Routen (nur Kiel)
    if kiel {
        for (name, role, pts, dwell) in routes() {
            if let Some(t) = types.iter().find(|t| t.role == role) {
                all.push((name.to_string(), t.clone(), pts, dwell));
            }
        }
    }
    // echte Faehrlinien aus OSM (jede Region); Schiffstyp passend zum Gewaesser:
    // Kiel Foerdefaehre, Seen abwechselnd Kursschiff/Raddampfer, Fluesse Binnenschiff/Kursschiff
    let kind = crate::region::region().kind.clone();
    let pick = |k: usize| -> Option<ships::ShipType> {
        let name = match (kiel, kind.as_str(), k % 3) {
            (true, _, _) => "Fördefähre",
            (false, "fluss", 0) => "Binnenschiff (Europaschiff)",
            (false, "fluss", _) => "Kursschiff (Motorschiff)",
            (false, "see", 1) => "Raddampfer",
            (false, "see", _) => "Kursschiff (Motorschiff)",
            _ => "Fördefähre",
        };
        types.iter().find(|t| t.type_name == name).cloned()
    };
    for (k, (name, pts)) in osm_ferry_lines(&coast).into_iter().enumerate() {
        if let Some(t) = pick(k) {
            let label = if kiel || name.is_empty() { format!("Fähre {}", k + 1) } else { name };
            all.push((label, t, pts, 90.0));
        }
    }
    // ueberall: ein paar Segelyachten auf Rundkursen im freien Wasser
    if !kiel {
        let leisure: Vec<ships::ShipType> = [Role::Segelboot, Role::Motoryacht, Role::Segelboot, Role::Fischkutter]
            .iter()
            .filter_map(|r| types.iter().find(|t| t.role == *r).cloned())
            .collect();
        if !leisure.is_empty() {
            for k in 0..4u32 {
                let sail = &leisure[k as usize % leisure.len()];
                let mut loop_pts = Vec::new();
                for j in 0..5u32 {
                    let a = (k as f32 * 1.7 + j as f32 * 1.256) % std::f32::consts::TAU;
                    let r = 300.0 + 250.0 * ((k * 5 + j) % 4) as f32;
                    let p = snap_to_water(&coast, Vec2::new(a.cos() * r, a.sin() * r));
                    loop_pts.push(geo::local_to_latlon(p.x, p.y));
                }
                loop_pts.push(loop_pts[0]);
                all.push((format!("{} {}", sail.type_name, k + 1), sail.clone(), loop_pts, 20.0));
            }
        }
    }
    for (name, t, pts, dwell) in all {
        let t = &t;
        let route: Vec<Vec2> = pts
            .iter()
            .map(|&(lat, lon)| {
                let (x, z) = geo::latlon_to_local(lat, lon);
                snap_to_water(&coast, Vec2::new(x, z))
            })
            .collect();
        if route.len() < 2 {
            continue;
        }
        // Start irgendwo auf der Route verteilt
        let start = (n as usize * 3) % (route.len() - 1);
        let pos = route[start];
        let d = route[start + 1] - pos;
        let heading = d.x.atan2(-d.y);
        let ship = commands
            .spawn((
                Transform::from_xyz(pos.x, 0.0, pos.y).with_rotation(Quat::from_rotation_y(-heading)),
                Visibility::default(),
                AiShip {
                    name: name.to_string(),
                    type_name: t.type_name,
                    length: t.length,
                    beam: t.beam,
                    route,
                    target: start + 1,
                    forward: true,
                    cruise: t.cruise_kn * KN,
                    speed: t.cruise_kn * KN * 0.5,
                    heading,
                    pos,
                    wait: 0.0,
                    dwell,
                },
            ))
            .id();
        ships::attach_model(&mut commands, &mut meshes, &mut materials, &mut images, ship, t, n * 7 + 3);
        // AIS-Name in der Seekarte
        commands.spawn((
            Text2d::new(name),
            TextFont {
                font_size: 11.0,
                ..default()
            },
            TextColor(Color::srgb(0.1, 0.1, 0.35)),
            Anchor::BottomLeft,
            Transform::from_xyz(0.0, 0.0, 70.0),
            layer(),
            AisLabel(ship),
        ));
        n += 1;
    }
    println!("{n} KI-Schiffe unterwegs");
}

/// Drehrate abhaengig von der Schiffslaenge (grosse Schiffe drehen langsam)
fn turn_rate(length: f32) -> f32 {
    (12.0 / length.max(8.0)).clamp(0.02, 0.35)
}

pub fn move_traffic(
    time: Res<Time>,
    ocean: Res<Ocean>,
    coast: Res<Coast>,
    player: Query<&Transform, (With<Boat>, Without<AiShip>)>,
    mut ships: Query<(&mut AiShip, &mut Transform), Without<Boat>>,
) {
    let _t = crate::profil::span("verkehr");
    let dt = time.delta_secs().min(0.1);
    let me = player.single().ok().map(|t| Vec2::new(t.translation.x, t.translation.z));
    for (mut s, mut tf) in &mut ships {
        if s.wait > 0.0 {
            s.wait -= dt;
            s.speed = (s.speed - dt * 0.5).max(0.0);
        } else {
            let target = s.route[s.target];
            let to = target - s.pos;
            let dist = to.length();
            // Wegpunkt erreicht (Radius waechst mit Schiffsgroesse)
            if dist < (s.length * 0.8).max(25.0) {
                let last = s.route.len() - 1;
                let at_end = (s.forward && s.target == last) || (!s.forward && s.target == 0);
                if at_end {
                    s.forward = !s.forward;
                    s.wait = s.dwell;
                }
                s.target = if s.forward {
                    (s.target + 1).min(last)
                } else {
                    s.target.saturating_sub(1)
                };
                continue;
            }
            // Kurs auf das Ziel mit begrenzter Drehrate
            let want = to.x.atan2(-to.y);
            let diff = (want - s.heading + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            let max_turn = turn_rate(s.length) * dt * (s.speed / s.cruise.max(0.1)).max(0.3);
            s.heading += diff.clamp(-max_turn, max_turn);
            // langsamer in Kurven und vor dem Ziel
            let mut want_speed = s.cruise * (1.0 - diff.abs() / std::f32::consts::PI * 0.7);
            want_speed = want_speed.min((dist / (s.length * 2.0).max(40.0)).max(0.25) * s.cruise);
            // Spielerboot voraus? Dann Fahrt reduzieren (einfache Ausweichregel)
            if let Some(p) = me {
                let fwd = Vec2::new(s.heading.sin(), -s.heading.cos());
                let rel = p - s.pos;
                let ahead = rel.dot(fwd);
                let side = rel.perp_dot(fwd).abs();
                if ahead > 0.0 && ahead < s.length * 3.0 + 150.0 && side < s.beam + 30.0 {
                    want_speed = want_speed.min(s.cruise * 0.25);
                }
            }
            let accel = (0.15 * 100.0 / s.length.max(10.0)).clamp(0.02, 0.6);
            s.speed += (want_speed - s.speed).clamp(-accel * dt, accel * dt);
        }
        let fwd = Vec2::new(s.heading.sin(), -s.heading.cos());
        let step = fwd * s.speed * dt;
        s.pos += step;
        // auf der Welle liegen (kleine Schiffe bewegen sich mehr)
        // ohne Wellen der Simulation: dort liegt die eigene Rumpfabsenkung (Schiff saenke sonst ein)
        let h = water_height_base(&ocean, &coast, s.pos.x, s.pos.y);
        let bob = (6.0 / s.length.max(6.0)).min(1.0);
        tf.translation = Vec3::new(s.pos.x, h * bob, s.pos.y);
        tf.rotation = Quat::from_rotation_y(-s.heading);
    }
}

#[allow(clippy::type_complexity)]
pub fn draw_ais(
    mut gizmos: Gizmos<ChartGizmos>,
    view: Option<Res<ChartView>>,
    ships: Query<(Entity, &AiShip)>,
    mut labels: Query<(&AisLabel, &mut Transform, &mut Text2d, &mut Visibility)>,
) {
    let Some(view) = view else {
        return;
    };
    let s = view.scale;
    // Namen nur bei feinem Massstab (sonst ein unleserlicher Haufen)
    let show_names = s <= 30.0;
    let colour = Color::srgb(0.1, 0.1, 0.45);
    for (_, ship) in &ships {
        // pos = Welt (x, z) -> Karte (x, -z)
        let c = to_chart(ship.pos.x, ship.pos.y);
        // Kartenkoordinaten: x Ost, y Nord; Kurs im Uhrzeigersinn von Nord
        let f = Vec2::new(ship.heading.sin(), ship.heading.cos());
        let r = Vec2::new(f.y, -f.x);
        let size = (12.0 * s).max(ship.length * 0.5);
        let tip = c + f * size;
        let l = c - f * size * 0.6 + r * size * 0.5;
        let rr = c - f * size * 0.6 - r * size * 0.5;
        gizmos.linestrip_2d([tip, l, rr, tip], colour);
        // Vorausvektor (3 min)
        gizmos.line_2d(c, c + f * ship.speed * 180.0, colour.with_alpha(0.6));
    }
    for (label, mut tf, mut text, mut vis) in &mut labels {
        vis.set_if_neq(if show_names { Visibility::Inherited } else { Visibility::Hidden });
        if !show_names {
            continue;
        }
        if let Ok((_, ship)) = ships.get(label.0) {
            let c = to_chart(ship.pos.x, ship.pos.y);
            tf.translation = (c + view.screen_to_world(Vec2::new(10.0, 6.0) * s)).extend(70.0);
            tf.scale = Vec3::splat(s);
            tf.rotation = Quat::from_rotation_z(view.rotation);
            let want = format!("{} ({:.0} kn)", ship.name, ship.speed / KN);
            if text.0 != want {
                text.0 = want;
            }
        }
    }
}
