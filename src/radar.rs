//! Radar (PPI-Anzeige, Norden oben) unten links.
//! O schaltet: aus -> 1,5 sm -> 3 sm -> 6 sm -> aus.
//!
//! Echo-Modell (einfach, aber nach echtem Prinzip):
//!   * drehender Strahl (2.5 s je Umlauf); je Bild werden nur die neu ueberstrichenen
//!     Peilungen berechnet und ins Bild geschrieben (alte Echos bleiben bis zum naechsten Umlauf)
//!   * Land: Gelaende ueber Wasser liefert Echo; hinter dem ersten Landecho wird es schwaecher
//!     (Radarschatten), nach ~1 km Land kommt nichts mehr
//!   * Ziele: KI-Schiffe (Groesse nach Laenge) und Tonnen
//!   * Ringe je Drittel des Bereichs, Vorauslinie

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::boat::Boat;
use crate::coast::Coast;
use crate::seamarks::Floating;
use crate::traffic::AiShip;

const N: usize = 512;
const R: f32 = (N / 2 - 4) as f32;
const NM: f32 = 1852.0;
const SWEEP_SECS: f32 = 2.5;
const RANGES: [f32; 3] = [1.5, 3.0, 6.0];

#[derive(Resource)]
pub struct Radar {
    /// None = aus, sonst Index in RANGES
    range: Option<usize>,
    angle: f32,
    image: Handle<Image>,
}

#[derive(Component)]
struct RadarScreen;
#[derive(Component)]
struct RadarLabel;

pub struct RadarPlugin;

impl Plugin for RadarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(Update, (radar_input, radar_sweep).chain().after(crate::boat::boat_physics));
    }
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let image = Image::new_fill(
        Extent3d {
            width: N as u32,
            height: N as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Rgba8UnormSrgb,
        // CPU-Kopie behalten: das Bild wird laufend auf der CPU beschrieben
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    let handle = images.add(image);
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(12.0),
                bottom: Val::Px(12.0),
                width: Val::Px(340.0),
                height: Val::Px(362.0),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            GlobalZIndex(4),
            RadarScreen,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new(""),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.6, 1.0, 0.5)),
                RadarLabel,
            ));
            p.spawn((
                ImageNode::new(handle.clone()),
                Node {
                    width: Val::Px(340.0),
                    height: Val::Px(340.0),
                    ..default()
                },
            ));
        });
    commands.insert_resource(Radar {
        range: None,
        angle: 0.0,
        image: handle,
    });
}

fn radar_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut radar: ResMut<Radar>,
    mut screen: Query<&mut Node, With<RadarScreen>>,
    mut label: Query<&mut Text, With<RadarLabel>>,
    mut images: ResMut<Assets<Image>>,
) {
    if !keys.just_pressed(KeyCode::KeyO) {
        return;
    }
    radar.range = match radar.range {
        None => Some(0),
        Some(i) if i + 1 < RANGES.len() => Some(i + 1),
        Some(_) => None,
    };
    if let Ok(mut n) = screen.single_mut() {
        n.display = if radar.range.is_some() { Display::Flex } else { Display::None };
    }
    if let (Ok(mut t), Some(i)) = (label.single_mut(), radar.range) {
        t.0 = format!("RADAR  {} sm  (Ringe {} sm)   O weiter", RANGES[i], RANGES[i] / 3.0);
    }
    // Bereich gewechselt: Bild leeren
    if let Some(img) = images.get_mut(&radar.image) {
        if let Some(d) = img.data.as_mut() {
            d.fill(0);
        }
    }
}

fn put(d: &mut [u8], x: i32, y: i32, c: [u8; 4]) {
    if x >= 0 && y >= 0 && (x as usize) < N && (y as usize) < N {
        let i = (y as usize * N + x as usize) * 4;
        d[i..i + 4].copy_from_slice(&c);
    }
}

