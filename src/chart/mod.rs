//! Elektronische Seekarte (ECDIS-/Kartenplotter-aehnlich).
//!
//! Die Karte ist eine eigene 2D-Szene (Render-Ebene 1), die eine eigene Kamera
//! in ein Bild ("Render to Texture") zeichnet. Dieses eine Bild wird ueberall
//! verwendet: als Vollbild-Karte (M), als Mini-Karte unten rechts und auf dem
//! Kartenplotter im Steuerstand (Ego-Ansicht, V). Das Bild passt sich der
//! Fenstergroesse an, damit die Vollbild-Karte den ganzen Bildschirm fuellt.
//!
//! Inhalt: Europa-Uebersicht (EMODnet, ~2 km) + Detailkarte Kieler Foerde.
//! Kartenkoordinaten: x = Ost, y = Nord (Meter), also (x, -z) der 3D-Welt.
//! Zoom = Meter pro Pixel.

pub mod base;
pub mod declutter;
mod destinations;
mod europe;
mod features;
pub mod lines;
pub mod nav;
pub mod night;
mod overlay;
pub mod sectors;
pub mod symbols;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::render::camera::{ClearColorConfig, RenderTarget};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::RenderLayers;
use bevy::ui::RelativeCursorPosition;
use bevy::window::PrimaryWindow;

use crate::boat::Boat;
use crate::camera::CameraMode;
use crate::coast::Coast;
use crate::daynight::DayTime;
use crate::settings::SettingsOpen;

/// Anfangsgroesse des Kartenbilds (wird an das Fenster angepasst)
pub const CHART_W: u32 = 1920;
pub const CHART_H: u32 = 1080;
/// Groesste Bildgroesse (Grafikspeicher)
const MAX_PIXELS: Vec2 = Vec2::new(2560.0, 1600.0);
const LAYER: usize = 1;
const MIN_SCALE: f32 = 0.5;
/// ganz Europa passt ins Bild
const MAX_SCALE: f32 = 3000.0;
const ZOOM_STEP: f32 = 0.85;
/// Ab hier gibt es nur noch die grobe Europa-Uebersicht
pub const DETAIL_LIMIT: f32 = 60.0;

pub fn layer() -> RenderLayers {
    RenderLayers::layer(LAYER)
}

pub fn to_chart(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, -z)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ChartMode {
    #[default]
    Off,
    Mini,
    Full,
}

#[derive(Resource)]
pub struct ChartView {
    pub mode: ChartMode,
    /// Bildmitte in Kartenkoordinaten
    pub center: Vec2,
    /// Meter pro Pixel
    pub scale: f32,
    /// Karte folgt dem eigenen Schiff
    pub follow: bool,
    /// Das gerenderte Kartenbild (fuer UI und Plotter)
    pub image: Handle<Image>,
    /// Groesse des Kartenbilds in Pixeln
    pub size: Vec2,
    /// Kartenposition unter dem Mauszeiger (nur Vollbild)
    pub cursor: Option<Vec2>,
    /// Kurs oben (Head-up) statt Norden oben
    pub head_up: bool,
    /// Drehung der Kartenkamera (Bogenmass, 0 = Norden oben)
    pub rotation: f32,
    last_rotation: f32,
    drag_last: Option<Vec2>,
    last_scale: f32,
    scale_changed: bool,
    camera: Entity,
}

/// Wird auf Pixelgroesse skaliert (Symbole, Texte bleiben beim Zoomen gleich gross)
/// und bei gedrehter Karte aufrecht gehalten.
#[derive(Component)]
pub struct ScreenSized;

/// ScreenSized-Objekt, das seine Drehung selbst setzt (eigenes Schiff, Kursvektor).
#[derive(Component)]
pub struct OwnRotation;

/// Nur sichtbar bis zu diesem Massstab (Meter pro Pixel).
#[derive(Component)]
pub struct Lod {
    pub max_scale: f32,
}

/// Nur sichtbar zwischen zwei Massstaeben (z. B. Meeresnamen nur von weitem).
#[derive(Component)]
pub struct LodRange {
    pub min_scale: f32,
    pub max_scale: f32,
}

#[derive(Component)]
struct ChartCamera;
#[derive(Component)]
struct FullRoot;
#[derive(Component)]
struct FullImage;
#[derive(Component)]
struct MiniImage;

pub struct ChartPlugin;

