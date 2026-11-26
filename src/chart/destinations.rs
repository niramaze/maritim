//! Ziele in ganz Europa: Seen aus dem Katalog (HydroLAKES, assets/europe/seen.txt), fertige Regionen
//! und jede Stelle an der Kueste. Auf der Vollbild-Karte anklicken, Enter = hinfahren:
//! fehlt die Region, baut `tools/region_bauen.py` sie im Hintergrund (Fortschritt aus bauen.log),
//! danach startet das Spiel in der neuen Region neu (sicherster Weg, die ganze Welt neu aufzubauen).

use std::path::PathBuf;
use std::process::{Child, Command};

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;

use super::{layer, to_chart, ChartMode, ChartView, LodRange, ScreenSized};
use crate::geo;
use crate::region::{find_file, region, ACTIVE_FILE};

const LAKES_FILE: &str = "assets/europe/seen.txt";
const Z_DEST: f32 = 6.5;
/// Klick-Radius in Bildschirmpixeln
const PICK_PX: f32 = 14.0;

#[derive(Clone)]
struct Lake {
    id: String,
    name: String,
    country: String,
    lat: f64,
    lon: f64,
    area: f32,
    elev: f32,
    pos: Vec2,
}

#[derive(Clone)]
enum Target {
    Region { id: String, name: String },
    Lake(Lake),
    Coast { lat: f64, lon: f64 },
    /// Fluss/Kanal an dieser Stelle (Region mit Pegelraster)
    River { lat: f64, lon: f64 },
}

impl Target {
    fn id(&self) -> String {
        match self {
            Target::Region { id, .. } => id.clone(),
            Target::Lake(l) => format!("see_{}", l.id),
            Target::Coast { lat, lon } => format!("kueste_{:.2}_{:.2}", lat, lon).replace(['.', '-'], "_"),
            Target::River { lat, lon } => format!("fluss_{:.2}_{:.2}", lat, lon).replace(['.', '-'], "_"),
        }
    }

    fn title(&self) -> String {
        match self {
            Target::Region { name, .. } => format!("{name} (Region vorhanden)"),
            Target::Lake(l) => format!(
                "{} ({}) – {:.2} km², {:.0} m ü. M.",
                if l.name.is_empty() { "See" } else { &l.name },
                l.country,
                l.area,
                l.elev
            ),
            Target::Coast { lat, lon } => format!("Küste {}", geo::format_position(*lat, *lon)),
            Target::River { lat, lon } => format!("Fluss/Kanal bei {} (falls dort einer ist)", geo::format_position(*lat, *lon)),
        }
    }

    /// Name und Ausschnitt (Sued, West, Nord, Ost) fuer region_bauen.py
    fn build_args(&self) -> Option<(String, [f64; 4])> {
        let around = |lat: f64, lon: f64, r_km: f64| {
            let dlat = r_km / 111.32;
            let dlon = r_km / (111.32 * lat.to_radians().cos());
            [lat - dlat, lon - dlon, lat + dlat, lon + dlon]
        };
        match self {
            Target::Region { .. } => None,
            // Abflusspunkt liegt am Ufer: Ausschnitt nach Seegroesse (Zuerichsee 83 km2 -> +-18 km)
            Target::Lake(l) => Some((
                if l.name.is_empty() { "auto".into() } else { l.name.clone() },
                around(l.lat, l.lon, (2.0 * (l.area as f64).sqrt()).clamp(2.5, 25.0)),
            )),
            Target::Coast { lat, lon } => Some(("auto".into(), around(*lat, *lon, 8.0))),
            Target::River { lat, lon } => Some(("auto".into(), around(*lat, *lon, 6.0))),
        }
    }
}

#[derive(Resource, Default)]
pub struct Destinations {
    lakes: Vec<Lake>,
    regions: Vec<(String, String, Vec2)>,
    selected: Option<Target>,
    building: Option<(Child, String)>,
    status: String,
    press_at: Option<Vec2>,
}

#[derive(Component)]
struct DestPanel;
#[derive(Component)]
struct DestText;
#[derive(Component)]
struct SelectMarker;

pub struct DestinationsPlugin;

