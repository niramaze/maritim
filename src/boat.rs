//! Schiffsphysik fuer ein kleines Motorboot (~6.5 m, 2.2 t, Aussenborder).
//!
//! Eigenes Starrkoerpermodell mit 6 Freiheitsgraden:
//! - Auftrieb: Messpunkte am Rumpfboden, je Punkt Archimedes (rho * g * A * Tiefe)
//! - Daempfung: relativ zur Vertikalbewegung der Welle
//! - Widerstand: getrennt laengs / quer (Kiel-Effekt)
//! - Antrieb: Schub am Heck, nur wenn der Propeller im Wasser ist
//! - Ruder: Querkraft am Heck abhaengig von Fahrt + Propellerstrahl
//!
//! Koerper-Koordinaten (Bevy-Konvention): x = Steuerbord, y = oben, -z = Bug.

use bevy::prelude::*;

use crate::coast::{water_height, water_vertical_velocity, Coast};
use crate::daynight::NavLight;
use crate::ocean::{Ocean, G};

const RHO: f32 = 1025.0; // Dichte Meerwasser kg/m^3
const MAX_DEPTH: f32 = 1.4; // ab hier gilt ein Messpunkt als voll eingetaucht
const VERT_DAMPING: f32 = 1800.0; // N*s/m pro m^2
const DRAG_LONG: f32 = 40.0; // quadratischer Laengswiderstand
const DRAG_LAT: f32 = 900.0; // quadratischer Querwiderstand
const DRAG_LINEAR: f32 = 120.0;
const RUDDER_GAIN: f32 = 25.0;
const PROP_POINT: Vec3 = Vec3::new(0.0, -0.55, 3.3);
const SUBSTEP: f32 = 1.0 / 240.0;
// Grundberuehrung (Meeresgrund / Strand) je Rumpfpunkt
const GROUND_STIFFNESS: f32 = 300_000.0; // N/m
const GROUND_DAMPING: f32 = 20_000.0; // N*s/m
const GROUND_FRICTION: f32 = 4_000.0; // N*s/m (horizontal)

#[derive(Component)]
pub struct Boat {
    pub mass: f32,
    /// Traegheitsmoment je Koerperachse (x: Stampfen, y: Gieren, z: Rollen)
    pub inertia: Vec3,
    /// Geschwindigkeit in Weltkoordinaten (m/s)
    pub velocity: Vec3,
    /// Drehgeschwindigkeit in Koerperkoordinaten (rad/s)
    pub ang_vel: Vec3,
    /// Gashebel -1 (voll zurueck) .. 1 (voll voraus)
    pub throttle: f32,
    /// Ruder -1 (Backbord) .. 1 (Steuerbord)
    pub rudder: f32,
    pub max_thrust: f32,
    hull_points: Vec<Vec3>,
    point_area: f32,
    // Groessenabhaengige Beiwerte (Motorboot = die bisherigen Konstanten)
    max_depth: f32,
    drag_long: f32,
    drag_lat: f32,
    drag_linear: f32,
    rudder_gain: f32,
    prop_point: Vec3,
    ground_k: f32,
    ground_c: f32,
    ground_f: f32,
    /// Giergedaempfung relativ zum Motorboot (grosse Schiffe: traeger, laengere Zeitkonstante)
    yaw_damp: f32,
    /// Umrisspunkte an der Wasserlinie fuer Kollisionen mit Molen/Dalben/Tonnen
    outline: Vec<Vec3>,
    /// Bugstrahlruder: Querschub (N), 0 = keins; Eingabe -1 (Bb) .. 1 (Stb)
    pub bow_thrust: f32,
    pub bow: f32,
    bow_point: Vec3,
    /// Laenge und Breite an der Wasserlinie (fuer die Bootsmaske im Wasser-Shader)
    pub size: Vec2,
    /// neue Schiffsphysik (planphysik.rs), wenn eingeschaltet und ein Plan vorliegt
    pub plan: Option<Box<crate::planphysik::PlanBoot>>,
}

/// Rumpfumriss an der Wasserlinie: 9 Stationen je Seite, Bug zugespitzt, plus Bug- und Heckmitte.
fn outline_points(length: f32, beam: f32) -> Vec<Vec3> {
    let mut pts = Vec::new();
    for i in 0..=8 {
        let t = i as f32 / 8.0; // 0 = Heck, 1 = Bug
        let z = length * 0.5 - t * length;
        let bow = ((t - 0.55) / 0.45).max(0.0);
        let hw = beam * 0.5 * (1.0 - bow * bow).max(0.0);
        pts.push(Vec3::new(-hw, 0.2, z));
        pts.push(Vec3::new(hw, 0.2, z));
    }
    pts.push(Vec3::new(0.0, 0.2, -length * 0.5));
    pts.push(Vec3::new(0.0, 0.2, length * 0.5));
    pts
}