impl Plugin for ChartPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<overlay::TrackHistory>()
            .add_plugins(nav::NavPlugin)
            .add_plugins(night::NightPlugin)
            .add_plugins(destinations::DestinationsPlugin)
            .insert_resource(sectors::load())
            .add_systems(Update, sectors::draw_sectors.after(display))
            .add_systems(Startup, setup_chart)
            .add_systems(
                Update,
                (
                    fit_to_window,
                    crate::plotter_menu::plotter_pointer,
                    chart_input,
                    update_view,
                    scale_dependent,
                    declutter::declutter,
                    overlay::clear_track_on_reset,
                    overlay::update_ship,
                    rebuild_lines,
                    overlay::update_grid,
                    overlay::update_info,
                    display,
                )
                    .chain()
                    .after(crate::camera::camera_follow),
            );
    }
}

fn setup_chart(
    mut commands: Commands,
    coast: Res<Coast>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    // Bild, in das die Kartenkamera zeichnet
    let mut image = Image::new_fill(
        Extent3d {
            width: CHART_W,
            height: CHART_H,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[255, 255, 255, 255],
        TextureFormat::Bgra8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    let handle = images.add(image);

    let camera = commands
        .spawn((
            Camera2d,
            Camera {
                target: RenderTarget::Image(handle.clone().into()),
                order: -1,
                // ausserhalb aller Daten: helles Grau statt Weiss (Weiss = tiefes Wasser)
                clear_color: ClearColorConfig::Custom(Color::srgb(0.86, 0.86, 0.84)),
                is_active: false,
                ..default()
            },
            layer(),
            ChartCamera,
        ))
        .id();

    let mut a = features::Assets2d {
        images: &mut images,
        meshes: &mut meshes,
        materials: &mut materials,
    };
    europe::spawn_europe(&mut commands, &mut a);
    features::spawn_features(&mut commands, &coast, &mut a);
    overlay::spawn_overlay(&mut commands, &mut a, camera);

    // Vollbild-Karte (M): fuellt das ganze Fenster
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                display: Display::None,
                ..default()
            },
            GlobalZIndex(5),
            FullRoot,
        ))
        .with_child((
            ImageNode::new(handle.clone()),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            Interaction::default(),
            RelativeCursorPosition::default(),
            FullImage,
        ));

    // Mini-Karte unten rechts
    commands.spawn((
        ImageNode::new(handle.clone()),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(12.0),
            bottom: Val::Px(12.0),
            width: Val::Px(480.0),
            height: Val::Px(480.0 * CHART_H as f32 / CHART_W as f32),
            border: UiRect::all(Val::Px(2.0)),
            display: Display::None,
            ..default()
        },
        BorderColor(Color::srgb(0.1, 0.1, 0.15)),
        GlobalZIndex(4),
        MiniImage,
    ));

    commands.insert_resource(ChartView {
        mode: ChartMode::Off,
        center: Vec2::ZERO,
        scale: 4.0,
        follow: true,
        image: handle,
        size: Vec2::new(CHART_W as f32, CHART_H as f32),
        cursor: None,
        head_up: false,
        rotation: 0.0,
        last_rotation: 0.0,
        drag_last: None,
        last_scale: 0.0,
        scale_changed: false,
        camera,
    });
}

impl ChartView {
    /// Relative Bildposition (0..1, oben links) -> Kartenkoordinaten
    pub fn uv_to_chart(&self, uv: Vec2) -> Vec2 {
        self.center + self.screen_to_world(Vec2::new((uv.x - 0.5) * self.size.x, (0.5 - uv.y) * self.size.y) * self.scale)
    }

    /// Zoomen um Stufen (positiv = hinein), bei freier Karte zum Mauszeiger hin.
    pub fn zoom(&mut self, steps: f32) {
        let old = self.scale;
        let new = (old * ZOOM_STEP.powf(steps)).clamp(MIN_SCALE, MAX_SCALE);
        // ohne Folgen: Zoom zum Mauszeiger hin (wie in Kartenprogrammen)
        if let (Some(c), false) = (self.cursor, self.follow) {
            self.center = c + (self.center - c) * (new / old);
        }
        self.scale = new;
    }

    /// Bildschirm-Richtung (Meter, y oben) -> Karten-Richtung (bei gedrehter Karte)
    pub fn screen_to_world(&self, v: Vec2) -> Vec2 {
        Vec2::from_angle(self.rotation).rotate(v)
    }
}

