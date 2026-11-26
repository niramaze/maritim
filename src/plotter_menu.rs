//! Plotter-Menue im Steuerstand: Tastenleiste unter dem Kartenplotter, mit der Maus bedienbar,
//! dazu Maus direkt auf dem Plotterbild (Wegpunkt per Rechtsklick, Karte verschieben, Zoom zum Zeiger).
//!
//! Treffer-Rechnung ohne Picking-Plugin: Strahl aus der Kamera (aktuelle Transform, nicht die vom
//! letzten Bild - sonst Versatz bei Fahrt) gegen die geneigte Plotterebene im Bootssystem.
//! Die Tastenleiste ist ein eigenes kleines Bild, in das eine 2D-Kamera die UI-Knoepfe zeichnet.

use bevy::render::render_asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::camera::RenderTarget;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::RenderLayers;
use bevy::window::PrimaryWindow;

use crate::boat::{Boat, MotorboatModel};
use crate::camera::{CameraMode, ChaseCam};
use crate::chart::nav::{NavSettings, Route};
use crate::chart::{night_tint, ChartMode, ChartView};
use crate::cockpit::{panel_frame, KEY_STRIP_H, SCREEN_W};
use crate::daynight::DayTime;
use crate::settings::SettingsOpen;

/// Pixel der Tastenleiste
const STRIP_PX: UVec2 = UVec2::new(1152, 96);
/// Render-Ebene der Tastenleisten-Kamera (sonst nichts darauf)
const STRIP_LAYER: usize = 29;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlotterKey {
    ZoomIn,
    ZoomOut,
    Orientation,
    Follow,
    Ebl,
    ClearRoute,
}

pub const KEYS: [PlotterKey; 6] = [
    PlotterKey::ZoomIn,
    PlotterKey::ZoomOut,
    PlotterKey::Orientation,
    PlotterKey::Follow,
    PlotterKey::Ebl,
    PlotterKey::ClearRoute,
];

/// Was die Maus gerade am Plotter tut (wird von Karte und Kamera gelesen).
#[derive(Resource, Default)]
pub struct PlotterPointer {
    /// Mauszeiger auf dem Kartenbild (0..1, oben links)
    pub uv: Option<Vec2>,
    /// Mauszeiger ueber einer Taste
    pub hover: Option<usize>,
    /// Linke Maustaste wurde am Plotter gedrueckt: Kamera nicht drehen, Karte verschieben
    pub captured: bool,
    /// Kurz aufleuchtende Taste (Index, Restzeit)
    flash: Option<(usize, f32)>,
}

#[derive(Component)]
pub struct KeyStrip(Handle<StandardMaterial>);
#[derive(Component)]
struct KeyButton(usize);
#[derive(Component)]
struct KeyLabel(usize);

pub struct PlotterMenuPlugin;

impl Plugin for PlotterMenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlotterPointer>()
            .add_systems(PostStartup, spawn_key_strip.after(crate::cockpit::spawn_cockpit))
            .add_systems(Update, (update_strip_ui, tint_strip).after(plotter_pointer));
    }
}