/// Komponente des Motorboot-Modells (wird bei anderem Schiff ausgeblendet)
#[derive(Component)]
pub struct MotorboatModel;

impl Boat {
    fn motorboat() -> Self {
        let (length, beam, height) = (6.5, 2.4, 0.9);
        let mass = 2200.0;
        // Zusatzmasse des mitbewegten Wassers grob mit Faktor 1.4
        let inertia = Vec3::new(
            mass / 12.0 * (length * length + height * height),
            mass / 12.0 * (length * length + beam * beam),
            mass / 12.0 * (beam * beam + height * height),
        ) * 1.4;

        let mut hull_points = Vec::new();
        for i in 0..6 {
            let t = i as f32 / 5.0; // 0 = Heck, 1 = Bug
            let z = 3.0 - t * 5.8;
            let bow = ((t - 0.6) / 0.4).max(0.0);
            let taper = 1.0 - bow * bow * 0.75;
            let y = -0.45 + bow * bow * 0.3; // Bug steigt an
            for x in [-0.95, 0.0, 0.95] {
                hull_points.push(Vec3::new(x * taper, y, z));
            }
        }
        let point_area = length * beam * 0.85 / hull_points.len() as f32;

        Self {
            mass,
            inertia,
            velocity: Vec3::ZERO,
            ang_vel: Vec3::ZERO,
            throttle: 0.0,
            rudder: 0.0,
            max_thrust: 7_000.0, // ~ 150 PS Aussenborder
            hull_points,
            point_area,
            max_depth: MAX_DEPTH,
            drag_long: DRAG_LONG,
            drag_lat: DRAG_LAT,
            drag_linear: DRAG_LINEAR,
            rudder_gain: RUDDER_GAIN,
            prop_point: PROP_POINT,
            ground_k: GROUND_STIFFNESS,
            ground_c: GROUND_DAMPING,
            ground_f: GROUND_FRICTION,
            yaw_damp: 1.0,
            outline: outline_points(length, beam),
            size: Vec2::new(length, beam),
            plan: None,
            bow_thrust: 0.0, // Aussenborder-Boot: kein Bugstrahlruder
            bow: 0.0,
            bow_point: Vec3::new(0.0, -0.3, -2.8),
        }
    }

    /// Physik fuer einen Schiffstyp, aus Laenge, Breite, Tiefgang hochgerechnet
    /// (Bezug: Motorboot 6.5 x 2.4 m). Herleitung siehe FEHLER.md / PLAN_HEUTE.md.
    pub fn from_type(t: &crate::ships::ShipType) -> Self {
        use crate::ships::Role;
        let (l, b, d) = (t.length, t.beam, t.draft);
        let cb = match t.role {
            Role::Tanker | Role::Binnenschiff => 0.8,
            Role::Containerschiff => 0.65,
            Role::Faehre => 0.6,
            Role::Schlepper => 0.55,
            Role::Segelboot => 0.3,
            _ => 0.45,
        };
        let mass = RHO * l * b * d * cb;
        let inertia = Vec3::new(
            mass / 12.0 * (l * l + d * d),
            mass / 12.0 * (l * l + b * b),
            mass / 12.0 * (b * b + d * d),
        ) * 1.4;
        // Rumpfboden in Verdraengungstiefe (Segelyacht: Kiel zaehlt nicht zum Auftrieb)
        let body = d * (cb / 0.85 + 0.05).min(0.9);
        let mut hull_points = Vec::new();
        for i in 0..6 {
            let t6 = i as f32 / 5.0; // 0 = Heck, 1 = Bug
            let z = l * 0.46 - t6 * l * 0.9;
            let bow = ((t6 - 0.6) / 0.4).max(0.0);
            let taper = 1.0 - bow * bow * 0.6;
            let y = -body + bow * bow * body * 0.3;
            for x in [-0.4, 0.0, 0.4] {
                hull_points.push(Vec3::new(x * b * taper, y, z));
            }
        }
        let point_area = l * b * 0.85 / hull_points.len() as f32;
        let area = (l * b) / (6.5 * 2.4);
        let mass_ratio = mass / 2200.0;
        let v_top = t.cruise_kn * 0.514 * 1.15;
        let drag_long = DRAG_LONG * area;
        let drag_linear = DRAG_LINEAR * area;
        Self {
            mass,
            inertia,
            velocity: Vec3::ZERO,
            ang_vel: Vec3::ZERO,
            throttle: 0.0,
            rudder: 0.0,
            max_thrust: drag_long * v_top * v_top + drag_linear * v_top,
            hull_points,
            point_area,
            max_depth: 1.6 * d + 0.5,
            drag_long,
            drag_lat: DRAG_LAT * area,
            drag_linear,
            rudder_gain: RUDDER_GAIN * area * (l / 6.5).sqrt(),
            prop_point: Vec3::new(0.0, -d * 0.7, l * 0.48),
            ground_k: GROUND_STIFFNESS * mass_ratio,
            ground_c: GROUND_DAMPING * mass_ratio,
            ground_f: GROUND_FRICTION * mass_ratio,
            yaw_damp: (6.5 / l).min(1.0),
            outline: outline_points(l, b),
            size: Vec2::new(l, b),
            plan: t.plan.and_then(|id| crate::planphysik::PlanBoot::neu(id, 0.0)),
            // Bugstrahlruder ~20 % des Hauptschubs (Segelyacht: keins)
            bow_thrust: if t.role == Role::Segelboot {
                0.0
            } else {
                0.2 * (drag_long * v_top * v_top + drag_linear * v_top)
            },
            bow: 0.0,
            bow_point: Vec3::new(0.0, -d * 0.5, -l * 0.42),
        }
    }