/// Kartenbild an die Fenstergroesse anpassen (echtes Vollbild, scharf).
fn fit_to_window(
    window: Query<&Window, With<PrimaryWindow>>,
    mut view: ResMut<ChartView>,
    mut images: ResMut<Assets<Image>>,
) {
    let Ok(win) = window.single() else {
        return;
    };
    let phys = win.physical_size().as_vec2();
    if phys.x < 64.0 || phys.y < 64.0 {
        return; // minimiert
    }
    let fit = (MAX_PIXELS / phys).min_element().min(1.0);
    let want = (phys * fit).round();
    if (want - view.size).abs().max_element() < 2.0 {
        return;
    }
    if let Some(img) = images.get_mut(&view.image) {
        img.resize(Extent3d {
            width: want.x as u32,
            height: want.y as u32,
            depth_or_array_layers: 1,
        });
        view.size = want;
    }
}

#[allow(clippy::too_many_arguments)]
fn chart_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: EventReader<MouseWheel>,
    cam_mode: Res<CameraMode>,
    settings_open: Res<SettingsOpen>,
    mut view: ResMut<ChartView>,
    full: Query<(&Interaction, &RelativeCursorPosition), With<FullImage>>,
    plotter: Res<crate::plotter_menu::PlotterPointer>,
) {
    if keys.just_pressed(KeyCode::KeyM) {
        view.mode = match view.mode {
            ChartMode::Off => ChartMode::Mini,
            ChartMode::Mini => ChartMode::Full,
            ChartMode::Full => ChartMode::Off,
        };
        if view.mode != ChartMode::Full {
            view.follow = true;
        }
    }
    // K: direkt Vollbild-Karte an/aus
    if keys.just_pressed(KeyCode::KeyK) {
        view.mode = if view.mode == ChartMode::Full { ChartMode::Off } else { ChartMode::Full };
        if view.mode != ChartMode::Full {
            view.follow = true;
        }
    }
    if keys.just_pressed(KeyCode::KeyF) {
        view.follow = true;
    }
    // U: Kurs oben <-> Norden oben
    if keys.just_pressed(KeyCode::KeyU) {
        view.head_up = !view.head_up;
    }

    let mut steps = 0.0;
    if keys.any_just_pressed([KeyCode::PageUp, KeyCode::NumpadAdd, KeyCode::Equal]) {
        steps += 1.0;
    }
    if keys.any_just_pressed([KeyCode::PageDown, KeyCode::NumpadSubtract, KeyCode::Minus]) {
        steps -= 1.0;
    }
    let wheel_for_chart = !settings_open.0 && (view.mode == ChartMode::Full || *cam_mode == CameraMode::Helm);
    for ev in wheel.read() {
        if wheel_for_chart {
            steps += match ev.unit {
                MouseScrollUnit::Line => ev.y,
                MouseScrollUnit::Pixel => ev.y / 40.0,
            };
        }
    }

    // Mauszeiger und Verschieben (nur Vollbild)
    view.cursor = None;
    if view.mode == ChartMode::Full && !settings_open.0 {
        if let Ok((interaction, rel)) = full.single() {
            if let Some(uv) = rel.normalized {
                if uv.cmpge(Vec2::ZERO).all() && uv.cmple(Vec2::ONE).all() {
                    view.cursor = Some(view.uv_to_chart(uv));
                }
                if *interaction == Interaction::Pressed {
                    if let Some(last) = view.drag_last {
                        let d = uv - last;
                        if d.length_squared() > 0.0 {
                            let delta = view.screen_to_world(Vec2::new(d.x * view.size.x, -d.y * view.size.y) * view.scale);
                            view.center -= delta;
                            view.follow = false;
                        }
                    }
                    view.drag_last = Some(uv);
                } else {
                    view.drag_last = None;
                }
            }
        }
    } else if let Some(uv) = plotter.uv.filter(|_| *cam_mode == CameraMode::Helm) {
        // Maus auf dem Plotter im Steuerstand (plotter_menu.rs): Zeiger und Verschieben
        view.cursor = Some(view.uv_to_chart(uv));
        if plotter.captured && plotter.hover.is_none() {
            if let Some(last) = view.drag_last {
                let d = uv - last;
                if d.length_squared() > 0.0 {
                    let delta = view.screen_to_world(Vec2::new(d.x * view.size.x, -d.y * view.size.y) * view.scale);
                    view.center -= delta;
                    view.follow = false;
                }
            }
            view.drag_last = Some(uv);
        } else {
            view.drag_last = None;
        }
    } else {
        view.drag_last = None;
    }

    if steps != 0.0 {
        view.zoom(steps);
    }
}

