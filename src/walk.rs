//! Zu Fuss: am Ufer oder Steg aussteigen (G), ueber Land, Stege, Molen und Kais laufen, wieder einsteigen.
//! Dazu die Stege/Molen/Kais selbst als 3D-Baender aus den OSM-Linien (coast.rs: Walkway).
//!
//! Steuerung zu Fuss: W/S vor/zurueck, A/D seitwaerts, Shift rennen, Maus ziehen = umsehen,
//! G = einsteigen (Boot hoechstens 15 m entfernt). Wasser ist nicht begehbar.

use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;

use crate::boat::Boat;
use crate::camera::ChaseCam;
use crate::coast::Coast;

/// Augenhoehe ueber dem Boden (m)
const EYE: f32 = 1.7;
const WALK_SPEED: f32 = 1.5;
const RUN_SPEED: f32 = 4.5;
/// So weit darf der Ausstiegsort vom Boot entfernt sein (m)
const REACH: f32 = 15.0;
/// Hoechste Stufe, die man in einem Schritt nimmt (Steg <-> Ufer, Bordstein)
// 3 m: vom Steg (1 m ueber Wasser) aufs Ufer, das im 30-m-Gelaende oft hoeher liegt (FEHLER.md Nr. 39)
const STEP_UP: f32 = 3.0;

#[derive(Resource, Default)]
pub struct Walk {
    pub active: bool,
    pos: Vec3,
    yaw: f32,
    pitch: f32,
}

#[derive(Component)]
struct WalkHint;

pub struct WalkPlugin;

impl Plugin for WalkPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Walk>()
            .add_systems(Startup, (spawn_walkways, spawn_hint))
            .add_systems(
                Update,
                (toggle_walk, walk_move, walk_camera, update_hint)
                    .chain()
                    .after(crate::camera::camera_follow),
            );
    }
}

