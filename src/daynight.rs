//! Tageszeit: Sonne, Mond, Himmel, Nebel, Umgebungslicht.
//!
//! Vereinfachtes Sonnenmodell (Aufgang 6 Uhr Ost, Mittag Sued, Untergang 18 Uhr West).
//! Spaeter: echter Sonnenstand aus Datum + Breite/Laenge.
//!
//! Tasten: N = Tageszeit weiterschalten (Mittag, Daemmerung, Nacht, Morgengrauen)
//!         T = Zeitraffer an/aus (1 Spielminute pro 0.5 s)

use bevy::pbr::DistanceFog;
use bevy::prelude::*;

use crate::ocean::smoothstep;

const MAX_ELEVATION_DEG: f32 = 55.0;
const PRESETS: [f32; 4] = [12.0, 18.3, 22.0, 5.8];
const TIMELAPSE: f32 = 120.0; // Spielsekunden pro Echtsekunde

#[derive(Resource)]
pub struct DayTime {
    pub hour: f32,
    pub running: bool,
}

impl Default for DayTime {
    /// Startzeit 12 Uhr, oder aus der Umgebungsvariable MARITIM_UHRZEIT (z. B. "22" oder "18.5").
    fn default() -> Self {
        let hour = std::env::var("MARITIM_UHRZEIT")
            .ok()
            .and_then(|v| v.replace(',', ".").parse::<f32>().ok())
            .map(|h| h.rem_euclid(24.0))
            .unwrap_or(12.0);
        Self { hour, running: false }
    }
}

impl DayTime {
    /// Sonnenhoehe in Grad (negativ = unter dem Horizont).
    pub fn sun_elevation_deg(&self) -> f32 {
        MAX_ELEVATION_DEG * (std::f32::consts::PI * (self.hour - 6.0) / 12.0).sin()
    }

    /// Dunkel genug, dass Leuchtfeuer und Lichterfuehrung an sind.
    pub fn is_dark(&self) -> bool {
        self.sun_elevation_deg() < 3.0
    }

    pub fn phase_name(&self) -> &'static str {
        match self.sun_elevation_deg() {
            e if e >= 6.0 => "Tag",
            e if e >= -6.0 => "Daemmerung",
            _ => "Nacht",
        }
    }

    pub fn clock(&self) -> String {
        let h = self.hour.rem_euclid(24.0);
        format!("{:02}:{:02}", h.floor() as u32, ((h.fract()) * 60.0).floor() as u32)
    }
}

#[derive(Component)]
pub struct Sun;

/// Lichter, die nur bei Dunkelheit leuchten (z. B. Lichterfuehrung am Boot).
#[derive(Component)]
pub struct NavLight;

pub fn spawn_sun(mut commands: Commands) {
    commands.spawn((
        DirectionalLight {
            illuminance: 6_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(-40.0, 60.0, 30.0).looking_at(Vec3::ZERO, Vec3::Y),
        Sun,
    ));
}

pub fn daytime_input(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, mut dt: ResMut<DayTime>) {
    if keys.just_pressed(KeyCode::KeyN) {
        // naechste Voreinstellung nach der aktuellen Uhrzeit
        let h = dt.hour.rem_euclid(24.0);
        let idx = PRESETS
            .iter()
            .position(|p| (p - h).abs() < 0.05)
            .map(|i| (i + 1) % PRESETS.len())
            .unwrap_or(0);
        dt.hour = PRESETS[idx];
    }
    if keys.just_pressed(KeyCode::KeyT) {
        dt.running = !dt.running;
    }
    if dt.running {
        dt.hour = (dt.hour + time.delta_secs() * TIMELAPSE / 3600.0).rem_euclid(24.0);
    }
}

fn sky_colour(el: f32) -> Vec3 {
    let day = Vec3::new(0.62, 0.74, 0.86);
    let dusk = Vec3::new(0.78, 0.52, 0.40);
    let night = Vec3::new(0.010, 0.016, 0.040);
    if el >= 10.0 {
        day
    } else if el >= 0.0 {
        dusk.lerp(day, el / 10.0)
    } else if el >= -8.0 {
        night.lerp(dusk, (el + 8.0) / 8.0)
    } else {
        night
    }
}

pub fn update_lighting(
    dt: Res<DayTime>,
    mut sun_q: Query<(&mut DirectionalLight, &mut Transform), With<Sun>>,
    mut clear: ResMut<ClearColor>,
    mut ambient: ResMut<AmbientLight>,
    mut fog_q: Query<&mut DistanceFog>,
    mut navs: Query<&mut Visibility, With<NavLight>>,
) {
    let el = dt.sun_elevation_deg();
    let az = ((dt.hour - 6.0) / 12.0 * 180.0 + 90.0).to_radians(); // Kompass: Ost -> Sued -> West

    if let Ok((mut light, mut tf)) = sun_q.single_mut() {
        // Ueber dem Horizont: Sonne. Darunter: Mond gegenueber, schwach und blaeulich.
        let (dir_el, dir_az, illum, colour) = if el > -3.0 {
            let warm = smoothstep(0.0, 20.0, el);
            let c = Vec3::new(1.0, 0.62, 0.38).lerp(Vec3::new(1.0, 0.97, 0.92), warm);
            (el.max(2.0), az, 6_000.0 * smoothstep(-3.0, 15.0, el) + 60.0, c)
        } else {
            (25.0, az + std::f32::consts::PI, 140.0, Vec3::new(0.62, 0.72, 1.0))
        };
        let e = dir_el.to_radians();
        let to_light = Vec3::new(e.cos() * dir_az.sin(), e.sin(), -e.cos() * dir_az.cos());
        *tf = Transform::from_translation(to_light * 100.0).looking_at(Vec3::ZERO, Vec3::Y);
        light.illuminance = illum;
        light.color = Color::srgb(colour.x, colour.y, colour.z);
    }

    let sky = sky_colour(el);
    let sky_c = Color::srgb(sky.x, sky.y, sky.z);
    clear.0 = sky_c;
    for mut fog in &mut fog_q {
        fog.color = sky_c;
    }

    let day = smoothstep(-8.0, 15.0, el);
    ambient.brightness = 25.0 + 475.0 * day;
    let amb = Vec3::new(0.45, 0.55, 0.85).lerp(Vec3::new(0.8, 0.88, 1.0), day);
    ambient.color = Color::srgb(amb.x, amb.y, amb.z);

    let want = if dt.is_dark() { Visibility::Inherited } else { Visibility::Hidden };
    for mut vis in &mut navs {
        vis.set_if_neq(want);
    }
}