fn strip_image() -> Image {
    let mut image = Image::new_fill(
        Extent3d {
            width: STRIP_PX.x,
            height: STRIP_PX.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[8, 10, 14, 255],
        TextureFormat::Bgra8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    image
}

fn spawn_key_strip(
    mut commands: Commands,
    model: Query<Entity, With<MotorboatModel>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(model) = model.single() else {
        return;
    };
    let image = images.add(strip_image());
    let cam = commands
        .spawn((
            Camera2d,
            Camera {
                target: RenderTarget::Image(image.clone().into()),
                order: -3,
                clear_color: ClearColorConfig::Custom(Color::srgb(0.03, 0.035, 0.05)),
                ..default()
            },
            RenderLayers::layer(STRIP_LAYER),
        ))
        .id();
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(8.0)),
                column_gap: Val::Px(8.0),
                ..default()
            },
            UiTargetCamera(cam),
        ))
        .with_children(|row| {
            for i in 0..KEYS.len() {
                row.spawn((
                    Node {
                        flex_grow: 1.0,
                        flex_basis: Val::Px(0.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(3.0)),
                        ..default()
                    },
                    BorderRadius::all(Val::Px(10.0)),
                    BackgroundColor(Color::srgb(0.16, 0.18, 0.22)),
                    BorderColor(Color::srgb(0.35, 0.38, 0.44)),
                    KeyButton(i),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new(""),
                        TextFont {
                            font_size: 25.0,
                            ..default()
                        },
                        TextColor(Color::srgb(0.9, 0.93, 0.97)),
                        KeyLabel(i),
                    ));
                });
            }
        });

    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(image),
        unlit: true,
        ..default()
    });
    let (center, rot) = panel_frame(PanelPart::Keys);
    commands.entity(model).with_children(|b| {
        b.spawn((
            Mesh3d(meshes.add(Rectangle::new(SCREEN_W, KEY_STRIP_H))),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(center).with_rotation(rot),
            KeyStrip(material),
        ));
    });
}

/// Welche Flaeche des Plotters
#[derive(Clone, Copy)]
pub enum PanelPart {
    Screen,
    Keys,
}

/// Strahl aus der Kamera durch den Mauszeiger (aktuelle Kamera-Transform).
fn cursor_ray(window: &Window, camera: &Camera, cam_tf: &Transform) -> Option<Ray3d> {
    let cursor = window.cursor_position()?;
    camera.viewport_to_world(&GlobalTransform::from(*cam_tf), cursor).ok()
}

/// Lokale Trefferkoordinaten (x rechts, y oben, Meter) auf einer Plotterflaeche.
fn hit_local(ray: Ray3d, boat: &Transform, part: PanelPart) -> Option<Vec2> {
    let (local_center, local_rot) = panel_frame(part);
    let center = boat.transform_point(local_center);
    let rot = boat.rotation * local_rot;
    let n = rot * Vec3::Z;
    let denom = ray.direction.dot(n);
    if denom.abs() < 1e-6 {
        return None;
    }
    let t = (center - ray.origin).dot(n) / denom;
    if t <= 0.0 {
        return None;
    }
    let p = ray.origin + *ray.direction * t - center;
    Some(Vec2::new(p.dot(rot * Vec3::X), p.dot(rot * Vec3::Y)))
}

/// Mauszeiger auf Plotterbild/Tastenleiste bestimmen und Tasten ausfuehren.
#[allow(clippy::too_many_arguments)]
pub fn plotter_pointer(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    mode: Res<CameraMode>,
    settings_open: Res<SettingsOpen>,
    window: Query<&Window, With<PrimaryWindow>>,
    cam: Query<(&Camera, &Transform), (With<ChaseCam>, Without<Boat>)>,
    boat: Query<&Transform, With<Boat>>,
    model: Query<&Visibility, With<MotorboatModel>>,
    mut pointer: ResMut<PlotterPointer>,
    mut view: ResMut<ChartView>,
    mut nav: ResMut<NavSettings>,
    mut route: ResMut<Route>,
) {
    if let Some((i, t)) = pointer.flash {
        let t = t - time.delta_secs();
        pointer.flash = (t > 0.0).then_some((i, t));
    }
    pointer.uv = None;
    pointer.hover = None;
    if !mouse.pressed(MouseButton::Left) {
        pointer.captured = false;
    }
    let cockpit_visible = model.single().is_ok_and(|v| *v != Visibility::Hidden);
    if *mode != CameraMode::Helm || settings_open.0 || view.mode == ChartMode::Full || !cockpit_visible {
        pointer.captured = false;
        return;
    }
    let (Ok(win), Ok((camera, cam_tf)), Ok(boat_tf)) = (window.single(), cam.single(), boat.single()) else {
        return;
    };
    let Some(ray) = cursor_ray(win, camera, cam_tf) else {
        return;
    };
    let screen_h = crate::cockpit::screen_h();
    if let Some(p) = hit_local(ray, boat_tf, PanelPart::Screen) {
        if p.x.abs() <= SCREEN_W / 2.0 && p.y.abs() <= screen_h / 2.0 {
            pointer.uv = Some(Vec2::new(p.x / SCREEN_W + 0.5, 0.5 - p.y / screen_h));
        }
    }
    if let Some(p) = hit_local(ray, boat_tf, PanelPart::Keys) {
        if p.x.abs() <= SCREEN_W / 2.0 && p.y.abs() <= KEY_STRIP_H / 2.0 {
            let i = (((p.x / SCREEN_W) + 0.5) * KEYS.len() as f32).floor() as usize;
            pointer.hover = Some(i.min(KEYS.len() - 1));
        }
    }
    if mouse.just_pressed(MouseButton::Left) && (pointer.uv.is_some() || pointer.hover.is_some()) {
        pointer.captured = true;
    }
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(i) = pointer.hover else {
        return;
    };
    pointer.flash = Some((i, 0.25));
    match KEYS[i] {
        PlotterKey::ZoomIn => view.zoom(1.0),
        PlotterKey::ZoomOut => view.zoom(-1.0),
        PlotterKey::Orientation => view.head_up = !view.head_up,
        PlotterKey::Follow => view.follow = true,
        PlotterKey::Ebl => nav.ebl = !nav.ebl,
        PlotterKey::ClearRoute => {
            if !route.points.is_empty() {
                route.set(Vec::new(), 0);
            }
        }
    }
}

