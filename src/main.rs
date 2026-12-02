//! Maritim - Prototyp eines maritimen Simulators.
//!
//! Aufbau (jedes Modul ist spaeter austauschbar / erweiterbar):
//! - `ocean`    : Wellenmodell (Physik + Darstellung nutzen dieselbe Funktion)
//! - `coast`    : echte Kueste (OSM) + Tiefen/Hoehen (EMODnet), Gelaende
//! - `seamarks` : Seezeichen (OpenSeaMap) mit blinkenden Leuchtfeuern
//! - `daynight` : Tageszeit (Sonne, Mond, Himmel)
//! - `boat`     : Schiffsphysik (Auftrieb, Widerstand, Antrieb, Ruder, Grundberuehrung)
//! - `chart`    : elektronische Seekarte (Vollbild, Mini-Karte, Plotter)
//! - `cockpit`  : Steuerstand mit Kartenplotter, Steuerrad, Gashebel
//! - `camera`   : Verfolgerkamera und Ego-Ansicht
//! - `geo`      : Umrechnung Spielkoordinaten <-> echte Geokoordinaten (WGS84)
//! - `hud`      : Anzeige

mod autotest;
mod boat;
mod buildings;
mod camera;
mod chart;
mod coast;
mod cockpit;
mod daynight;
mod envmap;
mod facades;
mod geo;
mod harbour;
mod hud;
mod instruments;
mod missions;
mod ocean;
mod ocean_fft;
mod planphysik;
mod plotter_menu;
mod profil;
mod radar;
mod reflection;
mod region;
mod savegame;
mod seamarks;
mod settings;
mod shipmodels;
mod shore;
mod ships;
mod sky;
mod sound;
mod spray;
mod textures;
mod traffic;
mod trees;
mod vegetation;
mod wake;
mod walk;
mod weather;

use bevy::prelude::*;

pub const SKY: Color = Color::srgb(0.62, 0.74, 0.86);

/// Noto Sans (SIL Open Font License) ersetzt die eingebaute Schrift,
/// damit Umlaute und Gradzeichen dargestellt werden.
fn set_default_font(mut fonts: ResMut<Assets<Font>>) {
    const NOTO: &[u8] = include_bytes!("../assets/fonts/NotoSans.ttf");
    match Font::try_from_bytes(NOTO.to_vec()) {
        Ok(font) => {
            let _ = fonts.insert(TextFont::default().font.id(), font);
        }
        Err(e) => eprintln!("Schrift fehlerhaft: {e:?}"),
    }
}

/// MARITIM_FPS=1: Bildrate alle paar Sekunden in die Ausgabe schreiben (fuer Messungen).
fn fps_log() -> impl PluginGroup {
    use bevy::app::PluginGroupBuilder;
    use bevy::diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin};
    struct Fps;
    impl PluginGroup for Fps {
        fn build(self) -> PluginGroupBuilder {
            let g = PluginGroupBuilder::start::<Self>();
            if std::env::var("MARITIM_FPS").is_ok() {
                g.add(FrameTimeDiagnosticsPlugin::default()).add(LogDiagnosticsPlugin {
                    wait_duration: std::time::Duration::from_secs(3),
                    ..default()
                })
            } else {
                g
            }
        }
    }
    Fps
}

/// Testlauf (MARITIM_SCRIPT) oder MARITIM_MONITOR=2: Fenster auf den zweiten Monitor.
fn second_monitor() -> bool {
    std::env::var("MARITIM_SCRIPT").is_ok() || std::env::var("MARITIM_MONITOR").is_ok_and(|v| v == "2")
}

