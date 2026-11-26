//! Kamera: Verfolgeransicht hinter dem Boot oder Ego-Ansicht am Steuerstand.
//!
//! V wechselt die Ansicht. In der Ego-Ansicht: rechte Maustaste umsehen,
//! P schaut auf den Kartenplotter und wieder nach vorn.

use bevy::core_pipeline::bloom::Bloom;
use bevy::input::mouse::{MouseMotion, MouseScrollUnit, MouseWheel};
use bevy::pbr::{Atmosphere, AtmosphereSettings, DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::view::ColorGrading;

use crate::boat::Boat;
use crate::chart::{ChartMode, ChartView};
use crate::coast::{water_height, Coast};
use crate::cockpit::{HELM_EYE, PLOTTER_SCREEN};
use crate::ocean::Ocean;
use crate::settings::SettingsOpen;
use crate::SKY;

#[derive(Resource, Default, PartialEq, Eq, Clone, Copy, Debug)]
pub enum CameraMode {
    #[default]
    Chase,
    Helm,
}

#[derive(Component)]
pub struct ChaseCam {
    pub yaw_offset: f32,
    pub pitch: f32,
    pub distance: f32,
    back: Vec3,
    pub helm_yaw: f32,
    pub helm_pitch: f32,
}

const HELM_PITCH: f32 = -0.08;

/// Physikalische Atmosphaere (Bevy 0.16, Hillaire 2020) an/aus: MARITIM_ATMOSPHAERE=0 schaltet ab.
pub fn atmosphere_enabled() -> bool {
    std::env::var("MARITIM_ATMOSPHAERE").map(|v| v != "0").unwrap_or(true)
}

pub fn spawn_camera(mut commands: Commands) {
    let mut cam = commands.spawn((
        Camera3d::default(),
        // HDR + Bloom: Leuchtfeuer bekommen einen Lichthof
        Camera {
            hdr: true,
            ..default()
        },
        Bloom::NATURAL,
        // Gamma kommt aus den Einstellungen (settings.rs)
        ColorGrading::default(),
        IsDefaultUiCamera,
        Projection::Perspective(PerspectiveProjection {
            // Ferne reicht 20 km ueber die Region hinaus (coast::spawn_far_terrain)
            far: 60_000.0,
            near: 0.05,
            ..default()
        }),
        Transform::from_xyz(0.0, 5.0, 15.0).looking_at(Vec3::ZERO, Vec3::Y),
        DistanceFog {
            color: SKY,
            // Dunst statt Wand: weit sichtbar, die Atmosphaere faerbt die Ferne zusaetzlich
            falloff: FogFalloff::Linear {
                start: 3_000.0,
                end: 40_000.0,
            },
            ..default()
        },
        ChaseCam {
            yaw_offset: 0.0,
            pitch: 0.25,
            distance: 15.0,
            back: Vec3::Z,
            helm_yaw: 0.0,
            helm_pitch: HELM_PITCH,
        },
    ));
    if atmosphere_enabled() {
        // Himmel aus Streuung (Rayleigh/Mie/Ozon), Farbe haengt vom Sonnenstand ab; skaliert mit der
        // Sonnenhelligkeit, passt daher zur vorhandenen Lichtabstimmung (daynight.rs)
        cam.insert((Atmosphere::EARTH, AtmosphereSettings::default()));
    }
}

/// Blickwinkel (Gieren, Nicken) vom Auge zum Plotter, im Bootskoordinatensystem.
fn plotter_look() -> (f32, f32) {
    let d = PLOTTER_SCREEN - HELM_EYE;
    let yaw = (-d.x).atan2(-d.z);
    let pitch = d.y.atan2(Vec2::new(d.x, d.z).length());
    (yaw, pitch)
}

#[allow(clippy::too_many_arguments)]
pub fn camera_input(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    settings_open: Res<SettingsOpen>,
    chart: Option<Res<ChartView>>,
    plotter: Option<Res<crate::plotter_menu::PlotterPointer>>,
    mut mode: ResMut<CameraMode>,
    mut motion: EventReader<MouseMotion>,
    mut wheel: EventReader<MouseWheel>,
    mut q: Query<&mut ChaseCam>,
) {
    let Ok(mut cam) = q.single_mut() else {
        return;
    };
    let chart_full = chart.is_some_and(|c| c.mode == ChartMode::Full);

    if keys.just_pressed(KeyCode::KeyV) {
        *mode = match *mode {
            CameraMode::Chase => CameraMode::Helm,
            CameraMode::Helm => CameraMode::Chase,
        };
    }

    let delta: Vec2 = motion.read().map(|e| e.delta).sum();
    // Linke Maustaste gehoert dem Regler bzw. der Karte, wenn diese offen sind
    // ... und dem Plotter, wenn dort gedrueckt wurde (plotter_menu.rs)
    let on_plotter = plotter.is_some_and(|p| p.captured);
    let left_free = !settings_open.0 && !chart_full && !on_plotter;
    let drag = buttons.pressed(MouseButton::Right) || (left_free && buttons.pressed(MouseButton::Left));

    match *mode {
        CameraMode::Chase => {
            if drag {
                cam.yaw_offset -= delta.x * 0.005;
                cam.pitch = (cam.pitch + delta.y * 0.004).clamp(-0.05, 1.45);
            }
            for ev in wheel.read() {
                if chart_full || settings_open.0 {
                    continue;
                }
                let amount = match ev.unit {
                    MouseScrollUnit::Line => ev.y,
                    MouseScrollUnit::Pixel => ev.y / 40.0,
                };
                cam.distance = (cam.distance * (1.0 - amount * 0.1)).clamp(4.0, 150.0);
            }
            if keys.just_pressed(KeyCode::KeyC) {
                cam.yaw_offset = 0.0;
                cam.pitch = 0.25;
            }
        }
        CameraMode::Helm => {
            // Mausrad zoomt hier den Plotter (chart.rs)
            wheel.clear();
            if drag {
                cam.helm_yaw -= delta.x * 0.004;
                cam.helm_pitch = (cam.helm_pitch - delta.y * 0.004).clamp(-1.3, 0.9);
            }
            if keys.just_pressed(KeyCode::KeyP) {
                let (yaw, pitch) = plotter_look();
                let looking = (cam.helm_yaw - yaw).abs() < 0.05 && (cam.helm_pitch - pitch).abs() < 0.05;
                (cam.helm_yaw, cam.helm_pitch) = if looking { (0.0, HELM_PITCH) } else { (yaw, pitch) };
            }
            if keys.just_pressed(KeyCode::KeyC) {
                cam.helm_yaw = 0.0;
                cam.helm_pitch = HELM_PITCH;
            }
        }
    }
}

pub fn camera_follow(
    time: Res<Time>,
    ocean: Res<Ocean>,
    coast: Res<Coast>,
    mode: Res<CameraMode>,
    player: Res<crate::ships::PlayerShip>,
    boat_q: Query<&Transform, (With<Boat>, Without<ChaseCam>)>,
    mut cam_q: Query<(&mut Transform, &mut ChaseCam), Without<Boat>>,
) {
    // Augenpunkt am Steuerstand und Blickziel je nach gefahrenem Schiff
    let helm_eye = player.current.as_ref().map(|t| t.bridge_eye()).unwrap_or(HELM_EYE);
    let target_h = 1.2 + (helm_eye.y - HELM_EYE.y).max(0.0) * 0.5;
    let Ok(boat) = boat_q.single() else {
        return;
    };
    let Ok((mut tf, mut cam)) = cam_q.single_mut() else {
        return;
    };

    let mut back = boat.back().as_vec3();
    back.y = 0.0;
    let back = back.normalize_or(Vec3::Z);
    // Kamera dreht weich hinter dem Boot her
    let t = 1.0 - (-2.5 * time.delta_secs()).exp();
    cam.back = cam.back.lerp(back, t).normalize_or(back);

    if *mode == CameraMode::Helm {
        // fest mit dem Boot verbunden: Rollen und Stampfen spuert man mit
        let eye = boat.transform_point(helm_eye);
        let rot = boat.rotation * Quat::from_rotation_y(cam.helm_yaw) * Quat::from_rotation_x(cam.helm_pitch);
        *tf = Transform::from_translation(eye).with_rotation(rot);
        return;
    }

    let dir = Quat::from_rotation_y(cam.yaw_offset) * cam.back;
    let target = boat.translation + Vec3::Y * target_h;
    let mut pos = target + dir * cam.distance * cam.pitch.cos() + Vec3::Y * cam.distance * cam.pitch.sin();
    let min_y = water_height(&ocean, &coast, pos.x, pos.z).max(coast.ground_height(pos.x, pos.z)) + 0.6;
    pos.y = pos.y.max(min_y);

    *tf = Transform::from_translation(pos).looking_at(target, Vec3::Y);
}
