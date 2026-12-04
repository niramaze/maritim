//! Steuerstand fuer die Ego-Ansicht: Kartenplotter mit der Live-Seekarte,
//! Steuerrad (dreht mit dem Ruder) und Gashebel (bewegt sich mit dem Gas).
//!
//! Bootskoordinaten: x = Steuerbord, y = oben, -z = Bug.
//! Konsole: Quader 1.7 x 0.7 x 1.6 bei (0, 0.8, 0.4) -> Oberkante y = 1.15, Rueckseite z = 1.2.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use crate::boat::Boat;
use crate::chart::{night_tint, ChartView, CHART_H, CHART_W};
use crate::daynight::DayTime;

/// Augenpunkt des Steuermanns (steht hinter der Konsole)
pub const HELM_EYE: Vec3 = Vec3::new(0.0, 1.85, 1.8);
/// Mitte des Plotterbildschirms (fuer "P = auf Plotter schauen")
pub const PLOTTER_SCREEN: Vec3 = Vec3::new(0.3, 1.342, 1.018);

const PLOTTER_POS: Vec3 = Vec3::new(0.3, 1.33, 1.0);
const PANEL_TILT: f32 = -0.6; // Oberkante zum Bug geneigt
/// Breite des Plotterbildschirms (m)
pub const SCREEN_W: f32 = 0.46;
/// Hoehe der Tastenleiste unter dem Bildschirm (m)
pub const KEY_STRIP_H: f32 = 0.048;
/// Spalt zwischen Bildschirm und Tastenleiste (m)
const KEY_GAP: f32 = 0.008;
/// Abstand der Bildflaeche vor der Gehaeusemitte (m)
const SCREEN_OFFSET: f32 = 0.0205;

/// Hoehe des Plotterbildschirms (m)
pub fn screen_h() -> f32 {
    SCREEN_W * CHART_H as f32 / CHART_W as f32
}

/// Mitte und Drehung von Bildschirm bzw. Tastenleiste im Bootssystem.
pub fn panel_frame(part: crate::plotter_menu::PanelPart) -> (Vec3, Quat) {
    let tilt = Quat::from_rotation_x(PANEL_TILT);
    let base = PLOTTER_POS + tilt * Vec3::Z * SCREEN_OFFSET;
    let center = match part {
        crate::plotter_menu::PanelPart::Screen => base,
        crate::plotter_menu::PanelPart::Keys => {
            base + tilt * Vec3::Y * -(screen_h() / 2.0 + KEY_GAP + KEY_STRIP_H / 2.0)
        }
    };
    (center, tilt)
}
const WHEEL_POS: Vec3 = Vec3::new(-0.22, 1.36, 1.12);
const LEVER_POS: Vec3 = Vec3::new(0.66, 1.17, 0.98);

#[derive(Component)]
pub struct PlotterScreen(Handle<StandardMaterial>);
#[derive(Component)]
pub struct SteeringWheel;
#[derive(Component)]
pub struct ThrottleLever;

