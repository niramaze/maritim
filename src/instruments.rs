//! Instrumente am Steuerstand (nur in der Ego-Ansicht, V):
//!   links  Kompass als Band (5/10-Grad-Striche, Nord rot, Steuerstrich in der Mitte)
//!   rechts Echolot: Grundprofil der letzten 60 s (Steine/Wracks eingerechnet), Tiefenskala automatisch
//! Gezeichnet auf der CPU in ein kleines Bild (512 x 128), wie das Radar.

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::boat::Boat;
use crate::camera::CameraMode;
use crate::coast::Coast;

const W: usize = 512;
const H: usize = 128;
const HALF: usize = W / 2;
const SAMPLE_SECS: f32 = 0.25;
const HISTORY: usize = 240; // 60 s

#[derive(Resource)]
struct Instruments {
    image: Handle<Image>,
    depths: VecDeque<f32>,
    timer: f32,
}

#[derive(Component)]
struct Panel;
#[derive(Component)]
struct PanelText;

pub struct InstrumentsPlugin;

impl Plugin for InstrumentsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(Update, update.after(crate::boat::boat_physics));
    }
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let image = images.add(Image::new_fill(
        Extent3d {
            width: W as u32,
            height: H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[10, 14, 20, 230],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    ));
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                // oben in den Himmel, unter der Geldanzeige: verdeckt weder Plotter,
                // Steuerrad noch Horizont (getestet 26.11. auf 1280 x 720)
                top: Val::Px(78.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-(W as f32) / 2.0)),
                width: Val::Px(W as f32),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            GlobalZIndex(3),
            Panel,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new(""),
                TextFont {
                    font_size: 15.0,
                    ..default()
                },
                TextColor(Color::srgb(0.75, 0.95, 1.0)),
                PanelText,
            ));
            p.spawn((
                ImageNode::new(image.clone()),
                Node {
                    width: Val::Px(W as f32),
                    height: Val::Px(H as f32),
                    ..default()
                },
            ));
        });
    commands.insert_resource(Instruments {
        image,
        depths: VecDeque::with_capacity(HISTORY),
        timer: 0.0,
    });
}

fn put(d: &mut [u8], x: i32, y: i32, c: [u8; 4]) {
    if x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H {
        let i = (y as usize * W + x as usize) * 4;
        d[i..i + 4].copy_from_slice(&c);
    }
}

#[allow(clippy::too_many_arguments)]
fn update(
    time: Res<Time>,
    mode: Res<CameraMode>,
    coast: Res<Coast>,
    mut inst: ResMut<Instruments>,
    mut images: ResMut<Assets<Image>>,
    boat: Query<&Transform, With<Boat>>,
    mut panel: Query<&mut Node, With<Panel>>,
    mut text: Query<&mut Text, With<PanelText>>,
    cam: Query<&crate::camera::ChaseCam>,
    binocular: Option<Res<crate::camera::Binocular>>,
) {
    let Ok(tf) = boat.single() else {
        return;
    };
    // Echolot zeichnet immer auf (Verlauf ist beim Umschalten schon da)
    let depth = coast.hard_depth(tf.translation.x, tf.translation.z);
    inst.timer += time.delta_secs();
    if inst.timer >= SAMPLE_SECS {
        inst.timer = 0.0;
        if inst.depths.len() == HISTORY {
            inst.depths.pop_front();
        }
        inst.depths.push_back(depth);
    }
    // Blick nach unten (Plotter, Taste P): Tafel ausblenden, sie haengt sonst vor der Konsole
    let looking_down = cam.single().is_ok_and(|c| c.helm_pitch < -0.35);
    let bino = binocular.is_some_and(|b| b.on);
    let show = *mode == CameraMode::Helm && !looking_down && !bino;
    if let Ok(mut n) = panel.single_mut() {
        let d = if show { Display::Flex } else { Display::None };
        if n.display != d {
            n.display = d;
        }
    }
    if !show {
        return;
    }
    let f = tf.forward();
    let heading = f.x.atan2(-f.z).to_degrees().rem_euclid(360.0);
    if let Ok(mut t) = text.single_mut() {
        let s = format!(
            "KOMPASS  {heading:03.0}°                                         ECHOLOT  {}",
            if depth > 0.0 { format!("{depth:.1} m") } else { "-- (Grund)".into() }
        );
        if t.0 != s {
            t.0 = s;
        }
    }

    let Some(img) = images.get_mut(&inst.image) else {
        return;
    };
    let Some(d) = img.data.as_mut() else {
        return;
    };
    // Hintergrund
    for px in d.chunks_exact_mut(4) {
        px.copy_from_slice(&[10, 14, 20, 230]);
    }

    // --- Kompassband: 1 Pixel = 0.5 Grad, Mitte = Kurs ---------------------------
    let deg_per_px = 0.5;
    for x in 0..HALF as i32 {
        let deg = heading + (x - HALF as i32 / 2) as f32 * deg_per_px;
        let degn = deg.rem_euclid(360.0);
        let frac10 = (degn / 10.0).fract();
        let frac5 = (degn / 5.0).fract();
        let near = |fr: f32| fr < deg_per_px / 10.0 || fr > 1.0 - deg_per_px / 10.0;
        let near5 = |fr: f32| fr < deg_per_px / 5.0 || fr > 1.0 - deg_per_px / 5.0;
        let cardinal = (degn / 90.0).fract() < deg_per_px / 90.0 || (degn / 90.0).fract() > 1.0 - deg_per_px / 90.0;
        let north = degn < deg_per_px || degn > 360.0 - deg_per_px;
        let (len, col) = if north {
            (70, [255, 60, 50, 255])
        } else if cardinal {
            (60, [240, 240, 240, 255])
        } else if near(frac10) {
            (40, [180, 200, 210, 255])
        } else if near5(frac5) {
            (22, [120, 140, 150, 255])
        } else {
            continue;
        };
        for y in 0..len {
            put(d, x, H as i32 - 10 - y, col);
        }
    }
    // Steuerstrich (Mitte)
    for y in 0..H as i32 {
        put(d, HALF as i32 / 2, y, [255, 200, 60, 255]);
    }
    // Trennlinie
    for y in 0..H as i32 {
        put(d, HALF as i32, y, [60, 70, 80, 255]);
    }

    // --- Echolot: Profil von links (alt) nach rechts (jetzt) ---------------------
    let max_depth = inst.depths.iter().copied().fold(5.0f32, f32::max) * 1.2;
    let n = inst.depths.len();
    for (k, &dp) in inst.depths.iter().enumerate() {
        let x = HALF as i32 + 2 + ((k + HISTORY - n) as f32 / HISTORY as f32 * (HALF - 4) as f32) as i32;
        let y_ground = ((dp.max(0.0) / max_depth) * (H as f32 - 6.0)) as i32 + 3;
        // Wasser hell, Grund braun
        for y in 3..H as i32 {
            let c = if y < y_ground {
                [20, 40, 70, 255]
            } else if y < y_ground + 3 {
                [230, 170, 60, 255] // Echo-Linie
            } else {
                [90, 60, 35, 255]
            };
            put(d, x, y, c);
            put(d, x + 1, y, c);
        }
    }
    // Tiefenlinien alle 5 / 10 m
    let step = if max_depth > 40.0 { 10.0 } else { 5.0 };
    let mut m = step;
    while m < max_depth {
        let y = ((m / max_depth) * (H as f32 - 6.0)) as i32 + 3;
        for x in (HALF as i32 + 2..W as i32).step_by(4) {
            put(d, x, y, [90, 110, 130, 255]);
        }
        m += step;
    }
}