/// Plankentextur 1 x 1 m: 6 Planken quer zur Laufrichtung, dunkle Fugen, leichte Maserung.
fn plank_texture() -> Image {
    use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    const N: u32 = 64;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let fy = y as f32 / N as f32 * 6.0;
            let plank = fy.floor() as u32;
            let gap = fy.fract() < 0.08;
            let grain = ((x as f32 * 0.7 + plank as f32 * 13.0).sin() * 0.5 + 0.5) * 18.0;
            let shade = [0.0, 10.0, -8.0, 5.0, -12.0, 3.0][plank as usize % 6];
            let v = |c: f32| (c + grain + shade).clamp(0.0, 255.0) as u8;
            let px = if gap { [40, 32, 26, 255] } else { [v(150.0), v(118.0), v(84.0), 255] };
            data.extend_from_slice(&px);
        }
    }
    let mut img = Image::new(
        Extent3d { width: N, height: N, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    crate::coast::add_mipmaps(&mut img);
    img
}

/// Stege (Holz mit Planken und Pfaehlen), Molen/Buhnen (Stein) und Kais (Beton) als 3D-Baender.
fn spawn_walkways(
    mut commands: Commands,
    coast: Res<Coast>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    use crate::shipmodels::Builder;
    let mut wood = Builder::default();
    let mut stone = Builder::default();
    let post = Color::srgb(0.25, 0.2, 0.15);
    let side_wood = Color::srgb(0.42, 0.33, 0.24);
    for w in &coast.walkways {
        let d = w.b - w.a;
        let len = d.length();
        if len < 0.05 {
            continue;
        }
        let dir = d / len;
        let side = Vec2::new(-dir.y, dir.x) * w.half;
        let a = w.a - dir * w.half * 0.5;
        let b = w.b + dir * w.half * 0.5;
        let top = w.deck;
        let v = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        let (al, ar, bl, br) = (a + side, a - side, b + side, b - side);
        if w.kind == "bridge" {
            // Bruecke: Betondeck 1 m dick, Gelaender, Pfeiler ueber Wasser alle ~35 m
            let concrete = Color::srgb(0.66, 0.65, 0.62);
            let rail = Color::srgb(0.35, 0.37, 0.4);
            let top = w.deck;
            stone.quad_pub([v(ar, top), v(al, top), v(bl, top), v(br, top)], Color::srgb(0.3, 0.3, 0.32));
            stone.quad_pub([v(al, top - 1.0), v(bl, top - 1.0), v(bl, top), v(al, top)], concrete);
            stone.quad_pub([v(br, top - 1.0), v(ar, top - 1.0), v(ar, top), v(br, top)], concrete);
            stone.quad_pub([v(bl, top - 1.0), v(al, top - 1.0), v(ar, top - 1.0), v(br, top - 1.0)], concrete);
            for s in [-1.0f32, 1.0] {
                let (p0, p1) = (w.a + side * s * 0.95, w.b + side * s * 0.95);
                stone.rod(Vec3::new(p0.x, top + 1.1, p0.y), Vec3::new(p1.x, top + 1.1, p1.y), 0.05, rail);
                let n = (len / 2.0).ceil() as usize;
                for k in 0..=n {
                    let q = p0 + (p1 - p0) * (k as f32 / n.max(1) as f32);
                    stone.rod(Vec3::new(q.x, top, q.y), Vec3::new(q.x, top + 1.1, q.y), 0.03, rail);
                }
            }
            let n = (len / 35.0).floor() as usize;
            for k in 1..=n.max(if len > 20.0 { 1 } else { 0 }) {
                let q = w.a + d * (k as f32 / (n.max(1) + 1) as f32);
                if coast.signed_distance(q.x, q.y) < 0.0 && top > 2.0 {
                    stone.cuboid(Vec3::new(q.x, (top - 1.0 - 6.0) * 0.5, q.y), Vec3::new(2.0, top - 1.0 + 6.0, 2.0), concrete);
                }
            }
            continue;
        }
        let is_wood = w.kind == "pier";
        let (bld, top_c, side_c, bottom) = if is_wood {
            (&mut wood, Color::WHITE, side_wood, top - 0.35)
        } else {
            let c = if w.kind == "quay" { Color::srgb(0.62, 0.61, 0.58) } else { Color::srgb(0.52, 0.51, 0.49) };
            (&mut stone, c, c, -2.5)
        };
        // Oberseite (Holz: UV quer = Plankenrichtung), Seiten, Stirnflaechen
        bld.quad_pub([v(ar, top), v(al, top), v(bl, top), v(br, top)], top_c);
        let sc = side_c;
        bld.quad_pub([v(al, bottom), v(bl, bottom), v(bl, top), v(al, top)], sc);
        bld.quad_pub([v(br, bottom), v(ar, bottom), v(ar, top), v(br, top)], sc);
        bld.quad_pub([v(bl, bottom), v(br, bottom), v(br, top), v(bl, top)], sc);
        bld.quad_pub([v(ar, bottom), v(al, bottom), v(al, top), v(ar, top)], sc);
        if is_wood {
            // Pfaehle alle 2,5 m an beiden Seiten, bis unter Wasser
            let n = (len / 2.5).ceil() as usize;
            for k in 0..=n {
                let p = w.a + dir * (len * k as f32 / n.max(1) as f32);
                for s in [-1.0f32, 1.0] {
                    let q = p + side * s * 0.92;
                    wood.rod(Vec3::new(q.x, -2.5, q.y), Vec3::new(q.x, top + 0.05, q.y), 0.12, post);
                }
            }
        }
    }
    let n = coast.walkways.len();
    if !wood.is_empty() {
        commands.spawn((
            Mesh3d(meshes.add(wood.mesh())),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: Some(images.add(plank_texture())),
                perceptual_roughness: 0.9,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
        ));
    }
    if !stone.is_empty() {
        commands.spawn((
            Mesh3d(meshes.add(stone.mesh())),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.95,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
        ));
    }
    println!("Stege/Molen in 3D: {n} Stuecke");
}

fn spawn_hint(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont { font_size: 15.0, ..default() },
        TextColor(Color::srgb(1.0, 0.95, 0.8)),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(12.0),
            left: Val::Px(12.0),
            padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
            display: Display::None,
            ..default()
        },
        WalkHint,
    ));
}

/// Naechster begehbarer Punkt um das Boot (Ringe nach aussen).
fn exit_point(coast: &Coast, boat: Vec2) -> Option<(Vec2, f32)> {
    let mut r = 2.0;
    while r <= REACH {
        let n = (r * 4.0) as i32 + 8;
        let mut best: Option<(Vec2, f32)> = None;
        for k in 0..n {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            let p = boat + Vec2::new(a.cos(), a.sin()) * r;
            if let Some(h) = coast.walk_height(p.x, p.y) {
                if best.is_none() {
                    best = Some((p, h));
                }
            }
        }
        if best.is_some() {
            return best;
        }
        r += 0.75;
    }
    None
}

fn toggle_walk(
    keys: Res<ButtonInput<KeyCode>>,
    coast: Res<Coast>,
    mut walk: ResMut<Walk>,
    boat: Query<(&Transform, &Boat)>,
    mut toast: Query<(&mut Text, &mut Node, &mut crate::savegame::Toast)>,
    time: Res<Time>,
) {
    if !keys.just_pressed(KeyCode::KeyG) {
        return;
    }
    let Ok((tf, b)) = boat.single() else {
        return;
    };
    let bp = Vec2::new(tf.translation.x, tf.translation.z);
    let msg = if walk.active {
        if Vec2::new(walk.pos.x, walk.pos.z).distance(bp) <= REACH {
            walk.active = false;
            "Eingestiegen".to_string()
        } else {
            format!("Zu weit vom Boot ({:.0} m) – höchstens {REACH:.0} m", Vec2::new(walk.pos.x, walk.pos.z).distance(bp))
        }
    } else if b.velocity.length() > 1.5 {
        "Erst anhalten, dann aussteigen".to_string()
    } else {
        match exit_point(&coast, bp) {
            Some((p, h)) => {
                let f = tf.forward();
                walk.yaw = f.x.atan2(-f.z);
                walk.pitch = 0.0;
                walk.pos = Vec3::new(p.x, h + EYE, p.y);
                walk.active = true;
                "Ausgestiegen – zu Fuß unterwegs".to_string()
            }
            None => format!("Kein Ufer oder Steg in {REACH:.0} m – näher heranfahren"),
        }
    };
    crate::savegame::show_toast(&mut toast, time.elapsed_secs(), msg);
}