impl Plugin for DestinationsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Destinations>()
            .add_systems(Startup, spawn_destinations)
            .add_systems(Update, (pick, confirm, show).chain().after(super::display));
    }
}

fn load_lakes() -> Vec<Lake> {
    let Some(text) = find_file(LAKES_FILE).and_then(|p| std::fs::read_to_string(p).ok()) else {
        eprintln!("{LAKES_FILE} fehlt (tools/europa_katalog.py)");
        return Vec::new();
    };
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            if f.len() < 8 {
                return None;
            }
            let (lat, lon) = (f[3].parse().ok()?, f[4].parse().ok()?);
            let (x, z) = geo::latlon_to_local(lat, lon);
            Some(Lake {
                id: f[0].into(),
                name: f[1].into(),
                country: f[2].into(),
                lat,
                lon,
                area: f[5].parse().unwrap_or(0.0),
                elev: f[6].parse().unwrap_or(0.0),
                pos: to_chart(x, z),
            })
        })
        .collect()
}

fn spawn_destinations(
    mut commands: Commands,
    mut dest: ResMut<Destinations>,
    mut images: ResMut<Assets<Image>>,
) {
    let started = std::time::Instant::now();
    dest.lakes = load_lakes();
    dest.regions = crate::region::list()
        .into_iter()
        .map(|(id, name, lat, lon)| {
            let (x, z) = geo::latlon_to_local(lat, lon);
            (id, name, to_chart(x, z))
        })
        .collect();
    let dot = images.add(super::symbols::fill_dot_image());
    // Seen: kleine blaue Punkte, kleine Seen erst beim Hineinzoomen
    for l in &dest.lakes {
        let max_scale = match l.area {
            a if a >= 100.0 => 5000.0,
            a if a >= 20.0 => 1500.0,
            a if a >= 5.0 => 500.0,
            a if a >= 1.5 => 200.0,
            _ => 110.0,
        };
        commands.spawn((
            Sprite {
                image: dot.clone(),
                color: Color::srgb(0.15, 0.45, 0.85),
                custom_size: Some(Vec2::splat(if l.area >= 20.0 { 6.0 } else { 4.0 })),
                ..default()
            },
            Transform::from_translation(l.pos.extend(Z_DEST)),
            layer(),
            ScreenSized,
            LodRange { min_scale: 40.0, max_scale },
        ));
    }
    // Fertige Regionen: gruen mit Namen
    for (_, name, pos) in &dest.regions {
        commands
            .spawn((
                Sprite {
                    image: dot.clone(),
                    color: Color::srgb(0.1, 0.65, 0.2),
                    custom_size: Some(Vec2::splat(10.0)),
                    ..default()
                },
                Transform::from_translation(pos.extend(Z_DEST + 0.2)),
                layer(),
                ScreenSized,
                LodRange { min_scale: 40.0, max_scale: 1.0e9 },
            ))
            .with_child((
                Text2d::new(name.clone()),
                TextFont { font_size: 12.0, ..default() },
                TextColor(Color::srgb(0.05, 0.35, 0.1)),
                Anchor::CenterLeft,
                Transform::from_xyz(8.0, 0.0, 0.1),
                layer(),
            ));
    }
    // Auswahlring
    commands.spawn((
        Sprite {
            image: dot,
            color: Color::srgba(0.95, 0.35, 0.05, 0.85),
            custom_size: Some(Vec2::splat(16.0)),
            ..default()
        },
        Transform::from_translation(Vec3::new(0.0, 0.0, Z_DEST + 0.4)),
        Visibility::Hidden,
        layer(),
        ScreenSized,
        SelectMarker,
    ));
    // Hinweisleiste unten in der Vollbild-Karte
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(46.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-330.0)),
                width: Val::Px(660.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 0.98, 0.93, 0.95)),
            BorderRadius::all(Val::Px(6.0)),
            GlobalZIndex(20),
            DestPanel,
        ))
        .with_child((
            Text::new(""),
            TextFont { font_size: 15.0, ..default() },
            TextColor(Color::srgb(0.1, 0.1, 0.1)),
            DestText,
        ));
    println!(
        "Ziele: {} Seen, {} Regionen in {:.2} s",
        dest.lakes.len(),
        dest.regions.len(),
        started.elapsed().as_secs_f32()
    );
}