    fn step(&mut self, tf: &mut Transform, ocean: &Ocean, coast: &Coast, dt: f32) {
        // Tief im Gelaende (z. B. versetzt): ruhig auf den Boden heben statt riesiger Federkraefte,
        // die das Boot aufstellen (FEHLER.md Nr. 40)
        let centre_ground = coast.hard_height(tf.translation.x, tf.translation.z);
        if tf.translation.y < centre_ground - 1.0 {
            tf.translation.y = centre_ground + 0.3;
            self.velocity = Vec3::ZERO;
            self.ang_vel = Vec3::ZERO;
            let f = tf.forward();
            tf.rotation = Quat::from_rotation_y(-f.x.atan2(-f.z));
        }
        let rot = tf.rotation;
        let pos = tf.translation;
        let ang_world = rot * self.ang_vel;

        let mut force = Vec3::new(0.0, -self.mass * G, 0.0);
        let mut torque = Vec3::ZERO;
        let mut wet = 0usize;

        for p in &self.hull_points {
            let r = rot * *p;
            let wp = pos + r;
            let point_vel = self.velocity + ang_world.cross(r);

            // Grundberuehrung: Feder nach oben + Reibung
            // Meeresgrund oder Stein/Wrack, je nachdem was hoeher ist
            let ground = coast.hard_height(wp.x, wp.z);
            if wp.y < ground {
                // Eindringtiefe begrenzen: an Steilufern sonst Kraefte, die das Boot aufstellen
                let pen = (ground - wp.y).min(0.6);
                let up = (self.ground_k * pen - self.ground_c * point_vel.y).max(0.0);
                let friction = -Vec3::new(point_vel.x, 0.0, point_vel.z) * self.ground_f;
                let f = Vec3::Y * up + friction;
                force += f;
                torque += r.cross(f);
            }

            // Auftrieb + vertikale Daempfung
            let depth = (water_height(ocean, coast, wp.x, wp.z) - wp.y).clamp(0.0, self.max_depth);
            if depth <= 0.0 {
                continue;
            }
            wet += 1;
            let buoyancy = RHO * G * self.point_area * depth;
            let rel_vy = point_vel.y - water_vertical_velocity(ocean, coast, wp.x, wp.z);
            let damping = -VERT_DAMPING * self.point_area * rel_vy;
            let f = Vec3::Y * (buoyancy + damping);
            force += f;
            torque += r.cross(f);
        }
        let wet = wet as f32 / self.hull_points.len() as f32;

        // Kollision mit Molen, Stegen, Dalben, Tonnen: waagerecht nach aussen druecken
        for p in &self.outline {
            let r = rot * *p;
            let wp = pos + r;
            if let Some((n, pen)) = coast.obstacle_push(Vec2::new(wp.x, wp.z)) {
                let pv = self.velocity + ang_world.cross(r);
                let n3 = Vec3::new(n.x, 0.0, n.y);
                let vn = pv.dot(n3);
                let push = (4.0 * self.ground_k * pen - self.ground_c * vn).max(0.0);
                let tangential = Vec3::new(pv.x, 0.0, pv.z) - n3 * vn;
                let f = n3 * push - tangential * self.ground_f * 0.5;
                force += f;
                torque += r.cross(f);
            }
        }

        // Hydrodynamischer Widerstand (im Koerpersystem)
        // Widerstand gegen das Wasser: im Fluss bewegt sich das Wasser selbst (coast.current)
        let cur = coast.current(pos.x, pos.z);
        let v_body = rot.inverse() * (self.velocity - Vec3::new(cur.x, 0.0, cur.y));
        let drag_body = Vec3::new(
            -self.drag_lat * v_body.x * v_body.x.abs(),
            0.0,
            -self.drag_long * v_body.z * v_body.z.abs(),
        ) - Vec3::new(v_body.x, 0.0, v_body.z) * self.drag_linear;
        force += rot * (drag_body * wet);

        // Antrieb + Ruder am Propeller
        let prop_r = rot * self.prop_point;
        let prop_w = pos + prop_r;
        let prop_in_water = water_height(ocean, coast, prop_w.x, prop_w.z) > prop_w.y
            && coast.ground_height(prop_w.x, prop_w.z) < prop_w.y;
        if prop_in_water {
            let thrust = if self.throttle >= 0.0 {
                self.throttle * self.max_thrust
            } else {
                self.throttle * self.max_thrust * 0.4
            };
            let f = rot * Vec3::new(0.0, 0.0, -thrust);
            force += f;
            torque += prop_r.cross(f);

            let v_fwd = -v_body.z;
            let flow = v_fwd * v_fwd.abs() * self.rudder_gain + thrust * 0.15;
            let side = rot * Vec3::new(-self.rudder * flow, 0.0, 0.0);
            force += side;
            torque += prop_r.cross(side);
        }

        // Bugstrahlruder: Querschub am Bug, wirkt vor allem bei wenig Fahrt (ab ~3 kn schwach)
        if self.bow != 0.0 && self.bow_thrust > 0.0 {
            let eff = (1.0 - v_body.z.abs() / 3.0).clamp(0.15, 1.0);
            let r = rot * self.bow_point;
            let f = rot * Vec3::new(self.bow * self.bow_thrust * eff, 0.0, 0.0);
            force += f;
            torque += r.cross(f);
        }

        // Drehdaempfung (Gieren staerker bei Fahrt)
        let mut torque_body = rot.inverse() * torque;
        let v_fwd_abs = v_body.z.abs();
        // Grunddaempfung beim Gieren ebenfalls mit der Groesse skaliert (sonst dreht ein
        // grosses Schiff im Stillstand selbst mit Bugstrahlruder kaum, FEHLER.md Nr. 29)
        let damp = Vec3::new(1.0, (1.5 + 0.25 * v_fwd_abs) * self.yaw_damp, 1.0) * wet
            + Vec3::new(0.05, 0.05 * self.yaw_damp, 0.05);
        torque_body -= self.ang_vel * damp * self.inertia;

        // Integration (semi-implizit)
        self.velocity += force / self.mass * dt;
        self.ang_vel += torque_body / self.inertia * dt;
        tf.translation += self.velocity * dt;
        let dq = Quat::from_scaled_axis(rot * self.ang_vel * dt);
        tf.rotation = (dq * rot).normalize();
    }