fn walk_move(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut motion: EventReader<MouseMotion>,
    coast: Res<Coast>,
    houses: Option<Res<crate::buildings::Footprints>>,
    mut walk: ResMut<Walk>,
) {
    let delta: Vec2 = motion.read().map(|e| e.delta).sum();
    if !walk.active {
        return;
    }
    if mouse.pressed(MouseButton::Left) || mouse.pressed(MouseButton::Right) {
        walk.yaw += delta.x * 0.004;
        walk.pitch = (walk.pitch - delta.y * 0.004).clamp(-1.4, 1.4);
    }
    let fwd = Vec2::new(walk.yaw.sin(), -walk.yaw.cos());
    let right = Vec2::new(-fwd.y, fwd.x);
    let mut mv = Vec2::ZERO;
    if keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
        mv += fwd;
    }
    if keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) {
        mv -= fwd;
    }
    if keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
        mv += right;
    }
    if keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
        mv -= right;
    }
    let cur_ground = walk.pos.y - EYE;
    // Fehlersuche: MARITIM_WALK_DEBUG=1 zeigt Position und Hoehen voraus
    if std::env::var("MARITIM_WALK_DEBUG").is_ok() && (time.elapsed_secs() * 2.0).fract() < time.delta_secs() * 2.0 {
        let ahead: Vec<String> = [1, 3, 6, 10, 20, 40, 80]
            .iter()
            .map(|&k| {
                let p = Vec2::new(walk.pos.x, walk.pos.z) + Vec2::new(walk.yaw.sin(), -walk.yaw.cos()) * k as f32;
                format!(
                    "{k}m:{:?}/sd{:.1}/r{:.1}",
                    coast.walk_height(p.x, p.y),
                    coast.signed_distance(p.x, p.y),
                    coast.rendered_height(p.x, p.y)
                )
            })
            .collect();
        println!("walk pos {:.1} {:.1} {:.1} mv {:?} | {}", walk.pos.x, walk.pos.y, walk.pos.z, mv, ahead.join(" "));
    }
    if mv != Vec2::ZERO {
        let speed = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) { RUN_SPEED } else { WALK_SPEED };
        let step = mv.normalize() * speed * time.delta_secs();
        // erst ganz, sonst an der Kante entlang (x bzw. z einzeln)
        for s in [step, Vec2::new(step.x, 0.0), Vec2::new(0.0, step.y)] {
            let p = Vec2::new(walk.pos.x, walk.pos.z) + s;
            // Hauswaende: 0,6 m Abstand halten (Kamera sonst in der Wand)
            let ahead = p + s.normalize_or_zero() * 0.6;
            if houses.as_ref().is_some_and(|h| h.inside(ahead.x, ahead.y)) {
                continue;
            }
            if let Some(h) = coast.walk_height(p.x, p.y) {
                if h - cur_ground <= STEP_UP {
                    walk.pos.x = p.x;
                    walk.pos.z = p.y;
                    break;
                }
            }
        }
    }
    // Boden folgen (sanft, damit Stufen nicht ruckeln)
    if let Some(h) = coast.walk_height(walk.pos.x, walk.pos.z) {
        let target = h + EYE;
        let k = (time.delta_secs() * 12.0).min(1.0);
        walk.pos.y += (target - walk.pos.y) * k;
    }
}

fn walk_camera(walk: Res<Walk>, mut cam: Query<&mut Transform, With<ChaseCam>>) {
    if !walk.active {
        return;
    }
    if let Ok(mut tf) = cam.single_mut() {
        tf.translation = walk.pos;
        tf.rotation = Quat::from_rotation_y(-walk.yaw) * Quat::from_rotation_x(walk.pitch);
    }
}

fn update_hint(walk: Res<Walk>, mut hint: Query<&mut Node, With<WalkHint>>, mut text: Query<&mut Text, With<WalkHint>>) {
    if let Ok(mut n) = hint.single_mut() {
        let d = if walk.active { Display::Flex } else { Display::None };
        if n.display != d {
            n.display = d;
        }
    }
    if walk.is_changed() && walk.active {
        if let Ok(mut t) = text.single_mut() {
            t.0 = "Zu Fuß: W/S/A/D laufen · Shift rennen · Maus ziehen umsehen · G einsteigen (am Boot)".into();
        }
    }
}