#[allow(clippy::type_complexity)]
fn update_view(
    time: Res<Time>,
    boat: Query<&Transform, (With<Boat>, Without<ChartCamera>)>,
    cam_mode: Res<CameraMode>,
    mut view: ResMut<ChartView>,
    mut cam: Query<(&mut Camera, &mut Transform, &mut Projection), With<ChartCamera>>,
) {
    if let Ok(b) = boat.single() {
        if view.follow {
            view.center = to_chart(b.translation.x, b.translation.z);
        }
        // Kurs oben: Kamera so drehen, dass die Vorausrichtung nach oben zeigt
        let f = b.forward();
        let heading = f.x.atan2(-f.z); // Bogenmass, im Uhrzeigersinn von Nord
        let target = if view.head_up { -heading } else { 0.0 };
        let diff = (target - view.rotation + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        let k = (time.delta_secs() * 5.0).min(1.0);
        view.rotation = if diff.abs() < 1e-4 { target } else { view.rotation + diff * k };
    }
    let Ok((mut camera, mut tf, mut proj)) = cam.get_mut(view.camera) else {
        return;
    };
    let active = view.mode != ChartMode::Off || *cam_mode == CameraMode::Helm;
    if camera.is_active != active {
        camera.is_active = active;
    }
    tf.translation = view.center.extend(500.0);
    tf.rotation = Quat::from_rotation_z(view.rotation);
    if let Projection::Orthographic(o) = &mut *proj {
        if (o.scale - view.scale).abs() > 1e-6 {
            o.scale = view.scale;
        }
    }
}

#[allow(clippy::type_complexity)]
fn scale_dependent(
    mut view: ResMut<ChartView>,
    mut sized: Query<(&mut Transform, Has<OwnRotation>), With<ScreenSized>>,
    mut lods: Query<(&Lod, &mut Visibility), Without<LodRange>>,
    mut ranges: Query<(&LodRange, &mut Visibility), Without<Lod>>,
) {
    // gedrehte Karte: Symbole und Texte aufrecht halten
    if (view.rotation - view.last_rotation).abs() > 1e-5 {
        view.last_rotation = view.rotation;
        let r = Quat::from_rotation_z(view.rotation);
        for (mut t, own) in &mut sized {
            if !own {
                t.rotation = r;
            }
        }
    }
    let changed = (view.scale - view.last_scale).abs() > 1e-5;
    view.scale_changed = changed;
    if !changed {
        return;
    }
    view.last_scale = view.scale;
    let s = view.scale;
    for (mut t, _) in &mut sized {
        t.scale = Vec3::splat(s);
    }
    let vis = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for (lod, mut v) in &mut lods {
        v.set_if_neq(vis(s <= lod.max_scale));
    }
    for (r, mut v) in &mut ranges {
        v.set_if_neq(vis(s >= r.min_scale && s <= r.max_scale));
    }
}

fn rebuild_lines(view: Res<ChartView>, mut layers: Query<&mut lines::LineLayer>, mut meshes: ResMut<Assets<Mesh>>) {
    // Detail-Linien nur neu aufbauen, solange sie ueberhaupt sichtbar sind
    let force = view.scale_changed && view.scale <= DETAIL_LIMIT * 2.0;
    lines::rebuild_all(view.scale, force, &mut layers, &mut meshes);
}

/// Sichtbarkeit von Vollbild/Mini-Karte, abgedunkelt bei Nacht (wie Nachtmodus am Plotter).
#[allow(clippy::type_complexity)]
fn display(
    view: Res<ChartView>,
    daytime: Res<DayTime>,
    mut full: Query<&mut Node, (With<FullRoot>, Without<MiniImage>)>,
    mut mini: Query<&mut Node, (With<MiniImage>, Without<FullRoot>)>,
    mut images: Query<&mut ImageNode, Or<(With<FullImage>, With<MiniImage>)>>,
) {
    let show = |on: bool| if on { Display::Flex } else { Display::None };
    if let Ok(mut n) = full.single_mut() {
        let d = show(view.mode == ChartMode::Full);
        if n.display != d {
            n.display = d;
        }
    }
    if let Ok(mut n) = mini.single_mut() {
        let d = show(view.mode == ChartMode::Mini);
        if n.display != d {
            n.display = d;
        }
        let h = Val::Px(480.0 * view.size.y / view.size.x);
        if n.height != h {
            n.height = h;
        }
    }
    let tint = night_tint(&daytime);
    for mut img in &mut images {
        if img.color != tint {
            img.color = tint;
        }
    }
}

/// Helligkeit der Kartendarstellung: Tag, Daemmerung, Nacht (blendfrei).
pub fn night_tint(daytime: &DayTime) -> Color {
    match daytime.phase_name() {
        "Tag" => Color::WHITE,
        "Daemmerung" => Color::srgb(0.8, 0.8, 0.82),
        _ => Color::srgb(0.5, 0.5, 0.56),
    }
}