pub fn spawn_cockpit(
    mut commands: Commands,
    view: Res<ChartView>,
    // am Motorboot-Modell befestigt: verschwindet mit ihm beim Schiffswechsel
    boat: Query<Entity, With<crate::boat::MotorboatModel>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(boat) = boat.single() else {
        return;
    };
    let tilt = Quat::from_rotation_x(PANEL_TILT);
    let normal = tilt * Vec3::Z;

    let black = materials.add(StandardMaterial {
        base_color: Color::srgb(0.03, 0.03, 0.035),
        perceptual_roughness: 0.4,
        ..default()
    });
    let chrome = materials.add(StandardMaterial {
        base_color: Color::srgb(0.75, 0.76, 0.78),
        metallic: 0.9,
        perceptual_roughness: 0.25,
        ..default()
    });
    let screen = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(view.image.clone()),
        unlit: true,
        ..default()
    });
    let knob = materials.add(Color::srgb(0.7, 0.05, 0.05));

    let screen_w = SCREEN_W;
    let screen_h = screen_h();
    // Gehaeuse reicht unten ueber die Tastenleiste (plotter_menu.rs)
    let below = KEY_GAP + KEY_STRIP_H + 0.012;
    let housing_h = screen_h + 0.025 + below;
    let housing_shift = tilt * Vec3::Y * ((0.025 - below) / 2.0);

    commands.entity(boat).with_children(|b| {
        // Kartenplotter: Gehaeuse + Bildschirm
        b.spawn((
            Mesh3d(meshes.add(Cuboid::new(screen_w + 0.04, housing_h, 0.04))),
            MeshMaterial3d(black.clone()),
            Transform::from_translation(PLOTTER_POS + housing_shift).with_rotation(tilt),
        ));
        b.spawn((
            Mesh3d(meshes.add(Rectangle::new(screen_w, screen_h))),
            MeshMaterial3d(screen.clone()),
            Transform::from_translation(PLOTTER_POS + normal * SCREEN_OFFSET).with_rotation(tilt),
            PlotterScreen(screen),
        ));
        // Halterung
        b.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.12, 0.08, 0.1))),
            MeshMaterial3d(black.clone()),
            Transform::from_xyz(PLOTTER_POS.x, 1.18, PLOTTER_POS.z - 0.05),
        ));

        // Steuerrad (Kranz + Speichen + Nabe), Achse zeigt zum Steuermann
        let wheel_base = tilt * Quat::from_rotation_x(FRAC_PI_2);
        b.spawn((
            Mesh3d(meshes.add(Torus::new(0.155, 0.185))),
            MeshMaterial3d(black.clone()),
            Transform::from_translation(WHEEL_POS).with_rotation(wheel_base),
            SteeringWheel,
        ))
        .with_children(|w| {
            for size in [Vec3::new(0.34, 0.014, 0.014), Vec3::new(0.014, 0.014, 0.34)] {
                w.spawn((Mesh3d(meshes.add(Cuboid::from_size(size))), MeshMaterial3d(chrome.clone())));
            }
            w.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.035, 0.05))),
                MeshMaterial3d(chrome.clone()),
            ));
        });
        // Lenksaeule
        b.spawn((
            Mesh3d(meshes.add(Cylinder::new(0.02, 0.2))),
            MeshMaterial3d(chrome.clone()),
            Transform::from_translation(WHEEL_POS - wheel_base * Vec3::Y * 0.1).with_rotation(wheel_base),
        ));

        // Gashebel (Drehpunkt in der Konsole)
        b.spawn((
            Transform::from_translation(LEVER_POS),
            Visibility::default(),
            ThrottleLever,
        ))
        .with_children(|l| {
            l.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.012, 0.22))),
                MeshMaterial3d(chrome.clone()),
                Transform::from_xyz(0.0, 0.11, 0.0),
            ));
            l.spawn((
                Mesh3d(meshes.add(Sphere::new(0.03))),
                MeshMaterial3d(knob),
                Transform::from_xyz(0.0, 0.22, 0.0),
            ));
        });
        // Gehaeuse des Gashebels
        b.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.1, 0.06, 0.18))),
            MeshMaterial3d(black),
            Transform::from_xyz(LEVER_POS.x, 1.17, LEVER_POS.z),
        ));
    });
}

#[allow(clippy::type_complexity)]
pub fn animate_cockpit(
    boat: Query<&Boat>,
    mut wheel: Query<&mut Transform, (With<SteeringWheel>, Without<ThrottleLever>)>,
    mut lever: Query<&mut Transform, (With<ThrottleLever>, Without<SteeringWheel>)>,
) {
    let Ok(b) = boat.single() else {
        return;
    };
    let wheel_base = Quat::from_rotation_x(PANEL_TILT) * Quat::from_rotation_x(FRAC_PI_2);
    if let Ok(mut t) = wheel.single_mut() {
        // anderthalb Umdrehungen von Anschlag zu Anschlag
        t.rotation = wheel_base * Quat::from_rotation_y(-b.rudder * 4.7);
    }
    if let Ok(mut t) = lever.single_mut() {
        t.rotation = Quat::from_rotation_x(-b.throttle * 0.7);
    }
}

/// Plotter nachts: Nachtpalette (falls aktiv), sonst abdunkeln (blendet sonst die Nachtsicht).
pub fn plotter_tint(
    daytime: Res<DayTime>,
    view: Res<ChartView>,
    night: Option<Res<crate::chart::night::ChartNight>>,
    screens: Query<&PlotterScreen>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let night_on = night.as_ref().is_some_and(|n| n.active);
    let (tint, tex) = match &night {
        Some(n) if night_on => (Color::WHITE, n.image.clone()),
        _ => (night_tint(&daytime), view.image.clone()),
    };
    for s in &screens {
        if let Some(m) = materials.get(&s.0) {
            if m.base_color == tint && m.base_color_texture.as_ref() == Some(&tex) {
                continue;
            }
        }
        if let Some(m) = materials.get_mut(&s.0) {
            m.base_color = tint;
            m.base_color_texture = Some(tex.clone());
        }
    }
}