#[allow(clippy::too_many_arguments)]
fn radar_sweep(
    time: Res<Time>,
    coast: Res<Coast>,
    mut radar: ResMut<Radar>,
    mut images: ResMut<Assets<Image>>,
    boat: Query<&Transform, With<Boat>>,
    ships: Query<(&Transform, &AiShip), Without<Boat>>,
    buoys: Query<&GlobalTransform, With<Floating>>,
) {
    let Some(ri) = radar.range else {
        return;
    };
    let Ok(own) = boat.single() else {
        return;
    };
    let range = RANGES[ri] * NM;
    let me = Vec2::new(own.translation.x, own.translation.z);
    let f = own.forward();
    let heading = f.x.atan2(-f.z);

    // Ziele als (Peilung, Entfernung, Groesse in Pixeln)
    let mut targets: Vec<(f32, f32, f32)> = Vec::new();
    for (t, s) in &ships {
        let d = Vec2::new(t.translation.x, t.translation.z) - me;
        if d.length() < range {
            targets.push((d.x.atan2(-d.y), d.length(), (s.length / range * R).max(2.5)));
        }
    }
    for g in &buoys {
        let p = g.translation();
        let d = Vec2::new(p.x, p.z) - me;
        if d.length() < range {
            targets.push((d.x.atan2(-d.y), d.length(), 1.6));
        }
    }

    let old = radar.angle;
    let new = old + time.delta_secs() / SWEEP_SECS * std::f32::consts::TAU;
    radar.angle = new % std::f32::consts::TAU;
    let Some(img) = images.get_mut(&radar.image) else {
        return;
    };
    let Some(d) = img.data.as_mut() else {
        return;
    };
    let c = (N / 2) as f32;
    let step_angle = 1.0 / R; // etwa ein Pixel am Rand
    let mut a = old;
    let bin = range / R;
    while a < new {
        let (sin, cos) = a.sin_cos();
        let dir = Vec2::new(sin, -cos); // Bild: x rechts = Ost, y unten = Sued
        let mut land_seen = 0.0f32;
        for i in 0..R as i32 {
            let rr = i as f32;
            let px = (c + dir.x * rr) as i32;
            let py = (c + dir.y * rr) as i32;
            let dist = rr * bin;
            // Welt: Ost = +x, Nord = -z
            let wx = me.x + sin * dist;
            let wz = me.y - cos * dist;
            let mut col = [0u8, 25, 8, 235]; // Grund: dunkles Gruen
            if coast.ground_height(wx, wz) > 0.3 {
                let strength = (1.0 - land_seen / 1000.0).max(0.0);
                if strength > 0.05 {
                    col = [
                        (90.0 * strength) as u8 + 40,
                        (230.0 * strength) as u8 + 25,
                        (60.0 * strength) as u8 + 8,
                        255,
                    ];
                }
                land_seen += bin;
            }
            // Entfernungsringe
            let ring = (rr / R * 3.0).fract();
            if i > 4 && (ring < 0.004 || ring > 0.996) {
                col = [40, 110, 50, 255];
            }
            put(d, px, py, col);
        }
        // Ziele auf diesem Strahl
        for &(brg, dist, size) in &targets {
            let diff = (brg - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            if diff.abs() <= step_angle * size.max(1.0) {
                let rr = dist / bin;
                for k in -(size as i32)..=(size as i32) {
                    let r2 = rr + k as f32 * 0.5;
                    put(d, (c + dir.x * r2) as i32, (c + dir.y * r2) as i32, [255, 240, 120, 255]);
                }
            }
        }
        a += step_angle;
    }
    // Vorauslinie und Mittelpunkt
    let hd = Vec2::new(heading.sin(), -heading.cos());
    for i in 0..R as i32 {
        put(d, (c + hd.x * i as f32) as i32, (c + hd.y * i as f32) as i32, [220, 220, 220, 255]);
    }
    // Rand ausserhalb des Kreises durchsichtig lassen (rundes Bild)
    for k in 0..360 {
        let t = (k as f32).to_radians();
        put(d, (c + t.cos() * (R + 1.0)) as i32, (c + t.sin() * (R + 1.0)) as i32, [60, 140, 70, 255]);
    }
}
