//! Gischt: Spritzwasser am Bug, Schraubenwasser am Heck, Aufschlag beim Eintauchen in eine Welle,
//! Sprühfahnen von brechenden Kämmen bei grober See.
//!
//! Einfache Partikel (Position, Geschwindigkeit, Alter) mit Schwerkraft, Luftwiderstand und Wind.
//! Gezeichnet als zur Kamera gedrehte, weiche Tropfenwolken (ein Mesh, jedes Bild neu befüllt).
//! Ein Tropfen verschwindet, sobald er wieder ins Wasser fällt.

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::view::NoFrustumCulling;

use crate::boat::Boat;
use crate::camera::ChaseCam;
use crate::coast::{water_height, water_vertical_velocity, Coast};
use crate::ocean::Ocean;
use crate::traffic::AiShip;

const MAX: usize = 4000;

#[derive(Clone, Copy)]
struct Drop {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    size: f32,
}

#[derive(Resource, Default)]
pub struct Spray {
    drops: Vec<Drop>,
    rng: u32,
    /// Bruchteil-Zaehler je Quelle, damit auch kleine Raten Partikel erzeugen
    acc: [f32; 4],
    mesh: Option<Handle<Mesh>>,
}

impl Spray {
    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }
    fn spawn(&mut self, d: Drop) {
        if self.drops.len() < MAX {
            self.drops.push(d);
        }
    }
}