/// Mitte des ersten Monitors, der nicht der Hauptmonitor ist (Linux: aus `xrandr --listmonitors`,
/// Zeilen wie ` 1: +HDMI-1 1920/530x1080/300+0+209  HDMI-1`, Hauptmonitor mit `*`).
fn test_position() -> WindowPosition {
    if !second_monitor() {
        return WindowPosition::Automatic;
    }
    let Ok(out) = std::process::Command::new("xrandr").arg("--listmonitors").output() else {
        return WindowPosition::Automatic;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let pos = text.lines().skip(1).filter(|l| !l.contains('*')).find_map(|l| {
        let geo = l.split_whitespace().nth(2)?;
        let (size, off) = geo.split_once('+')?;
        let (w, h) = size.split_once('x')?;
        let num = |s: &str| s.split('/').next()?.parse::<i32>().ok();
        let (x, y) = off.split_once('+')?;
        let (x, y): (i32, i32) = (x.parse().ok()?, y.parse().ok()?);
        Some(IVec2::new(x + (num(w)? - 1280).max(0) / 2, y + (num(h)? - 720).max(0) / 2))
    });
    pos.map_or(WindowPosition::Automatic, WindowPosition::At)
}

fn main() {
    let started = std::time::Instant::now();
    let coast = coast::Coast::load_default()
        .unwrap_or_else(|e| panic!("Kuestendaten konnten nicht geladen werden: {e}"));
    println!(
        "Region {} ({}) geladen in {:.2} s, echte Tiefen: {}, Tiefe am Start: {:.1} m",
        region::region().name,
        region::region().id,
        started.elapsed().as_secs_f32(),
        if coast.has_real_depth() { "ja" } else { "nein" },
        coast.depth(0.0, 0.0)
    );

    App::new()
        .insert_resource(coast)
        .insert_resource(ClearColor(SKY))
        .insert_resource(AmbientLight {
            color: Color::srgb(0.8, 0.88, 1.0),
            brightness: 500.0,
            ..default()
        })
        .insert_resource(daynight::DayTime::default())
        .insert_resource(settings::Settings::load())
        .init_resource::<settings::SettingsOpen>()
        .init_resource::<camera::CameraMode>()
        .init_resource::<camera::Binocular>()
        .add_systems(Startup, camera::spawn_binocular)
        .add_systems(Update, camera::binocular_input.after(camera::camera_follow))
        .init_resource::<hud::HudMode>()
        // Seegang 2 ("schwach bewegt"), Wind aus Suedwest
        .insert_resource(ocean::Ocean::new(2, 240.0))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Maritim - Prototyp".into(),
                // Testlaeufe stoeren nicht: zweiter Monitor, ohne Tastaturfokus
                position: test_position(),
                focused: !second_monitor(),
                // Messung der echten Reserve: MARITIM_VSYNC=0
                present_mode: if std::env::var("MARITIM_VSYNC").is_ok_and(|v| v == "0") {
                    bevy::window::PresentMode::AutoNoVsync
                } else {
                    bevy::window::PresentMode::default()
                },
                ..default()
            }),
            ..default()
        }))
        .add_plugins(fps_log())
        .add_plugins(chart::ChartPlugin)
        .add_plugins(plotter_menu::PlotterMenuPlugin)
        .add_plugins(walk::WalkPlugin)
        .add_plugins(sky::SkyPlugin)
        .add_plugins(weather::WeatherPlugin)
        .add_plugins(envmap::EnvMapPlugin)
        .add_plugins(ocean::OceanPlugin)
        .add_plugins(trees::TreesPlugin)
        .add_plugins(autotest::AutoTestPlugin)
        .add_plugins(missions::MissionsPlugin)
        .add_plugins(radar::RadarPlugin)
        .add_plugins(sound::SoundPlugin)
        .add_plugins(instruments::InstrumentsPlugin)
        .add_systems(PreStartup, (set_default_font, reflection::spawn_reflection))
        .add_systems(Update, reflection::follow_reflection.after(camera::camera_follow))
        .add_systems(Startup, spray::spawn_spray)
        .add_systems(Update, spray::update_spray.after(camera::camera_follow).after(traffic::move_traffic))
        .add_systems(PostStartup, cockpit::spawn_cockpit)
        .add_systems(Update, hud::hud_input.before(hud::update_hud))
        .add_systems(Startup, savegame::spawn_toast)
        .add_systems(Startup, traffic::spawn_traffic)
        .init_resource::<ships::PlayerShip>()
        .add_systems(
            Update,
            wake::step_wake.after(traffic::move_traffic).after(boat::boat_physics).before(ocean::update_ocean_mesh),
        )
        .add_systems(Update, ships::switch_ship.before(boat::boat_physics))
        .add_systems(
            Update,
            (traffic::move_traffic, traffic::draw_ais).chain().after(boat::boat_physics),
        )
        .add_systems(Update, savegame::savegame_input.before(boat::boat_physics))
        .add_systems(
            Update,
            (cockpit::animate_cockpit, cockpit::plotter_tint).after(boat::boat_physics),
        )
        .add_systems(
            Startup,
            (
                daynight::spawn_sun,
                coast::spawn_terrain,
                shore::spawn_shore,
                coast::spawn_far_terrain,
                buildings::spawn_buildings,
                harbour::spawn_cranes,
                vegetation::spawn_vegetation,
                seamarks::spawn_seamarks,
                ocean::spawn_ocean,
                boat::spawn_boat,
                camera::spawn_camera,
                hud::spawn_hud,
                settings::spawn_settings,
            ),
        )
        .add_systems(
            Update,
            (
                settings::toggle_settings,
                settings::settings_input,
                settings::apply_settings,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                ocean::advance_time,
                ocean::sea_state_input,
                daynight::daytime_input,
                boat::boat_input,
                boat::boat_physics,
                ocean::update_ocean_mesh,
                seamarks::float_buoys,
                seamarks::blink_lamps,
                seamarks::sector_lamps,
                camera::camera_input,
                camera::camera_follow,
                seamarks::scale_lamps,
                daynight::update_lighting,
                buildings::window_lights,
                shipmodels::ship_window_lights,
                hud::update_hud,
            )
                .chain(),
        )
        .run();
}