    pub fn reset(&mut self, tf: &mut Transform) {
        self.velocity = Vec3::ZERO;
        self.ang_vel = Vec3::ZERO;
        self.throttle = 0.0;
        self.rudder = 0.0;
        *tf = Transform::from_xyz(0.0, self.rest_height(), 0.0);
    }

    /// Hoehe des Koerperursprungs im Gleichgewicht (ruhiges Wasser): verhindert,
    /// dass ein grosses Schiff beim Einsetzen hochgeschleudert wird oder absackt.
    pub fn rest_height(&self) -> f32 {
        // Rumpf aus dem Plan: Modellursprung liegt auf der Wasserlinie
        if self.plan.is_some() && self.size.x > 7.0 {
            return 0.0;
        }
        let n = self.hull_points.len().max(1) as f32;
        let total_area = self.point_area * n;
        let depth = (self.mass / (RHO * total_area)).min(self.max_depth);
        let mean_y = self.hull_points.iter().map(|p| p.y).sum::<f32>() / n;
        -depth - mean_y
    }

    /// Hoehe des Modellursprungs ueber der Wasserlinie beim alten Motorboot-Modell
    pub fn new_motorboat_alt_offset() -> f32 {
        Self::motorboat().rest_height()
    }

    pub fn new_motorboat() -> Self {
        let mut b = Self::motorboat();
        // motorboot_65: in 0.2.0 gekentert (FEHLER.md Nr. 54), in 0.3.0 behoben (nachgeprueft);
        // MARITIM_MOTORBOOT_ALT=1 nimmt das alte Modell
        if crate::planphysik::plan_on() && !std::env::var("MARITIM_MOTORBOOT_ALT").is_ok() {
            b.plan = crate::planphysik::PlanBoot::neu("motorboot_65", b.rest_height());
        }
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_schiffe_schwimmen_und_drehen() {
        for t in crate::ships::ship_types() {
            let b = Boat::from_type(&t);
            // Gleichgewichtstiefe muss unter der maximalen Auftriebstiefe liegen (sonst sinkt es)
            let n = b.hull_points.len() as f32;
            let depth = b.mass / (RHO * b.point_area * n);
            assert!(depth < b.max_depth, "{} sinkt: {depth} >= {}", t.type_name, b.max_depth);
            // Wasserlinie des Modells (y = 0) liegt nahe der Ruhelage (+- 40 % Tiefgang)
            let rest = b.rest_height();
            assert!(rest.abs() < t.draft * 0.4, "{}: Ruhelage {rest}", t.type_name);
            assert!(b.max_thrust > 0.0 && b.rudder_gain > 0.0);
        }
        // Motorboot unveraendert
        let m = Boat::motorboat();
        assert_eq!(m.max_thrust, 7_000.0);
        assert_eq!(m.yaw_damp, 1.0);
    }
}

pub fn spawn_boat(
    coast: Res<Coast>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let white = materials.add(StandardMaterial {
        // Farbe kommt aus den Vertex-Farben (Rumpf, Ausstattung)
        base_color: Color::WHITE,
        // GFK-Gelcoat glaenzt (spiegelt den Himmel ueber die Umgebungskarte)
        perceptual_roughness: 0.22,
        reflectance: 0.55,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let chrome = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        metallic: 0.8,
        perceptual_roughness: 0.25,
        ..default()
    });
    let glass = materials.add(StandardMaterial {
        // fast klar, damit man aus dem Steuerstand gut hindurchsieht
        base_color: Color::srgba(0.75, 0.85, 0.9, 0.12),
        perceptual_roughness: 0.05,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });

    commands
        .spawn((
            // auf den oertlichen Wasserspiegel (Fluss mit Gefaelle: weicht vom Bezug ab)
            Transform::from_xyz(0.0, coast.water_level(0.0, 0.0) + 0.3, 0.0),
            Visibility::default(),
            Boat::new_motorboat(),
        ))
        .with_children(|root| {
            root.spawn((Transform::default(), Visibility::default(), MotorboatModel))
                .with_children(|b| {
            b.spawn((Mesh3d(meshes.add(hull_mesh())), MeshMaterial3d(white.clone())));
            // Ausstattung (shipmodels.rs): Scheuerleiste, Konsole, Scheibe, Sitze, Reling, Aussenborder
            let (paint, metal, glass_parts) = crate::shipmodels::motorboat_details();
            b.spawn((Mesh3d(meshes.add(paint.mesh())), MeshMaterial3d(white.clone())));
            b.spawn((Mesh3d(meshes.add(metal.mesh())), MeshMaterial3d(chrome.clone())));
            b.spawn((Mesh3d(meshes.add(glass_parts.mesh())), MeshMaterial3d(glass.clone())));

            // Lichterfuehrung Maschinenfahrzeug < 12 m (KVR Regel 23 d):
            // Seitenlichter rot (Backbord) / gruen (Steuerbord) + weisses Rundumlicht
            let glow = |c: Color| StandardMaterial {
                base_color: Color::BLACK,
                emissive: c.to_linear() * 25.0,
                ..default()
            };
            let lamp = meshes.add(Sphere::new(0.07));
            for (pos, colour) in [
                (Vec3::new(-0.85, 0.72, -1.4), Color::srgb(1.0, 0.05, 0.03)),
                (Vec3::new(0.85, 0.72, -1.4), Color::srgb(0.05, 1.0, 0.2)),
                (Vec3::new(0.0, 2.1, 2.95), Color::srgb(1.0, 0.97, 0.9)),
            ] {
                b.spawn((
                    Mesh3d(lamp.clone()),
                    MeshMaterial3d(materials.add(glow(colour))),
                    Transform::from_translation(pos),
                    Visibility::Hidden,
                    NavLight,
                ));
            }
            // Das Rundumlicht beleuchtet auch das eigene Deck ein wenig
            b.spawn((
                PointLight {
                    color: Color::srgb(1.0, 0.95, 0.85),
                    intensity: 4_000.0,
                    range: 12.0,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_xyz(0.0, 2.0, 2.95),
                Visibility::Hidden,
                NavLight,
            ));
                });
        });
}

/// Einfacher V-Rumpf aus Spanten (Querschnitten) vom Heck zum Bug.
fn hull_mesh() -> Mesh {
    // neue Physik: Rumpf genau aus dem Plan (gleiche Form wie Auftrieb und Widerstand)
    if crate::planphysik::plan_on() && std::env::var("MARITIM_MOTORBOOT_ALT").is_err() {
        if let Some(m) = crate::planphysik::rumpf_netz("motorboot_65", Boat::motorboat().rest_height()) {
            return m;
        }
    }
    // glatter Gleitrumpf mit Kimmkante (shipmodels.rs)
    crate::shipmodels::motorboat_hull()
}

/// W/S Gas, A/D Ruder, Leertaste Leerlauf, R Reset.
pub fn boat_input(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    walk: Option<Res<crate::walk::Walk>>,
    mut q: Query<(&mut Boat, &mut Transform)>,
) {
    let Ok((mut boat, mut tf)) = q.single_mut() else {
        return;
    };
    // zu Fuss unterwegs (walk.rs): W/A/S/D gehoeren dem Laufen
    if walk.is_some_and(|w| w.active) {
        return;
    }
    let dt = time.delta_secs();

    if keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
        boat.throttle = (boat.throttle + 0.5 * dt).min(1.0);
    }
    if keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) {
        boat.throttle = (boat.throttle - 0.5 * dt).max(-1.0);
    }
    if keys.just_pressed(KeyCode::Space) {
        boat.throttle = 0.0;
    }

