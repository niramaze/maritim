//! Nachthimmel: Sterne (drehen sich mit der Sternzeit um den Himmelspol) und Mond mit Phase.
//!
//! Naeherungen (fuer ein Spiel ausreichend, nicht fuer Navigation):
//! - Mondphase aus dem synodischen Monat (29,530589 Tage) seit dem Neumond 6.1.2000 18:14 UTC.
//! - Mondposition = Sonnenbahn des Tages, um Phase x 24,84 h verschoben (Vollmond steht der Sonne gegenueber).
//! - Sterne: zufaellige, feste Verteilung mit wenigen hellen und vielen schwachen Sternen.
//! Sterne und Mond ignorieren den Nebel; tagsueber ueberstrahlt die Atmosphaere sie von selbst.

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::camera::ChaseCam;
use crate::daynight::DayTime;

const STAR_DIST: f32 = 45_000.0;
const MOON_DIST: f32 = 44_000.0;
const SYNODIC: f64 = 29.530_589;

#[derive(Component)]
struct Stars(Handle<StandardMaterial>);
#[derive(Component)]
struct Moon {
    mat: Handle<StandardMaterial>,
    phase_shown: f32,
}

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_sky)
            .add_systems(Update, update_sky.after(crate::camera::camera_follow));
    }
}

/// Tage seit dem Neumond 6.1.2000 18:14 UTC.
fn days_since_new_moon(dt: &DayTime) -> f64 {
    let y = dt.year as f64;
    let leap_days = ((dt.year - 1997) / 4) as f64; // grob genug fuer 2000..2099
    let days_2000 = (y - 2000.0) * 365.0 + leap_days + dt.day_of_year as f64 - 1.0;
    let utc = dt.hour as f64 - dt.utc_offset() as f64;
    days_2000 + utc / 24.0 - (5.0 + 18.23 / 24.0)
}

/// Mondphase 0 = Neumond, 0,5 = Vollmond.
pub fn moon_phase(dt: &DayTime) -> f32 {
    (days_since_new_moon(dt) / SYNODIC).rem_euclid(1.0) as f32
}

/// Hoehe und Azimut (Grad) des Mondes.
pub fn moon_position(dt: &DayTime) -> (f32, f32) {
    let phase = moon_phase(dt);
    dt.sun_at(dt.hour - phase * 24.84)
}

/// Beleuchteter Anteil der Mondscheibe (0 Neumond .. 1 Vollmond).
pub fn moon_illumination(dt: &DayTime) -> f32 {
    (1.0 - (moon_phase(dt) * std::f32::consts::TAU).cos()) * 0.5
}

fn direction(el_deg: f32, az_deg: f32) -> Vec3 {
    let (e, a) = (el_deg.to_radians(), az_deg.to_radians());
    Vec3::new(e.cos() * a.sin(), e.sin(), -e.cos() * a.cos())
}

fn spawn_sky(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    // Sterne als kleine Quadrate, die zur Kamera zeigen (Mittelpunkt im Ursprung des Sternfelds)
    let mut pos = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();
    let mut seed: u32 = 12345;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    for _ in 0..3000 {
        let z = rnd() * 2.0 - 1.0;
        let a = rnd() * std::f32::consts::TAU;
        let r = (1.0 - z * z).sqrt();
        let d = Vec3::new(r * a.cos(), z, r * a.sin());
        // Helligkeit: viele schwache, wenige helle Sterne
        let m = rnd().powf(4.0);
        // 1,5 bis 3 Pixel bei 1280 x 720 (kleiner wird nicht gerastert, FEHLER.md Nr. 41)
        let size = STAR_DIST * (0.0007 + 0.0009 * m);
        let tint = rnd();
        let c = Vec3::new(0.85 + 0.15 * tint, 0.9, 1.0 - 0.2 * tint) * (0.35 + 1.6 * m);
        let centre = d * STAR_DIST;
        let u = d.any_orthonormal_vector() * size;
        let v = d.cross(u).normalize() * size;
        let base = pos.len() as u32;
        for p in [centre - u - v, centre + u - v, centre + u + v, centre - u + v] {
            pos.push(p.to_array());
            col.push([c.x, c.y, c.z, 1.0]);
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let n = pos.len();
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx));
    let star_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        unlit: true,
        fog_enabled: false,
        cull_mode: None,
        ..default()
    });
    commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(star_mat.clone()), Transform::default(), Stars(star_mat)));

    // Mond als Scheibe (Quad zur Kamera gedreht), Phase als Textur
    let moon_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(images.add(moon_image(0.5))),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        fog_enabled: false,
        cull_mode: None,
        ..default()
    });
    let r = MOON_DIST * (0.26f32).to_radians().tan();
    commands.spawn((
        Mesh3d(meshes.add(Rectangle::new(2.0 * r, 2.0 * r))),
        MeshMaterial3d(moon_mat.clone()),
        Transform::default(),
        Visibility::Hidden,
        Moon { mat: moon_mat, phase_shown: -1.0 },
    ));
}

