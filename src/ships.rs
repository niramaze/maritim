//! Schiffstypen nach echten Vorbildern (Abmessungen typischer Schiffe dieser Art,
//! keine Reederei-Logos oder Markennamen) und ihre prozeduralen 3D-Modelle.
//!
//! Koordinaten im Modell: x = Steuerbord, y = oben (0 = Wasserlinie), -z = Bug.

use bevy::prelude::*;

use crate::daynight::NavLight;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Lotse,
    Schlepper,
    Seenotretter,
    Zoll,
    Feuerloeschboot,
    Containerschiff,
    Tanker,
    Faehre,
    Binnenschiff,
    Segelboot,
    /// Seitenrad-Dampfer (Schweizer Seen, Elbe)
    Raddampfer,
    /// Motorschiff fuer Kursfahrten auf Seen und Fluessen
    Kursschiff,
    Motoryacht,
    Fischkutter,
}

#[derive(Clone)]
pub struct ShipType {
    pub role: Role,
    /// Typbezeichnung fuer Anzeige/AIS
    pub type_name: &'static str,
    pub length: f32,
    pub beam: f32,
    /// Freibord: Deckshoehe ueber der Wasserlinie
    pub freeboard: f32,
    pub draft: f32,
    /// Reisegeschwindigkeit (kn)
    pub cruise_kn: f32,
    pub hull: Color,
    pub upper: Color,
    /// Plan-id (assets/plaene): Rumpf und Physik daraus; nur mit neuer Physik gesetzt
    pub plan: Option<&'static str>,
}

/// Plan zum Schiffstyp. Lotse, Seenotretter, Feuerloeschboot, Segelyacht und Motoryacht fehlen bewusst:
/// ihre Plaene sind deutlich anders gross, darueber entscheidet Nico.
fn plan_id(t: &ShipType) -> Option<&'static str> {
    Some(match t.role {
        Role::Schlepper => "schlepper_asd_32",
        Role::Containerschiff => "feeder_140",
        Role::Tanker => "produktentanker_183",
        Role::Faehre if t.length > 100.0 => "ropax_186",
        Role::Faehre => "foerdefaehre_38",
        Role::Raddampfer => "raddampfer_59",
        Role::Kursschiff => "kursschiff_see_56",
        Role::Zoll => "zollkreuzer_28",
        Role::Fischkutter => "fischkutter_20",
        Role::Binnenschiff => "europaschiff_85",
        _ => return None,
    })
}

pub fn ship_types() -> Vec<ShipType> {
    static MASSE: std::sync::OnceLock<Vec<ShipType>> = std::sync::OnceLock::new();
    MASSE
        .get_or_init(|| {
            let mut v = base_types();
            if crate::planphysik::plan_on() {
                for t in &mut v {
                    let Some(id) = plan_id(t) else { continue };
                    let Some(s) = crate::planphysik::schiff_aus_plan(id) else { continue };
                    t.length = s.l as f32;
                    t.beam = s.b as f32;
                    t.draft = s.t0 as f32;
                    t.freeboard = (s.d - s.t0) as f32;
                    t.plan = Some(id);
                }
            }
            v
        })
        .clone()
}

