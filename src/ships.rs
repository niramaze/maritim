//! Schiffstypen nach echten Vorbildern (Abmessungen typischer Schiffe dieser Art,
//! keine Reederei-Logos oder Markennamen) und ihre prozeduralen 3D-Modelle.
//!
//! Koordinaten im Modell: x = Steuerbord, y = oben (0 = Wasserlinie), -z = Bug.

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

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
}

pub fn ship_types() -> Vec<ShipType> {
    let c = Color::srgb;
    vec![
        ShipType { role: Role::Lotse, type_name: "Lotsenversetzboot", length: 20.0, beam: 5.6, freeboard: 1.6, draft: 1.6, cruise_kn: 20.0, hull: c(0.08, 0.08, 0.1), upper: c(0.95, 0.95, 0.95) },
        ShipType { role: Role::Schlepper, type_name: "Hafenschlepper (ASD)", length: 32.0, beam: 12.0, freeboard: 2.2, draft: 5.0, cruise_kn: 11.0, hull: c(0.12, 0.12, 0.14), upper: c(0.85, 0.15, 0.1) },
        ShipType { role: Role::Seenotretter, type_name: "Seenotrettungskreuzer 28 m", length: 28.0, beam: 6.5, freeboard: 2.0, draft: 1.8, cruise_kn: 18.0, hull: c(0.95, 0.95, 0.95), upper: c(0.92, 0.3, 0.05) },
        ShipType { role: Role::Zoll, type_name: "Zollboot", length: 25.0, beam: 6.0, freeboard: 1.8, draft: 1.7, cruise_kn: 18.0, hull: c(0.1, 0.18, 0.35), upper: c(0.92, 0.92, 0.9) },
        ShipType { role: Role::Feuerloeschboot, type_name: "Feuerloeschboot", length: 26.0, beam: 7.0, freeboard: 1.8, draft: 1.8, cruise_kn: 12.0, hull: c(0.78, 0.08, 0.06), upper: c(0.95, 0.95, 0.95) },
        ShipType { role: Role::Containerschiff, type_name: "Containerfeeder", length: 140.0, beam: 22.0, freeboard: 6.0, draft: 8.0, cruise_kn: 14.0, hull: c(0.1, 0.15, 0.3), upper: c(0.95, 0.95, 0.93) },
        ShipType { role: Role::Tanker, type_name: "Produktentanker", length: 180.0, beam: 32.0, freeboard: 5.0, draft: 10.0, cruise_kn: 13.0, hull: c(0.55, 0.08, 0.06), upper: c(0.95, 0.95, 0.93) },
        ShipType { role: Role::Faehre, type_name: "RoPax-Faehre", length: 190.0, beam: 30.0, freeboard: 9.0, draft: 6.5, cruise_kn: 17.0, hull: c(0.08, 0.2, 0.45), upper: c(0.97, 0.97, 0.97) },
        ShipType { role: Role::Faehre, type_name: "Fördefähre", length: 38.0, beam: 9.0, freeboard: 2.2, draft: 2.3, cruise_kn: 11.0, hull: c(0.1, 0.3, 0.55), upper: c(0.97, 0.97, 0.97) },
        ShipType { role: Role::Binnenschiff, type_name: "Binnenschiff (Europaschiff)", length: 85.0, beam: 9.5, freeboard: 1.2, draft: 2.5, cruise_kn: 8.0, hull: c(0.12, 0.12, 0.12), upper: c(0.9, 0.88, 0.8) },
        ShipType { role: Role::Segelboot, type_name: "Segelyacht", length: 11.0, beam: 3.6, freeboard: 1.0, draft: 1.9, cruise_kn: 6.0, hull: c(0.96, 0.96, 0.96), upper: c(0.85, 0.85, 0.85) },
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
            attach_model(&mut commands, &mut meshes, &mut materials, model, &t, 1);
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

/// Verdraengerrumpf aus Spanten. Fuellig mittschiffs, spitz am Bug, Spiegelheck.
fn hull_mesh(length: f32, beam: f32, freeboard: f32, draft: f32, fine: f32) -> Mesh {
    const STATIONS: usize = 16;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    for s in 0..=STATIONS {
        let t = s as f32 / STATIONS as f32; // 0 = Heck, 1 = Bug
        let z = length * 0.5 - t * length;
        // Bug ab (1 - fine) spitz zulaufen, Heck leicht eingezogen
        let bow = ((t - (1.0 - fine)) / fine).max(0.0);
        let stern = ((0.08 - t) / 0.08).max(0.0);
        let hw = beam * 0.5 * (1.0 - bow * bow).max(0.02) * (1.0 - 0.15 * stern);
        let deck = freeboard + freeboard * 0.25 * bow * bow;
        let keel = -draft + draft * 0.6 * bow * bow + draft * 0.4 * stern;
        let bilge = keel * 0.75;
        positions.push([-hw, deck, z]);
        positions.push([-hw, bilge * 0.4, z]);
        positions.push([-hw * 0.7, bilge, z]);
        positions.push([0.0, keel, z]);
        positions.push([hw * 0.7, bilge, z]);
        positions.push([hw, bilge * 0.4, z]);
        positions.push([hw, deck, z]);
    }
    let ring = 7u32;
    let mut idx: Vec<u32> = Vec::new();
    for s in 0..STATIONS as u32 {
        let a0 = s * ring;
        let b0 = (s + 1) * ring;
        for j in 0..ring - 1 {
            idx.extend_from_slice(&[a0 + j, b0 + j, a0 + j + 1, a0 + j + 1, b0 + j, b0 + j + 1]);
        }
        idx.extend_from_slice(&[a0, a0 + ring - 1, b0, b0, a0 + ring - 1, b0 + ring - 1]);
    }
    for j in 1..ring - 1 {
        idx.extend_from_slice(&[0, j, j + 1]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_indices(Indices::U32(idx))
        .with_duplicated_vertices()
        .with_computed_flat_normals()
}

/// Teile eines Modells: (Mesh, Farbe, Lage)
type Parts = Vec<(Mesh, Color, Transform)>;

fn cuboid(parts: &mut Parts, size: Vec3, at: Vec3, colour: Color) {
    parts.push((Cuboid::new(size.x, size.y, size.z).into(), colour, Transform::from_translation(at)));
}

fn cylinder(parts: &mut Parts, r: f32, h: f32, at: Vec3, colour: Color) {
    parts.push((Cylinder::new(r, h).into(), colour, Transform::from_translation(at)));
}

/// Aufbauten je Schiffsart
fn superstructure(t: &ShipType, seed: u32) -> Parts {
    let mut p: Parts = Vec::new();
    let (l, b, f) = (t.length, t.beam, t.freeboard);
    let grey = Color::srgb(0.35, 0.36, 0.38);
    let dark = Color::srgb(0.1, 0.1, 0.12);
    let window = Color::srgb(0.08, 0.12, 0.16);
    match t.role {
        Role::Containerschiff => {
            // Deckshaus achtern, Containerstapel davor (je Bucht ein Block)
            cuboid(&mut p, Vec3::new(b * 0.8, 14.0, 10.0), Vec3::new(0.0, f + 7.0, l * 0.36), t.upper);
            cuboid(&mut p, Vec3::new(b * 0.82, 1.6, 2.0), Vec3::new(0.0, f + 12.5, l * 0.36 - 5.2), window);
            cylinder(&mut p, 1.4, 6.0, Vec3::new(0.0, f + 16.0, l * 0.43), dark);
            let colours = [
                Color::srgb(0.75, 0.2, 0.15),
                Color::srgb(0.15, 0.35, 0.6),
                Color::srgb(0.2, 0.5, 0.25),
                Color::srgb(0.85, 0.6, 0.15),
                Color::srgb(0.55, 0.55, 0.55),
                Color::srgb(0.6, 0.3, 0.5),
            ];
            let bays = ((l * 0.55) / 13.0) as i32;
            for i in 0..bays {
                let z = l * 0.28 - 13.0 * i as f32 - 6.0;
                let tiers = 2 + ((seed as i32 + i * 7) % 3);
                let h = 2.6 * tiers as f32;
                let c = colours[((seed as usize) + i as usize * 5) % colours.len()];
                cuboid(&mut p, Vec3::new(b * 0.9, h, 12.2), Vec3::new(0.0, f + h * 0.5, z), c);
            }
        }
        Role::Tanker => {
            cuboid(&mut p, Vec3::new(b * 0.75, 13.0, 12.0), Vec3::new(0.0, f + 6.5, l * 0.38), t.upper);
            cuboid(&mut p, Vec3::new(b * 0.77, 1.6, 2.0), Vec3::new(0.0, f + 11.5, l * 0.38 - 6.2), window);
            cylinder(&mut p, 1.8, 7.0, Vec3::new(0.0, f + 16.0, l * 0.45), dark);
            // Rohrleitungen und Laufsteg auf dem Deck
            cuboid(&mut p, Vec3::new(1.2, 1.2, l * 0.7), Vec3::new(0.0, f + 1.0, -l * 0.02), grey);
            cuboid(&mut p, Vec3::new(b * 0.6, 2.5, 3.0), Vec3::new(0.0, f + 1.5, 0.0), grey);
        }
        Role::Faehre => {
            // hohe Aufbauten ueber fast die ganze Laenge; Hoehen mit der Schiffsgroesse skaliert
            // (190-m-RoPax = 1.0, 38-m-Foerdefaehre ~ 0.35)
            let s = (l / 190.0).clamp(0.3, 1.0);
            cuboid(&mut p, Vec3::new(b * 0.92, 16.0 * s, l * 0.7), Vec3::new(0.0, f + 8.0 * s, l * 0.02), t.upper);
            cuboid(&mut p, Vec3::new(b * 0.93, 2.0 * s, l * 0.68), Vec3::new(0.0, f + 6.0 * s, l * 0.02), window);
            cuboid(&mut p, Vec3::new(b * 0.93, 2.0 * s, l * 0.68), Vec3::new(0.0, f + 11.0 * s, l * 0.02), window);
            cuboid(&mut p, Vec3::new(b * 0.7, 5.0 * s, 14.0 * s), Vec3::new(0.0, f + 18.5 * s, -l * 0.25), t.upper);
            cylinder(&mut p, 2.5 * s, 8.0 * s, Vec3::new(0.0, f + 20.0 * s, l * 0.2), t.hull);
        }
        Role::Binnenschiff => {
            // Laderaum mit Lukendeckeln, Steuerhaus achtern
            cuboid(&mut p, Vec3::new(b * 0.85, 1.4, l * 0.7), Vec3::new(0.0, f + 0.7, -l * 0.06), grey);
            cuboid(&mut p, Vec3::new(b * 0.7, 3.0, 8.0), Vec3::new(0.0, f + 1.5, l * 0.4), t.upper);
            cuboid(&mut p, Vec3::new(4.0, 2.4, 3.5), Vec3::new(0.0, f + 4.2, l * 0.42), t.upper);
            cuboid(&mut p, Vec3::new(4.1, 0.9, 3.6), Vec3::new(0.0, f + 4.8, l * 0.42), window);
        }
        Role::Segelboot => {
            cuboid(&mut p, Vec3::new(b * 0.5, 0.6, l * 0.35), Vec3::new(0.0, f + 0.3, 0.3), t.upper);
            cylinder(&mut p, 0.09, l * 1.4, Vec3::new(0.0, f + l * 0.7, -0.8), Color::srgb(0.8, 0.8, 0.82));
            // Grosssegel als duenne Platte
            cuboid(
                &mut p,
                Vec3::new(0.03, l * 1.1, l * 0.32),
                Vec3::new(0.0, f + l * 0.65, 0.2 + l * 0.16 - 0.8),
                Color::srgb(0.97, 0.96, 0.93),
            );
        }
        // kleine Arbeitsboote: Steuerhaus vorn/mittig, Mast, Rollenmerkmal
        _ => {
            let house_z = match t.role {
                Role::Schlepper => -l * 0.12,
                _ => -l * 0.05,
            };
            cuboid(&mut p, Vec3::new(b * 0.62, 2.6, l * 0.3), Vec3::new(0.0, f + 1.3, house_z), t.upper);
            cuboid(&mut p, Vec3::new(b * 0.64, 0.9, l * 0.31), Vec3::new(0.0, f + 2.0, house_z), window);
            cuboid(&mut p, Vec3::new(b * 0.45, 1.8, l * 0.14), Vec3::new(0.0, f + 3.5, house_z), t.upper);
            cylinder(&mut p, 0.12, 5.0, Vec3::new(0.0, f + 6.5, house_z + 1.0), Color::srgb(0.85, 0.85, 0.85));
            match t.role {
                Role::Feuerloeschboot => {
                    // Wasserwerfer auf Tuermchen
                    cylinder(&mut p, 0.5, 3.0, Vec3::new(0.0, f + 5.0, -l * 0.3), t.hull);
                    cuboid(&mut p, Vec3::new(0.4, 0.4, 2.4), Vec3::new(0.0, f + 6.7, -l * 0.3 - 1.0), dark);
                }
                Role::Schlepper => {
                    // Fender rundum (schwarz) und Schleppwinde achtern
                    cuboid(&mut p, Vec3::new(b + 0.6, 1.0, l * 0.9), Vec3::new(0.0, f - 0.4, 0.0), dark);
                    cuboid(&mut p, Vec3::new(3.0, 1.8, 2.5), Vec3::new(0.0, f + 0.9, l * 0.25), grey);
                }
                Role::Seenotretter => {
                    // Tochterboot-Wanne am Heck, orange Aufbauten
                    cuboid(&mut p, Vec3::new(b * 0.55, 1.2, l * 0.25), Vec3::new(0.0, f + 0.6, l * 0.32), grey);
                }
                Role::Lotse => {
                    // umlaufende Handlaeufe
                    cuboid(&mut p, Vec3::new(b * 0.9, 0.1, l * 0.8), Vec3::new(0.0, f + 1.0, 0.0), Color::srgb(0.9, 0.9, 0.9));
                }
                _ => {}
            }
        }
    }
    p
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
    parent: Entity,
    t: &ShipType,
    seed: u32,
) {
    let fine = match t.role {
        Role::Binnenschiff => 0.12,
        Role::Tanker => 0.2,
        Role::Containerschiff | Role::Faehre => 0.3,
        _ => 0.45,
    };
    let hull = meshes.add(hull_mesh(t.length, t.beam, t.freeboard, t.draft, fine));
    let hull_mat = materials.add(StandardMaterial {
        base_color: t.hull,
        perceptual_roughness: 0.5,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let mut children = vec![commands.spawn((Mesh3d(hull), MeshMaterial3d(hull_mat))).id()];
    for (mesh, colour, tf) in superstructure(t, seed) {
        let m = materials.add(StandardMaterial {
            base_color: colour,
            perceptual_roughness: 0.6,
            ..default()
        });
        children.push(commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m), tf)).id());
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