/// Mondscheibe mit beleuchtetem Teil je Phase (zunehmend = rechts hell, Nordhalbkugel).
fn moon_image(phase: f32) -> Image {
    const N: u32 = 128;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    // Terminator: x-Grenze der Ellipse; k von -1 (Neumond) bis 1 (Vollmond)
    let k = -(phase * std::f32::consts::TAU).cos();
    let waxing = phase < 0.5;
    for y in 0..N {
        for x in 0..N {
            let fx = (x as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let fy = (y as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let r2 = fx * fx + fy * fy;
            let px = if r2 > 1.0 {
                [0, 0, 0, 0]
            } else {
                let half = (1.0 - fy * fy).max(0.0).sqrt();
                let sx = if waxing { fx } else { -fx };
                let lit = sx > -k * half;
                // leichte Mare-Flecken
                let mare = ((fx * 7.0).sin() * (fy * 5.0).cos() * 0.5 + 0.5) * 0.15;
                let v = if lit { 1.0 - mare } else { 0.03 };
                let c = (v * 255.0) as u8;
                let edge = ((1.0 - r2.sqrt()) * 40.0).clamp(0.0, 1.0);
                [c, c, (c as f32 * 0.95) as u8, (edge * 255.0) as u8]
            };
            data.extend_from_slice(&px);
        }
    }
    Image::new(
        Extent3d { width: N, height: N, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[allow(clippy::type_complexity)]
fn update_sky(
    dt: Res<DayTime>,
    cam: Query<&Transform, (With<ChaseCam>, Without<Stars>, Without<Moon>)>,
    mut stars: Query<(&Stars, &mut Transform, &mut Visibility), (Without<ChaseCam>, Without<Moon>)>,
    mut moon: Query<(&mut Moon, &mut Transform, &mut Visibility), (Without<ChaseCam>, Without<Stars>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Ok(cam) = cam.single() else {
        return;
    };
    let sun_el = dt.sun_elevation_deg();
    let dark = crate::ocean::smoothstep(-4.0, -14.0, sun_el);
    // Sterne: um den Himmelspol drehen (Achse nach Norden, um die Breite angehoben)
    let lat = crate::geo::origin().0 as f32;
    let axis = Vec3::new(0.0, lat.to_radians().sin(), -lat.to_radians().cos()).normalize();
    let sidereal = (dt.hour + dt.day_of_year as f32 * 0.0657) * 15.04_f32.to_radians();
    if let Ok((s, mut tf, mut vis)) = stars.single_mut() {
        // tagsueber ganz aus (schwarze Punkte waeren sonst am blauen Himmel zu sehen)
        vis.set_if_neq(if dark > 0.01 { Visibility::Inherited } else { Visibility::Hidden });
        tf.translation = cam.translation;
        tf.rotation = Quat::from_axis_angle(axis, -sidereal);
        // unlit: es zaehlt die Grundfarbe (x Vertex-Farbe), nicht emissive
        let want = Color::LinearRgba(LinearRgba::WHITE * (2.5 * dark));
        if materials.get(&s.0).is_some_and(|m| m.base_color != want) {
            if let Some(m) = materials.get_mut(&s.0) {
                m.base_color = want;
            }
        }
    }
    if let Ok((mut m, mut tf, mut vis)) = moon.single_mut() {
        let (el, az) = moon_position(&dt);
        let d = direction(el, az);
        tf.translation = cam.translation + d * MOON_DIST;
        tf.look_at(cam.translation, Vec3::Y);
        tf.rotate_local_y(std::f32::consts::PI); // Vorderseite zur Kamera
        let night = crate::ocean::smoothstep(2.0, -8.0, sun_el);
        vis.set_if_neq(if el > -1.0 && night > 0.02 { Visibility::Inherited } else { Visibility::Hidden });
        let phase = moon_phase(&dt);
        if (phase - m.phase_shown).abs() > 0.01 {
            m.phase_shown = phase;
            let img = images.add(moon_image(phase));
            if let Some(mat) = materials.get_mut(&m.mat) {
                mat.base_color_texture = Some(img);
            }
        }
        let want = Color::LinearRgba(LinearRgba::rgb(1.0, 0.97, 0.9) * (1.5 + 2.0 * night));
        if materials.get(&m.mat).is_some_and(|x| x.base_color != want) {
            if let Some(mat) = materials.get_mut(&m.mat) {
                mat.base_color = want;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i32, day: u32, hour: f32) -> DayTime {
        DayTime { hour, running: false, day_of_year: day, year }
    }

    #[test]
    fn vollmond_und_neumond_bekannter_daten() {
        // Vollmond 25.1.2024 17:54 UTC = 18:54 MEZ
        let p = moon_phase(&at(2024, 25, 18.9));
        assert!((p - 0.5).abs() < 0.04, "Vollmond erwartet, Phase {p}");
        assert!(moon_illumination(&at(2024, 25, 18.9)) > 0.97);
        // Neumond 11.1.2024 11:57 UTC = 12:57 MEZ
        let n = moon_phase(&at(2024, 11, 12.95));
        assert!(n < 0.04 || n > 0.96, "Neumond erwartet, Phase {n}");
        // Hinweis fuer Testfotos: Mond am 15.10.2026 23:30
        let (el, az) = moon_position(&at(2026, 288, 23.5));
        println!("Mond 15.10.2026 23:30: Phase {:.2}, Hoehe {el:.0}, Azimut {az:.0}", moon_phase(&at(2026, 288, 23.5)));
    }
}
