//! Himmelslicht als Umgebungskarte (Image Based Lighting).
//!
//! Ohne Umgebungskarte bekommt jede Flaeche nur ein gleichmaessiges Umgebungslicht: Lack, Glas
//! und Wasser spiegeln nichts, Schattenseiten sind flach grau - das wirkt "nach Spiel".
//! Hier wird ein einfacher, zum Sonnenstand passender Himmel (Zenit blau, Horizont hell,
//! Glanz um die Sonne, unten dunkles Wasser/Land) als Wuerfelkarte berechnet:
//! - specular: 64 px mit Mip-Stufen, jede Stufe staerker weichgezeichnet (Rauheit)
//! - diffuse: 8 px, stark gemittelt (Licht von oben heller als von unten)
//!
//! Alle paar Sekunden neu, wenn sich die Sonne merklich bewegt hat.

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};

use crate::camera::ChaseCam;
use crate::daynight::DayTime;

pub struct EnvMapPlugin;

impl Plugin for EnvMapPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SkyEnv>()
            .add_systems(Update, update_envmap.after(crate::weather::apply_weather).after(crate::daynight::update_lighting));
    }
}

#[derive(Resource, Default)]
struct SkyEnv {
    diffuse: Option<Handle<Image>>,
    specular: Option<Handle<Image>>,
    last_sun: Vec3,
    last_overcast: f32,
}

/// Staerke der Umgebungskarte bei vollem Tag (cd/m^2 je Einheit der Karte)
const DAY_INTENSITY: f32 = 550.0;

/// IEEE-754 binary16 aus f32 (Werte hier positiv und < 65000).
fn f16(v: f32) -> u16 {
    let v = v.max(0.0);
    if v == 0.0 {
        return 0;
    }
    let bits = v.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let man = (bits >> 13) & 0x3ff;
    if exp <= 0 {
        return 0;
    }
    if exp >= 31 {
        return 0x7bff;
    }
    ((exp as u32) << 10 | man) as u16
}

/// Richtung eines Texels (u, v in -1..1) auf Wuerfelseite `face` (+X, -X, +Y, -Y, +Z, -Z).
fn face_dir(face: usize, u: f32, v: f32) -> Vec3 {
    match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    }
    .normalize()
}

/// Himmelsleuchtdichte (relativ, linear RGB) in Richtung d.
fn sky(d: Vec3, sun: Vec3, day: f32, overcast: f32) -> Vec3 {
    let el = d.y;
    let sun_el = sun.y;
    // Tageshimmel: Zenit tiefblau, Horizont weisslich; Daemmerung: Horizont orange
    let zenith = Vec3::new(0.18, 0.36, 0.78);
    let horizon = Vec3::new(0.55, 0.66, 0.8);
    let dusk = Vec3::new(1.0, 0.55, 0.3);
    let warm = (1.0 - (sun_el * 6.0).clamp(0.0, 1.0)) * (sun_el > -0.15) as i32 as f32;
    let hor = horizon.lerp(dusk, warm * 0.7);
    let t = el.max(0.0).powf(0.45);
    let mut c = hor.lerp(zenith, t);
    // Glanz um die Sonne (Mie), staerker in Horizontnaehe
    let cos = d.dot(sun).max(0.0);
    c += Vec3::new(1.0, 0.9, 0.75).lerp(dusk, warm) * (cos.powf(8.0) * 0.8 + cos.powf(64.0) * 2.0);
    // bedeckt: grau und gleichmaessig
    let grey = Vec3::splat(0.7 + 0.25 * t);
    c = c.lerp(grey, overcast * 0.85);
    if el < 0.0 {
        // unten: Wasser/Land, dunkel, nimmt etwas Himmelsfarbe auf
        let ground = Vec3::new(0.08, 0.1, 0.11) + hor * 0.12;
        let k = (-el * 8.0).clamp(0.0, 1.0);
        c = hor.lerp(ground, k);
    }
    c * (0.02 + 0.98 * day)
}