/// Klick (ohne Ziehen) in die Vollbild-Uebersicht waehlt das naechste Ziel.
fn pick(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    view: Res<ChartView>,
    grid: Option<Res<super::europe::EuropeGrid>>,
    mut dest: ResMut<Destinations>,
) {
    if view.mode != ChartMode::Full || dest.building.is_some() {
        dest.press_at = None;
        return;
    }
    let cursor = window.single().ok().and_then(|w| w.cursor_position());
    if mouse.just_pressed(MouseButton::Left) {
        dest.press_at = cursor;
    }
    if !mouse.just_released(MouseButton::Left) {
        return;
    }
    let (Some(a), Some(b), Some(c)) = (dest.press_at.take(), cursor, view.cursor) else {
        return;
    };
    if a.distance(b) > 4.0 || view.scale < 40.0 {
        return; // gezogen oder in der Detailkarte (dort setzt man Wegpunkte)
    }
    // Bildschirm-Pixel -> Meter: das Kartenbild kann kleiner als das Fenster sein, grob reicht
    let radius = PICK_PX * view.scale * 1.5;
    if let Some((id, name, _)) = dest.regions.iter().filter(|r| r.2.distance(c) < radius).min_by(|x, y| {
        x.2.distance(c).total_cmp(&y.2.distance(c))
    }) {
        dest.selected = Some(Target::Region { id: id.clone(), name: name.clone() });
        return;
    }
    let lake_visible = |l: &Lake| match l.area {
        a if a >= 100.0 => true,
        a if a >= 20.0 => view.scale <= 1500.0,
        a if a >= 5.0 => view.scale <= 500.0,
        a if a >= 1.5 => view.scale <= 200.0,
        _ => view.scale <= 110.0,
    };
    if let Some(l) = dest
        .lakes
        .iter()
        .filter(|l| lake_visible(l) && l.pos.distance(c) < radius)
        .min_by(|x, y| x.pos.distance(c).total_cmp(&y.pos.distance(c)))
    {
        dest.selected = Some(Target::Lake(l.clone()));
        return;
    }
    let (lat, lon) = geo::local_to_latlon(c.x, -c.y);
    let water = grid.as_ref().and_then(|g| g.water_depth(lat, lon));
    dest.status.clear();
    dest.selected = match water {
        Some(_) => Some(Target::Coast { lat, lon }),
        // an Land: Fluss/Kanal anbieten, wenn man nah genug herangezoomt hat (Fluesse sind in der
        // 2-km-Uebersicht nicht zu sehen)
        None if view.scale <= 300.0 => Some(Target::River { lat, lon }),
        None => {
            dest.status = "Für Flüsse/Kanäle näher heranzoomen und auf den Fluss klicken.".into();
            None
        }
    };
}