/// Weiche Tropfenwolke: einige helle Tropfen in einem Dunsthof (RGBA, sRGB).
fn spray_texture() -> Image {
    const N: u32 = 64;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    let dots: Vec<(f32, f32, f32)> = (0..14)
        .map(|i| {
            let a = i as f32 * 2.399;
            let r = 0.12 + 0.28 * ((i * 7 % 11) as f32 / 11.0);
            (0.5 + a.cos() * r, 0.5 + a.sin() * r, 0.03 + 0.03 * ((i * 5 % 7) as f32 / 7.0))
        })
        .collect();
    for y in 0..N {
        for x in 0..N {
            let u = (x as f32 + 0.5) / N as f32;
            let v = (y as f32 + 0.5) / N as f32;
            let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
            let haze = (1.0 - d).max(0.0).powf(1.6) * 0.55;
            let mut drop: f32 = 0.0;
            for &(cx, cy, r) in &dots {
                let dd = ((u - cx).powi(2) + (v - cy).powi(2)).sqrt();
                drop = drop.max((1.0 - dd / r).clamp(0.0, 1.0));
            }
            let a = (haze + drop * 0.9).min(1.0);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d { width: N, height: N, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

pub fn spawn_spray(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; 4])
        .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
    let handle = meshes.add(mesh);
    let material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.95, 0.97, 1.0, 1.0),
        base_color_texture: Some(images.add(spray_texture())),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.6,
        // Gischt streut das Licht: auch die Schattenseite ist hell
        diffuse_transmission: 0.6,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    commands.spawn((Mesh3d(handle.clone()), MeshMaterial3d(material), Transform::default(), NoFrustumCulling,
        // Tropfenwolken werfen keine (quadratischen) Schatten auf Schaum und sich selbst
        bevy::pbr::NotShadowCaster, bevy::pbr::NotShadowReceiver));
    commands.insert_resource(Spray { rng: 0x1234_5678, mesh: Some(handle), ..default() });
}

#[allow(clippy::too_many_arguments)]
pub fn update_spray(
    time: Res<Time>,
    ocean: Res<Ocean>,
    coast: Res<Coast>,
    mut spray: ResMut<Spray>,
    boat: Query<(&Transform, &Boat)>,
    ships: Query<&AiShip>,
    camera: Query<&GlobalTransform, With<ChaseCam>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let _t = crate::profil::span("gischt");
    let dt = time.delta_secs().min(0.05);
    let to = (ocean.wind_from_deg + 180.0).to_radians();
    let hs = ocean.significant_height();
    let wind = Vec3::new(to.sin(), 0.0, -to.cos()) * (2.0 + hs * 4.0);

    // --- eigenes Boot: Bug, Aufschlag, Heck
    if let Ok((tf, b)) = boat.single() {
        let fwd = tf.forward().as_vec3();
        let right = tf.right().as_vec3();
        let v = b.velocity;
        let speed = Vec2::new(v.x, v.z).dot(Vec2::new(fwd.x, fwd.z)).max(0.0);
        let (len, beam) = (b.size.x, b.size.y);
        let bow = tf.translation + fwd * len * 0.42;
        // Aufschlag: Bug taucht schnell relativ zur Welle ein
        let wh = water_height(&ocean, &coast, bow.x, bow.z);
        let rel_vy = v.y - water_vertical_velocity(&ocean, &coast, bow.x, bow.z);
        let slam = if bow.y < wh + 0.3 { (-rel_vy - 1.0).max(0.0) } else { 0.0 };
        // Rate (Tropfenwolken je Sekunde)
        let bow_rate = ((speed - 3.0).max(0.0).powf(1.5) * 6.0 + slam * slam * 120.0) * (beam / 2.4);
        spray.acc[0] += bow_rate * dt;
        while spray.acc[0] >= 1.0 {
            spray.acc[0] -= 1.0;
            let side = if spray.rand() < 0.5 { -1.0 } else { 1.0 };
            let along = spray.rand() * 0.35;
            let p = bow - fwd * along * len * 0.5 + right * side * beam * (0.2 + along * 0.6);
            let out = right * side * (1.0 + speed * 0.25 + slam * 1.2) * (0.6 + spray.rand() * 0.8);
            let up = Vec3::Y * (1.0 + speed * 0.18 + slam * 1.8) * (0.5 + spray.rand());
            let s = (0.25 + spray.rand() * 0.35) * (beam / 2.4).sqrt();
            let d = Drop { pos: Vec3::new(p.x, wh + 0.1, p.z), vel: v * 0.6 + out + up, age: 0.0, life: 0.9 + spray.rand() * 0.8, size: s };
            spray.spawn(d);
        }
        // Heck: Schraubenwasser wirft bei Gleitfahrt eine flache Fontaene auf
        let stern = tf.translation - fwd * len * 0.5;
        let stern_rate = ((speed - 5.0).max(0.0) * 5.0 + b.throttle.abs() * 4.0 * (speed > 1.0) as i32 as f32) * (beam / 2.4);
        spray.acc[1] += stern_rate * dt;
        let sh = water_height(&ocean, &coast, stern.x, stern.z);
        while spray.acc[1] >= 1.0 {
            spray.acc[1] -= 1.0;
            let p = stern + right * (spray.rand() - 0.5) * beam * 0.5;
            let vel = v * 0.35 + Vec3::Y * (0.8 + spray.rand() * 1.5 + speed * 0.08) + right * (spray.rand() - 0.5) * 1.5;
            let d = Drop { pos: Vec3::new(p.x, sh + 0.05, p.z), vel, age: 0.0, life: 0.6 + spray.rand() * 0.7, size: 0.3 + spray.rand() * 0.3 };
            spray.spawn(d);
        }
    }

    // --- KI-Schiffe in Sichtweite: Bugwelle schaeumt und spritzt bei Fahrt
    let cam = camera.single().map(|g| g.translation()).unwrap_or(Vec3::ZERO);
    for s in ships.iter() {
        let p = s.pos();
        if (p - Vec2::new(cam.x, cam.z)).length() > 600.0 || s.speed() < 2.5 {
            continue;
        }
        let dir = Vec2::new(s.heading().sin(), -s.heading().cos());
        let bow2 = p + dir * s.length * 0.48;
        let rate = (s.speed() - 2.5).powf(1.3) * 2.0 * (s.beam / 6.0).sqrt();
        spray.acc[2] += rate * dt;
        while spray.acc[2] >= 1.0 {
            spray.acc[2] -= 1.0;
            let side = if spray.rand() < 0.5 { -1.0 } else { 1.0 };
            let perp = Vec2::new(-dir.y, dir.x) * side;
            let q = bow2 - dir * spray.rand() * s.length * 0.1 + perp * s.beam * 0.25;
            let h = water_height(&ocean, &coast, q.x, q.y);
            let out = Vec3::new(perp.x, 0.0, perp.y) * (1.0 + s.speed() * 0.2);
            let vel = Vec3::new(dir.x, 0.0, dir.y) * s.speed() * 0.6 + out + Vec3::Y * (1.0 + spray.rand() * 1.5);
            let size = (0.4 + spray.rand() * 0.5) * (s.beam / 6.0).sqrt().max(0.6);
            let d = Drop { pos: Vec3::new(q.x, h + 0.1, q.y), vel, age: 0.0, life: 1.0 + spray.rand() * 0.8, size };
            spray.spawn(d);
        }
    }

    // --- grobe See: Wind reisst Gischt von brechenden Kaemmen
    if hs >= 1.5 {
        let rate = (hs - 1.2) * 60.0;
        spray.acc[3] += rate * dt;
        while spray.acc[3] >= 1.0 {
            spray.acc[3] -= 1.0;
            let r = 15.0 + spray.rand() * 140.0;
            let a = spray.rand() * std::f32::consts::TAU;
            let q = Vec2::new(cam.x + a.cos() * r, cam.z + a.sin() * r);
            let (h, gx, gz) = ocean.height_and_gradient(q.x, q.y);
            let steep = (gx * gx + gz * gz).sqrt();
            if steep < 0.22 || h < hs * 0.15 || coast.wave_factor(q.x, q.y) < 0.8 {
                continue;
            }
            for _ in 0..3 {
                let jitter = Vec3::new(spray.rand() - 0.5, 0.0, spray.rand() - 0.5) * 1.5;
                let base = coast.water_level(q.x, q.y) + h;
                // flach ueber den Kamm geweht, steigt kaum
                let vel = wind * (0.4 + spray.rand() * 0.4) + Vec3::Y * spray.rand() * 0.8;
                let d = Drop { pos: Vec3::new(q.x, base + 0.1, q.y) + jitter, vel, age: 0.0, life: 1.2 + spray.rand(), size: 0.5 + spray.rand() * 0.8 };
                spray.spawn(d);
            }
        }
    }

    // --- bewegen: Schwerkraft, Luftwiderstand, Wind; im Wasser verschwinden
    let drops = std::mem::take(&mut spray.drops);
    let mut alive = Vec::with_capacity(drops.len());
    for mut d in drops {
        d.age += dt;
        d.vel += Vec3::new(0.0, -9.81, 0.0) * dt;
        d.vel += (wind - d.vel) * (1.2 * dt).min(1.0) * 0.5;
        d.pos += d.vel * dt;
        if d.age > d.life {
            continue;
        }
        if d.vel.y < 0.0 && d.age > 0.15 && d.pos.y < water_height(&ocean, &coast, d.pos.x, d.pos.z) {
            continue;
        }
        alive.push(d);
    }
    spray.drops = alive;

    // --- Mesh: zur Kamera gedrehte Quadrate, Deckkraft nimmt mit dem Alter ab, Wolke waechst
    let Some(handle) = spray.mesh.clone() else {
        return;
    };
    let Some(mesh) = meshes.get_mut(&handle) else {
        return;
    };
    let cam_tf = camera.single().ok();
    let (cr, cu) = cam_tf.map(|g| (g.right().as_vec3(), g.up().as_vec3())).unwrap_or((Vec3::X, Vec3::Y));
    let n = spray.drops.len().max(1);
    let mut pos = Vec::with_capacity(n * 4);
    let mut nrm = Vec::with_capacity(n * 4);
    let mut uv = Vec::with_capacity(n * 4);
    let mut col = Vec::with_capacity(n * 4);
    let mut idx = Vec::with_capacity(n * 6);
    for (i, d) in spray.drops.iter().enumerate() {
        let t = d.age / d.life;
        let s = d.size * (1.0 + t * 1.8);
        // direkt vor der Kamera ausblenden (sonst grosse Scheiben im Bild)
        let near = cam_tf.map(|g| crate::ocean::smoothstep(3.0, 14.0, g.translation().distance(d.pos))).unwrap_or(1.0);
        let a = (1.0 - t).powf(1.3) * (t * 12.0).min(1.0) * 0.85 * near;
        let r = cr * s;
        let u = cu * s;
        let to_cam = cam_tf.map(|g| (g.translation() - d.pos).normalize_or(Vec3::Y)).unwrap_or(Vec3::Y);
        let base = (i * 4) as u32;
        for (k, (ox, oy)) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().enumerate() {
            pos.push((d.pos + r * *ox + u * *oy).to_array());
            nrm.push(to_cam.to_array());
            uv.push([(k == 1 || k == 2) as i32 as f32, (k < 2) as i32 as f32]);
            col.push([1.0, 1.0, 1.0, a]);
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    if spray.drops.is_empty() {
        pos = vec![[0.0; 3]; 4];
        nrm = vec![[0.0, 1.0, 0.0]; 4];
        uv = vec![[0.0; 2]; 4];
        col = vec![[0.0; 4]; 4];
        idx = vec![0, 1, 2];
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U32(idx));
}