fn cube(size: u32, mips: u32, samples: u32, sun: Vec3, day: f32, overcast: f32, base_spread: f32) -> Image {
    let mut data: Vec<u8> = Vec::new();
    // Layout wgpu: je Ebene (Seite) alle Mip-Stufen hintereinander
    for face in 0..6 {
        for m in 0..mips {
            let n = (size >> m).max(1);
            // Streuwinkel waechst mit der Mip-Stufe (Rauheit = m / (mips-1))
            let rough = if mips > 1 { m as f32 / (mips - 1) as f32 } else { 1.0 };
            let spread = base_spread.max(rough * rough * 1.6);
            for y in 0..n {
                for x in 0..n {
                    let u = (x as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                    let v = (y as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                    let d = face_dir(face, u, v);
                    let mut c = Vec3::ZERO;
                    if spread < 0.01 || samples <= 1 {
                        c = sky(d, sun, day, overcast);
                    } else {
                        // Kegel um d (Fibonacci-Spirale)
                        let t = if d.y.abs() < 0.99 { Vec3::Y.cross(d).normalize() } else { Vec3::X };
                        let b = d.cross(t);
                        let mut wsum = 0.0;
                        for s in 0..samples {
                            let r = ((s as f32 + 0.5) / samples as f32).sqrt() * spread;
                            let a = s as f32 * 2.399_963;
                            let dir = (d + (t * a.cos() + b * a.sin()) * r).normalize();
                            let w = dir.dot(d).max(0.0);
                            c += sky(dir, sun, day, overcast) * w;
                            wsum += w;
                        }
                        c /= wsum.max(1e-4);
                    }
                    for ch in [c.x, c.y, c.z, 1.0] {
                        data.extend_from_slice(&f16(ch).to_le_bytes());
                    }
                }
            }
        }
    }
    // mit Mip-Stufen: Image::new prueft nur die Grundgroesse, darum Daten selbst einsetzen
    let mut img = Image::new_uninit(
        Extent3d { width: size, height: size, depth_or_array_layers: 6 },
        TextureDimension::D2,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.data = Some(data);
    img.texture_descriptor.mip_level_count = mips;
    img.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    img
}

fn update_envmap(
    mut commands: Commands,
    mut env: ResMut<SkyEnv>,
    dt: Res<DayTime>,
    weather: Option<Res<crate::weather::Weather>>,
    mut images: ResMut<Assets<Image>>,
    cams: Query<(Entity, Option<&EnvironmentMapLight>), With<ChaseCam>>,
    mut ambient: ResMut<AmbientLight>,
) {
    let (el, az_deg) = dt.sun_at(dt.hour);
    let (e, az) = (el.to_radians(), az_deg.to_radians());
    let sun = Vec3::new(e.cos() * az.sin(), e.sin(), -e.cos() * az.cos());
    let overcast = weather.map_or(0.0, |w| w.overcast);
    let day = crate::ocean::smoothstep(-8.0, 15.0, el);
    let changed = env.diffuse.is_none() || sun.angle_between(env.last_sun) > 0.02 || (overcast - env.last_overcast).abs() > 0.05;
    if changed {
        env.last_sun = sun;
        env.last_overcast = overcast;
        let spec = cube(64, 7, 24, sun, 1.0, overcast, 0.0);
        let diff = cube(8, 1, 64, sun, 1.0, overcast, 1.4);
        match (&env.specular, &env.diffuse) {
            (Some(s), Some(d)) => {
                if let Some(i) = images.get_mut(s) {
                    *i = spec;
                }
                if let Some(i) = images.get_mut(d) {
                    *i = diff;
                }
            }
            _ => {
                env.specular = Some(images.add(spec));
                env.diffuse = Some(images.add(diff));
            }
        }
    }
    // Umgebungslicht kommt jetzt hauptsaechlich aus der Karte; ein Rest bleibt fuer die Nacht
    let intensity = DAY_INTENSITY * (0.03 + 0.97 * day) * (1.0 - 0.3 * overcast);
    ambient.brightness *= 0.25;
    for (cam, has) in &cams {
        match has {
            Some(l) if (l.intensity - intensity).abs() < 1.0 => {}
            _ => {
                commands.entity(cam).insert(EnvironmentMapLight {
                    diffuse_map: env.diffuse.clone().unwrap(),
                    specular_map: env.specular.clone().unwrap(),
                    intensity,
                    ..default()
                });
            }
        }
    }
}