fn project_root() -> PathBuf {
    // absolut machen: ein relativer Fund ("tools/...") haette als Grossvater "" (FEHLER.md Nr. 35)
    find_file("tools/region_bauen.py")
        .and_then(|p| std::fs::canonicalize(p).ok())
        .and_then(|p| p.parent().and_then(|t| t.parent()).map(PathBuf::from))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

/// Spiel mit der gewaehlten Region neu starten.
fn restart_in(id: &str, exit: &mut EventWriter<AppExit>) {
    let root = project_root();
    if let Err(e) = std::fs::write(root.join(ACTIVE_FILE), id) {
        eprintln!("{ACTIVE_FILE}: {e}");
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cmd = Command::new(exe);
        cmd.current_dir(&root).env_remove("MARITIM_REGION").env_remove("MARITIM_SCRIPT");
        // Autotest: die neue Instanz bekommt ihr eigenes Skript
        if let Ok(next) = std::env::var("MARITIM_SCRIPT_NACH_NEUSTART") {
            cmd.env("MARITIM_SCRIPT", next).env_remove("MARITIM_SCRIPT_NACH_NEUSTART");
        }
        let r = cmd.spawn();
        if let Err(e) = r {
            eprintln!("Neustart fehlgeschlagen: {e}");
            return;
        }
    }
    exit.write(AppExit::Success);
}

fn confirm(
    keys: Res<ButtonInput<KeyCode>>,
    view: Res<ChartView>,
    mut dest: ResMut<Destinations>,
    mut exit: EventWriter<AppExit>,
) {
    // laufender Aufbau: Fortschritt anzeigen, bei Erfolg neu starten
    if let Some((child, id)) = &mut dest.building {
        let id = id.clone();
        match child.try_wait() {
            Ok(Some(st)) => {
                dest.building = None;
                let ok = st.success() && find_file(&format!("assets/regions/{id}/region.txt")).is_some();
                if ok {
                    restart_in(&id, &mut exit);
                } else {
                    dest.status = format!("Aufbau fehlgeschlagen – siehe assets/regions/{id}/bauen.log");
                }
            }
            Ok(None) => {
                let log = project_root().join(format!("assets/regions/{id}/bauen.log"));
                let last = std::fs::read_to_string(log)
                    .ok()
                    .and_then(|t| t.lines().rev().find(|l| !l.trim().is_empty()).map(|l| l.trim().to_string()))
                    .unwrap_or_default();
                dest.status = format!("Region wird erzeugt (einige Minuten) … {last}");
            }
            Err(e) => {
                dest.building = None;
                dest.status = format!("Aufbau-Fehler: {e}");
            }
        }
        return;
    }
    if view.mode != ChartMode::Full || !keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
        return;
    }
    let Some(t) = dest.selected.clone() else {
        return;
    };
    let id = t.id();
    if id == region().id {
        dest.status = "Du bist schon in dieser Region.".into();
        return;
    }
    if find_file(&format!("assets/regions/{id}/region.txt")).is_some() {
        restart_in(&id, &mut exit);
        return;
    }
    let Some((name, b)) = t.build_args() else {
        return;
    };
    let root = project_root();
    let mut cmd = Command::new("python3");
    cmd.current_dir(&root)
        .arg("tools/region_bauen.py")
        .arg(&id)
        .arg(&name)
        .args(b.iter().map(|v| format!("{v:.4}")));
    if matches!(t, Target::River { .. }) {
        cmd.arg("--pegel");
    }
    let child = cmd
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    match child {
        Ok(c) => dest.building = Some((c, id)),
        Err(e) => dest.status = format!("python3 nicht startbar: {e}"),
    }
}

#[allow(clippy::type_complexity)]
fn show(
    view: Res<ChartView>,
    dest: Res<Destinations>,
    mut panel: Query<&mut Node, With<DestPanel>>,
    mut text: Query<&mut Text, With<DestText>>,
    mut marker: Query<(&mut Transform, &mut Visibility), With<SelectMarker>>,
) {
    let mut msg = String::new();
    if let Some(t) = &dest.selected {
        msg = format!("Ziel: {}\nEnter = hinfahren", t.title());
        if !matches!(t, Target::Region { .. }) {
            msg += " (Region wird aus offenen Daten erzeugt)";
        }
    }
    if !dest.status.is_empty() {
        if !msg.is_empty() {
            msg.push('\n');
        }
        msg += &dest.status;
    }
    if msg.is_empty() && view.mode == ChartMode::Full && view.scale >= 40.0 {
        msg = "Europa: blauen Seepunkt, grüne Region oder eine Stelle im Meer anklicken, um dorthin zu fahren".into();
    }
    let on = view.mode == ChartMode::Full && !msg.is_empty();
    if let Ok(mut n) = panel.single_mut() {
        let d = if on { Display::Flex } else { Display::None };
        if n.display != d {
            n.display = d;
        }
    }
    if let Ok(mut t) = text.single_mut() {
        if t.0 != msg {
            t.0 = msg;
        }
    }
    if let Ok((mut tf, mut vis)) = marker.single_mut() {
        let pos = match &dest.selected {
            Some(Target::Lake(l)) => Some(l.pos),
            Some(Target::Region { id, .. }) => dest.regions.iter().find(|r| &r.0 == id).map(|r| r.2),
            Some(Target::Coast { lat, lon }) | Some(Target::River { lat, lon }) => {
                let (x, z) = geo::latlon_to_local(*lat, *lon);
                Some(to_chart(x, z))
            }
            None => None,
        };
        match pos {
            Some(p) => {
                tf.translation = p.extend(Z_DEST + 0.4);
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}