fn key_text(key: PlotterKey, view: &ChartView) -> &'static str {
    match key {
        PlotterKey::ZoomIn => "Zoom +",
        PlotterKey::ZoomOut => "Zoom −",
        PlotterKey::Orientation if view.head_up => "Kurs oben",
        PlotterKey::Orientation => "Nord oben",
        PlotterKey::Follow => "Folgen",
        PlotterKey::Ebl => "Peillinie",
        PlotterKey::ClearRoute => "Route löschen",
    }
}

/// Ist die Taste "eingeschaltet" (hell hinterlegt)?
fn key_active(key: PlotterKey, view: &ChartView, nav: &NavSettings) -> bool {
    match key {
        PlotterKey::Orientation => view.head_up,
        PlotterKey::Follow => view.follow,
        PlotterKey::Ebl => nav.ebl,
        _ => false,
    }
}

fn update_strip_ui(
    pointer: Res<PlotterPointer>,
    view: Res<ChartView>,
    nav: Res<NavSettings>,
    mut buttons: Query<(&KeyButton, &mut BackgroundColor, &mut BorderColor)>,
    mut labels: Query<(&KeyLabel, &mut Text)>,
) {
    for (b, mut bg, mut border) in &mut buttons {
        let key = KEYS[b.0];
        let flash = pointer.flash.is_some_and(|(i, _)| i == b.0);
        let hover = pointer.hover == Some(b.0);
        let active = key_active(key, &view, &nav);
        let c = if flash {
            Color::srgb(0.95, 0.75, 0.2)
        } else if active {
            Color::srgb(0.12, 0.38, 0.55)
        } else {
            Color::srgb(0.16, 0.18, 0.22)
        };
        if bg.0 != c {
            bg.0 = c;
        }
        let e = if hover { Color::srgb(0.95, 0.95, 1.0) } else { Color::srgb(0.35, 0.38, 0.44) };
        if border.0 != e {
            border.0 = e;
        }
    }
    for (l, mut text) in &mut labels {
        let t = key_text(KEYS[l.0], &view);
        if text.0 != t {
            text.0 = t.to_string();
        }
    }
}

/// Nachts abdunkeln wie das Plotterbild.
fn tint_strip(
    daytime: Res<DayTime>,
    strips: Query<&KeyStrip>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let tint = night_tint(&daytime);
    for s in &strips {
        if materials.get(&s.0).is_some_and(|m| m.base_color != tint) {
            if let Some(m) = materials.get_mut(&s.0) {
                m.base_color = tint;
            }
        }
    }
}