    let steer = keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) as i32
        - keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) as i32;
    if steer != 0 {
        boat.rudder = (boat.rudder + steer as f32 * 1.5 * dt).clamp(-1.0, 1.0);
    } else {
        // Ruder laeuft langsam zur Mitte zurueck
        let back = 1.2 * dt;
        boat.rudder -= boat.rudder.clamp(-back, back);
    }

    // Bugstrahlruder: Q Backbord, E Steuerbord (nur solange gedrueckt)
    boat.bow = (keys.pressed(KeyCode::KeyE) as i32 - keys.pressed(KeyCode::KeyQ) as i32) as f32;

    if keys.just_pressed(KeyCode::KeyR) {
        boat.reset(&mut tf);
    }
}

pub fn boat_physics(
    time: Res<Time>,
    ocean: Res<Ocean>,
    coast: Res<Coast>,
    mut q: Query<(&mut Boat, &mut Transform)>,
) {
    let _t = crate::profil::span("bootsphysik");
    let dt = time.delta_secs().min(0.1);
    let steps = (dt / SUBSTEP).ceil().max(1.0) as u32;
    let sub = dt / steps as f32;
    for (mut boat, mut tf) in &mut q {
        let boat = &mut *boat;
        if let Some(plan) = boat.plan.as_mut() {
            let steuer = (boat.throttle, boat.rudder, boat.bow);
            let _t = crate::profil::span("neue_physik");
            let vorher = *tf;
            let (v, w) = plan.step(&mut tf, &ocean, &coast, &boat.outline, steuer, dt);
            if v.is_finite() && w.is_finite() && tf.is_finite() && (tf.translation.y - vorher.translation.y).abs() < 20.0 {
                (boat.velocity, boat.ang_vel) = (v, w);
                continue;
            }
            // ungueltiges Ergebnis: sichtbar melden, mit altem Modell weiterfahren
            error!("Neue Physik lieferte ungueltige Werte ({}), altes Fahrmodell uebernimmt", plan.schiff.name);
            *tf = vorher;
            boat.velocity = Vec3::ZERO;
            boat.ang_vel = Vec3::ZERO;
            boat.plan = None;
        }
        for _ in 0..steps {
            boat.step(&mut tf, &ocean, &coast, sub);
        }
    }
}