fn base_types() -> Vec<ShipType> {
    let c = Color::srgb;
    vec![
        ShipType { role: Role::Lotse, type_name: "Lotsenversetzboot", length: 20.0, beam: 5.6, freeboard: 1.6, draft: 1.6, cruise_kn: 20.0, hull: c(0.08, 0.08, 0.1), upper: c(0.95, 0.95, 0.95), plan: None },
        ShipType { role: Role::Schlepper, type_name: "Hafenschlepper (ASD)", length: 32.0, beam: 12.0, freeboard: 2.2, draft: 5.0, cruise_kn: 11.0, hull: c(0.12, 0.12, 0.14), upper: c(0.85, 0.15, 0.1), plan: None },
        ShipType { role: Role::Seenotretter, type_name: "Seenotrettungskreuzer 28 m", length: 28.0, beam: 6.5, freeboard: 2.0, draft: 1.8, cruise_kn: 18.0, hull: c(0.95, 0.95, 0.95), upper: c(0.92, 0.3, 0.05), plan: None },
        ShipType { role: Role::Zoll, type_name: "Zollboot", length: 25.0, beam: 6.0, freeboard: 1.8, draft: 1.7, cruise_kn: 18.0, hull: c(0.1, 0.18, 0.35), upper: c(0.92, 0.92, 0.9), plan: None },
        ShipType { role: Role::Feuerloeschboot, type_name: "Feuerloeschboot", length: 26.0, beam: 7.0, freeboard: 1.8, draft: 1.8, cruise_kn: 12.0, hull: c(0.78, 0.08, 0.06), upper: c(0.95, 0.95, 0.95), plan: None },
        ShipType { role: Role::Containerschiff, type_name: "Containerfeeder", length: 140.0, beam: 22.0, freeboard: 6.0, draft: 8.0, cruise_kn: 14.0, hull: c(0.1, 0.15, 0.3), upper: c(0.95, 0.95, 0.93), plan: None },
        ShipType { role: Role::Tanker, type_name: "Produktentanker", length: 180.0, beam: 32.0, freeboard: 5.0, draft: 10.0, cruise_kn: 13.0, hull: c(0.55, 0.08, 0.06), upper: c(0.95, 0.95, 0.93), plan: None },
        ShipType { role: Role::Faehre, type_name: "RoPax-Faehre", length: 190.0, beam: 30.0, freeboard: 9.0, draft: 6.5, cruise_kn: 17.0, hull: c(0.08, 0.2, 0.45), upper: c(0.97, 0.97, 0.97), plan: None },
        ShipType { role: Role::Faehre, type_name: "Fördefähre", length: 38.0, beam: 9.0, freeboard: 2.2, draft: 2.3, cruise_kn: 11.0, hull: c(0.1, 0.3, 0.55), upper: c(0.97, 0.97, 0.97), plan: None },
        ShipType { role: Role::Binnenschiff, type_name: "Binnenschiff (Europaschiff)", length: 85.0, beam: 9.5, freeboard: 1.2, draft: 2.5, cruise_kn: 8.0, hull: c(0.12, 0.12, 0.12), upper: c(0.9, 0.88, 0.8), plan: None },
        ShipType { role: Role::Raddampfer, type_name: "Raddampfer", length: 62.0, beam: 8.6, freeboard: 1.4, draft: 1.5, cruise_kn: 9.0, hull: c(0.96, 0.96, 0.95), upper: c(0.96, 0.96, 0.95), plan: None },
        ShipType { role: Role::Kursschiff, type_name: "Kursschiff (Motorschiff)", length: 55.0, beam: 10.0, freeboard: 1.6, draft: 1.6, cruise_kn: 11.0, hull: c(0.12, 0.2, 0.42), upper: c(0.97, 0.97, 0.97), plan: None },
        ShipType { role: Role::Motoryacht, type_name: "Motoryacht", length: 16.0, beam: 4.6, freeboard: 1.6, draft: 1.2, cruise_kn: 20.0, hull: c(0.95, 0.95, 0.96), upper: c(0.95, 0.95, 0.96), plan: None },
        ShipType { role: Role::Fischkutter, type_name: "Fischkutter", length: 20.0, beam: 6.2, freeboard: 1.3, draft: 2.6, cruise_kn: 9.0, hull: c(0.12, 0.28, 0.55), upper: c(0.92, 0.92, 0.9), plan: None },
        ShipType { role: Role::Segelboot, type_name: "Segelyacht", length: 11.0, beam: 3.6, freeboard: 1.0, draft: 1.9, cruise_kn: 6.0, hull: c(0.96, 0.96, 0.96), upper: c(0.85, 0.85, 0.85), plan: None },
    ]
}

