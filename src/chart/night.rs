//! Nachtpalette der Seekarte (wie bei ECDIS/Kartenplottern): Ein zweiter Durchgang
//! zeichnet das fertige Kartenbild mit einem kleinen Shader um (dunkler Grund, helle Schrift,
//! Farbton bleibt). Nur aktiv, wenn es Nacht ist und die Karte sichtbar ist.
//! Der Shader ist ins Programm eingebaut (kein Dateipfad, der fehlen koennte).

use bevy::asset::{load_internal_asset, weak_handle};
use bevy::prelude::*;
use bevy::render::camera::{ClearColorConfig, RenderTarget};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderRef, TextureDimension, TextureFormat, TextureUsages,
};
use bevy::render::view::RenderLayers;
use bevy::sprite::{Material2d, Material2dPlugin};

use super::{ChartMode, ChartView, FullImage, MiniImage};
use crate::camera::CameraMode;
use crate::daynight::DayTime;

const NIGHT_SHADER: Handle<Shader> = weak_handle!("6b7e2d0c-1d0e-4a5c-9a39-3f9a3c1e7b21");
const LAYER: usize = 2;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct NightMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub source: Handle<Image>,
}

impl Material2d for NightMaterial {
    fn fragment_shader() -> ShaderRef {
        NIGHT_SHADER.into()
    }
}

#[derive(Resource)]
pub struct ChartNight {
    pub image: Handle<Image>,
    /// Nachtbild ist gerade in Benutzung
    pub active: bool,
    camera: Entity,
    quad: Entity,
    size: Vec2,
}

pub struct NightPlugin;

impl Plugin for NightPlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, NIGHT_SHADER, "chart_night.wgsl", Shader::from_wgsl);
        app.add_plugins(Material2dPlugin::<NightMaterial>::default())
            .add_systems(PostStartup, setup_night)
            .add_systems(Update, update_night.after(super::display));
    }
}

fn new_target(size: Vec2) -> Image {
    let mut image = Image::new_fill(
        Extent3d {
            width: size.x as u32,
            height: size.y as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Bgra8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    image
}

fn setup_night(
    mut commands: Commands,
    view: Res<ChartView>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<NightMaterial>>,
) {
    let handle = images.add(new_target(view.size));
    let camera = commands
        .spawn((
            Camera2d,
            Camera {
                target: RenderTarget::Image(handle.clone().into()),
                // nach der Kartenkamera (order -1)
                order: 0,
                clear_color: ClearColorConfig::Custom(Color::BLACK),
                is_active: false,
                ..default()
            },
            RenderLayers::layer(LAYER),
        ))
        .id();
    let quad = commands
        .spawn((
            Mesh2d(meshes.add(Rectangle::new(view.size.x, view.size.y))),
            MeshMaterial2d(materials.add(NightMaterial {
                source: view.image.clone(),
            })),
            Transform::default(),
            RenderLayers::layer(LAYER),
        ))
        .id();
    commands.insert_resource(ChartNight {
        image: handle,
        active: false,
        camera,
        quad,
        size: view.size,
    });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_night(
    view: Res<ChartView>,
    daytime: Res<DayTime>,
    cam_mode: Res<CameraMode>,
    mut night: ResMut<ChartNight>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cams: Query<&mut Camera>,
    mut quads: Query<&mut Mesh2d>,
    mut nodes: Query<&mut ImageNode, Or<(With<FullImage>, With<MiniImage>)>>,
) {
    let visible = view.mode != ChartMode::Off || *cam_mode == CameraMode::Helm;
    let dark = daytime.phase_name() == "Nacht";
    let on = visible && dark;

    // Fenstergroesse geaendert: Nachtbild und Flaeche mitziehen
    if (view.size - night.size).abs().max_element() > 0.5 {
        night.size = view.size;
        if let Some(img) = images.get_mut(&night.image) {
            img.resize(Extent3d {
                width: view.size.x as u32,
                height: view.size.y as u32,
                depth_or_array_layers: 1,
            });
        }
        if let Ok(mut m) = quads.get_mut(night.quad) {
            m.0 = meshes.add(Rectangle::new(view.size.x, view.size.y));
        }
    }
    if let Ok(mut c) = cams.get_mut(night.camera) {
        if c.is_active != on {
            c.is_active = on;
        }
    }
    night.active = on;
    // Anzeige umschalten: nachts das umgezeichnete Bild, ungedimmt (es ist schon dunkel)
    let (want, tint) = if on {
        (night.image.clone(), Color::WHITE)
    } else {
        (view.image.clone(), super::night_tint(&daytime))
    };
    for mut n in &mut nodes {
        if n.image != want {
            n.image = want.clone();
        }
        if n.color != tint {
            n.color = tint;
        }
    }
}
