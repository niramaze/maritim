//! Zu Fuss: am Ufer oder Steg aussteigen (G), ueber Land, Stege, Molen und Kais laufen, wieder einsteigen.
//! Dazu die Stege/Molen/Kais selbst als 3D-Baender aus den OSM-Linien (coast.rs: Walkway).
//!
//! Steuerung zu Fuss: W/S vor/zurueck, A/D seitwaerts, Shift rennen, Maus ziehen = umsehen,
//! G = einsteigen (Boot hoechstens 15 m entfernt). Wasser ist nicht begehbar.

use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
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

/// Stege, Molen, Buhnen und Kais als Baender (Quader von unter Wasser bis zur Oberkante).
fn spawn_walkways(
    mut commands: Commands,
    coast: Res<Coast>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut nrm: Vec<[f32; 3]> = Vec::new();
    let mut col: Vec<[f32; 4]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut quad = |p: [Vec3; 4], n: Vec3, c: [f32; 4], pos: &mut Vec<[f32; 3]>, nrm: &mut Vec<[f32; 3]>, col: &mut Vec<[f32; 4]>| {
        let b = pos.len() as u32;
        for v in p {
            pos.push(v.to_array());
            nrm.push(n.to_array());
            col.push(c);
        }
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    };
    for w in &coast.walkways {
        let d = w.b - w.a;
        let len = d.length();
        if len < 0.05 {
            continue;
        }
        let dir = d / len;
        let side = Vec2::new(-dir.y, dir.x) * w.half;
        // Stuecke etwas verlaengern, damit Knicke geschlossen sind
        let a = w.a - dir * w.half * 0.5;
        let b = w.b + dir * w.half * 0.5;
        let c = Color::srgb(
            match w.kind {
                "pier" => 0.46,
                "quay" => 0.62,
                _ => 0.55,
            },
            match w.kind {
                "pier" => 0.36,
                "quay" => 0.61,
                _ => 0.54,
            },
            match w.kind {
                "pier" => 0.26,
                "quay" => 0.58,
                _ => 0.52,
            },
        )
        .to_linear()
        .to_f32_array();
        let top = w.deck;
        let bottom = -2.5;
        let v = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        let (al, ar, bl, br) = (a + side, a - side, b + side, b - side);
        // Oberseite (Gegen-Uhrzeigersinn von oben gesehen)
        quad([v(ar, top), v(al, top), v(bl, top), v(br, top)], Vec3::Y, c, &mut pos, &mut nrm, &mut col);
        let dark = [c[0] * 0.7, c[1] * 0.7, c[2] * 0.7, 1.0];
        let s3 = Vec3::new(side.x, 0.0, side.y).normalize_or_zero();
        quad([v(al, bottom), v(bl, bottom), v(bl, top), v(al, top)], s3, dark, &mut pos, &mut nrm, &mut col);
        quad([v(br, bottom), v(ar, bottom), v(ar, top), v(br, top)], -s3, dark, &mut pos, &mut nrm, &mut col);
        let d3 = Vec3::new(dir.x, 0.0, dir.y);
        quad([v(bl, bottom), v(br, bottom), v(br, top), v(bl, top)], d3, dark, &mut pos, &mut nrm, &mut col);
        quad([v(ar, bottom), v(al, bottom), v(al, top), v(ar, top)], -d3, dark, &mut pos, &mut nrm, &mut col);
    }
    if idx.is_empty() {
        return;
    }
    let n = coast.walkways.len();
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx));
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.9,
            cull_mode: None,
            ..default()
        })),
        Transform::default(),
    ));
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