impl ShipType {
    /// Augenpunkt am Steuerstand / auf der Bruecke (Schiffskoordinaten)
    pub fn bridge_eye(&self) -> Vec3 {
        let (l, f) = (self.length, self.freeboard);
        match self.role {
            Role::Containerschiff | Role::Tanker => Vec3::new(0.0, f + 12.6, l * 0.36 - 5.4),
            Role::Faehre => {
                let s = (l / 190.0).clamp(0.3, 1.0);
                Vec3::new(0.0, f + 19.5 * s, -l * 0.25 - 6.0 * s)
            }
            Role::Binnenschiff => Vec3::new(0.0, f + 5.2, l * 0.42 - 1.2),
            Role::Segelboot => Vec3::new(0.0, f + 1.6, l * 0.3),
            Role::Schlepper => Vec3::new(0.0, f + 2.4, -l * 0.12 - l * 0.12),
            _ => Vec3::new(0.0, f + 2.4, -l * 0.05 - l * 0.12),
        }
    }
}

/// Das vom Spieler gefahrene Schiff (None = Motorboot)
#[derive(Resource, Default)]
pub struct PlayerShip {
    pub current: Option<ShipType>,
    index: Option<usize>,
    /// Wechsel auf ein bestimmtes Schiff anfordern (z. B. beim Laden): Some(None) = Motorboot
    pub request: Option<Option<usize>>,
}

impl PlayerShip {
    pub fn index(&self) -> Option<usize> {
        self.index
    }
}

#[derive(Component)]
pub struct PlayerShipModel;

/// B: naechster Schiffstyp (nur fast im Stillstand). Physik, Modell, Kamera werden angepasst.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn switch_ship(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut player: ResMut<PlayerShip>,
    mut missions: ResMut<crate::missions::Missions>,
    mut boat: Query<(Entity, &mut crate::boat::Boat, &mut Transform)>,
    mut motor: Query<&mut Visibility, With<crate::boat::MotorboatModel>>,
    old: Query<Entity, With<PlayerShipModel>>,
    mut cam: Query<&mut crate::camera::ChaseCam>,
) {
    let types = ship_types();
    let requested = player.request.take();
    if requested.is_none() && !keys.just_pressed(KeyCode::KeyB) {
        return;
    }
    let now = time.elapsed_secs();
    let Ok((boat_e, mut b, mut tf)) = boat.single_mut() else {
        return;
    };
    if requested.is_none() && b.velocity.length() > 1.0 {
        missions.message = Some(("Schiffswechsel nur im Stillstand (erst anhalten)".into(), now + 4.0));
        return;
    }
    let next = match requested {
        Some(r) => r.filter(|&i| i < types.len()),
        None => match player.index {
            None => Some(0),
            Some(i) if i + 1 < types.len() => Some(i + 1),
            Some(_) => None,
        },
    };
    for e in &old {
        commands.entity(e).despawn();
    }
    let (name, length) = match next {
        Some(i) => {
            let t = types[i].clone();
            *b = crate::boat::Boat::from_type(&t);
            let model = commands.spawn((Transform::default(), Visibility::default(), PlayerShipModel)).id();
            commands.entity(boat_e).add_child(model);
            attach_model(&mut commands, &mut meshes, &mut materials, &mut images, model, &t, 1);
            let out = (t.type_name, t.length);
            player.current = Some(t);
            out
        }
        None => {
            *b = crate::boat::Boat::new_motorboat();
            player.current = None;
            ("Motorboot", 6.5)
        }
    };
    player.index = next;
    // auf die Ruhe-Wasserlinie setzen, Lage aufrichten, Kurs behalten
    let f = tf.forward();
    let heading = f.x.atan2(-f.z);
    tf.translation.y = b.rest_height();
    tf.rotation = Quat::from_rotation_y(-heading);
    for mut v in &mut motor {
        v.set_if_neq(if next.is_some() { Visibility::Hidden } else { Visibility::Inherited });
    }
    for mut c in &mut cam {
        c.distance = (15.0 * length / 6.5).clamp(15.0, 600.0);
    }
    missions.message = Some((format!("Schiff: {name} ({length:.0} m)  -  B wechselt weiter"), now + 6.0));
}

/// Positionslaternen nach KVR: Topplicht weiss, Seitenlichter rot/gruen, Hecklicht weiss.
fn nav_lights(t: &ShipType) -> Vec<(Vec3, Color)> {
    let (l, b, f) = (t.length, t.beam, t.freeboard);
    let mast = (l * 0.12).clamp(4.0, 22.0);
    vec![
        (Vec3::new(0.0, f + mast, -l * 0.25), Color::srgb(1.0, 0.97, 0.9)),
        (Vec3::new(-b * 0.5, f + 1.5, -l * 0.15), Color::srgb(1.0, 0.05, 0.03)),
        (Vec3::new(b * 0.5, f + 1.5, -l * 0.15), Color::srgb(0.05, 1.0, 0.2)),
        (Vec3::new(0.0, f + 1.0, l * 0.5), Color::srgb(1.0, 0.97, 0.9)),
    ]
}

/// Modell als Kindobjekte an `parent` haengen.
pub fn attach_model(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    parent: Entity,
    t: &ShipType,
    seed: u32,
) {
    // genaues Modell (shipmodels.rs): Rumpf, Deck, Reling, Aufbauten mit Fenstern, Metallteile
    let parts = crate::shipmodels::build(t, seed);
    let mut children = Vec::new();
    let bands = images.add(parts.hull_bands);
    let tex = crate::shipmodels::ship_tex(images);
    let paint_uv = bevy::math::Affine2::from_scale(Vec2::splat(0.25)); // Lack-Kachel 4 m
    let mats = [
        (parts.hull, StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(bands),
            normal_map_texture: Some(tex.hull_normal.clone()),
            perceptual_roughness: 0.42,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        (parts.paint, StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(tex.paint_color.clone()),
            normal_map_texture: Some(tex.paint_normal.clone()),
            uv_transform: paint_uv,
            perceptual_roughness: 0.5,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        (parts.windows, StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(tex.window_day.clone()),
            emissive_texture: Some(tex.window_glow.clone()),
            metallic_roughness_texture: Some(tex.window_mr.clone()),
            metallic: 1.0,
            perceptual_roughness: 1.0,
            emissive: LinearRgba::BLACK,
            ..default()
        }),
        (parts.metal, StandardMaterial { base_color: Color::WHITE, metallic: 0.7, perceptual_roughness: 0.3, ..default() }),
        (parts.cargo, StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(tex.box_color.clone()),
            normal_map_texture: Some(tex.box_normal.clone()),
            uv_transform: bevy::math::Affine2::from_scale(Vec2::new(1.0 / 12.2, 1.0 / 2.6)),
            perceptual_roughness: 0.62,
            ..default()
        }),
    ];
    for (k, (builder, mat)) in mats.into_iter().enumerate() {
        if builder.is_empty() {
            continue;
        }
        let handle = materials.add(mat);
        let mut mesh = builder.mesh();
        if k < 2 || k == 4 {
            crate::textures::fast_tangents(&mut mesh);
        }
        let mut e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(handle.clone())));
        if k == 2 {
            e.insert(crate::shipmodels::LitWindows(handle));
        }
        children.push(e.id());
    }
    let lamp = meshes.add(Sphere::new((t.length * 0.006).clamp(0.08, 0.5)));
    for (pos, colour) in nav_lights(t) {
        let m = materials.add(StandardMaterial {
            base_color: Color::BLACK,
            emissive: colour.to_linear() * 30.0,
            ..default()
        });
        children.push(
            commands
                .spawn((
                    Mesh3d(lamp.clone()),
                    MeshMaterial3d(m),
                    Transform::from_translation(pos),
                    Visibility::Hidden,
                    NavLight,
                ))
                .id(),
        );
    }
    commands.entity(parent).add_children(&children);
}
