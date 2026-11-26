//! Auftraege und Waehrung (Euro).
//!
//! J oeffnet das Auftragsbrett, F1..F6 nimmt einen Auftrag an, X bricht ab.
//! Ein Auftrag besteht aus Schritten: Ziel anfahren (Radius), dabei hoechstens
//! eine Geschwindigkeit fahren und eine Zeit lang dort bleiben. Ziele werden
//! automatisch auf den naechsten freien Wasserpunkt gelegt.
//! Bewertung: Zeit, Grundberuehrungen, Bezahlung.

use bevy::prelude::*;

use crate::boat::Boat;
use crate::chart::nav::ChartGizmos;
use crate::chart::to_chart;
use crate::coast::Coast;
use crate::geo;

const START_MONEY: f32 = 5_000.0;
const KN: f32 = 0.514_444;

#[derive(Resource)]
pub struct Economy {
    pub money: f32,
}

impl Default for Economy {
    fn default() -> Self {
        Self { money: START_MONEY }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Lotse,
    Schlepper,
    Zoll,
    Feuer,
    Sar,
    Faehre,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Lotse => "Lotsenversetzung",
            Kind::Schlepper => "Schlepperassistenz",
            Kind::Zoll => "Zollkontrolle",
            Kind::Feuer => "Brandbekämpfung",
            Kind::Sar => "Seenotrettung (SAR)",
            Kind::Faehre => "Fährdienst",
        }
    }
}

#[derive(Clone)]
pub struct Step {
    /// Weltposition (x, z)
    pub pos: Vec2,
    pub radius: f32,
    /// hoechstens so schnell (Knoten) - z. B. zum Anlegen
    pub max_kn: f32,
    /// so lange im Ziel bleiben (s)
    pub hold: f32,
    pub text: String,
}

#[derive(Clone)]
pub struct Mission {
    pub kind: Kind,
    pub title: String,
    pub brief: String,
    pub steps: Vec<Step>,
    pub reward: f32,
    pub time_limit: f32,
}

#[derive(Resource, Default)]
pub struct Missions {
    pub offers: Vec<Mission>,
    pub active: Option<Active>,
    pub board_open: bool,
    /// letzte Meldung (Text, Ablaufzeit)
    pub message: Option<(String, f32)>,
    rng: u32,
    /// Auftragsorte ausserhalb Kiels: OSM-Orte am Wasser (Position im Wasser, Name)
    region_places: Vec<(Vec2, String)>,
}

pub struct Active {
    pub mission: Mission,
    pub step: usize,
    pub held: f32,
    pub elapsed: f32,
    pub groundings: u32,
    on_ground: bool,
}

#[derive(Component)]
struct BoardText;
#[derive(Component)]
struct MissionText;
/// 3D-Markierung des aktuellen Ziels (Lichtsaeule)
#[derive(Component)]
struct TargetBeam;

pub struct MissionsPlugin;

impl Plugin for MissionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Economy>()
            .init_resource::<Missions>()
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (board_input, refresh_offers, run_mission, draw_targets, mission_props, update_ui)
                    .chain()
                    .after(crate::boat::boat_physics),
            );
    }
}

// ---------------------------------------------------------------------------
// Orte (ungefaehre echte Positionen; werden auf freies Wasser gezogen)
// ---------------------------------------------------------------------------

struct Place {
    name: &'static str,
    lat: f64,
    lon: f64,
}

const PLACES: [Place; 12] = [
    Place { name: "Bahnhofskai Kiel", lat: 54.3150, lon: 10.1370 },
    Place { name: "Reventlou-Brücke", lat: 54.3330, lon: 10.1490 },
    Place { name: "Schleuse Holtenau", lat: 54.3655, lon: 10.1455 },
    Place { name: "Friedrichsort", lat: 54.3880, lon: 10.1880 },
    Place { name: "Mönkeberg", lat: 54.3540, lon: 10.1790 },
    Place { name: "Laboe", lat: 54.4040, lon: 10.2240 },
    Place { name: "Schilksee", lat: 54.4250, lon: 10.1730 },
    Place { name: "Ostuferhafen", lat: 54.3500, lon: 10.1680 },
    Place { name: "Leuchtturm Kiel", lat: 54.4995, lon: 10.2735 },
    Place { name: "Strande", lat: 54.4330, lon: 10.1710 },
    Place { name: "Schwentinemündung", lat: 54.3260, lon: 10.1620 },
    Place { name: "Bulk (Leuchtturm)", lat: 54.4560, lon: 10.2000 },
];

/// Naechster Wasserpunkt mit Mindestabstand zur Kueste (Spiralsuche, endlich).
pub fn snap_to_water(coast: &Coast, p: Vec2) -> Vec2 {
    const CLEAR: f32 = -15.0;
    if coast.signed_distance(p.x, p.y) < CLEAR && coast.hard_depth(p.x, p.y) > 2.5 {
        return p;
    }
    let mut best = p;
    let mut best_d = f32::MAX;
    for ring in 1..=40 {
        let r = ring as f32 * 25.0;
        let n = 8 + ring * 4;
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let q = p + Vec2::new(a.cos(), a.sin()) * r;
            if coast.signed_distance(q.x, q.y) < CLEAR && coast.hard_depth(q.x, q.y) > 2.5 && r < best_d {
                best = q;
                best_d = r;
            }
        }
        if best_d < f32::MAX {
            break;
        }
    }
    best
}

fn place(coast: &Coast, idx: usize) -> (Vec2, &'static str) {
    let p = &PLACES[idx % PLACES.len()];
    let (x, z) = geo::latlon_to_local(p.lat, p.lon);
    (snap_to_water(coast, Vec2::new(x, z)), p.name)
}

/// Orte der Region aus der Seekarte (P-Zeilen mit Namen), auf freies Wasser gezogen;
/// nur Orte, die hoechstens 800 m vom Wasser entfernt liegen.
fn load_region_places(coast: &Coast) -> Vec<(Vec2, String)> {
    let Some(text) = crate::region::region().find("chart").and_then(|p| std::fs::read_to_string(p).ok()) else {
        return Vec::new();
    };
    let mut out: Vec<(Vec2, String)> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('|').collect();
        if f.len() < 5 || f[0] != "P" || f[4].is_empty() {
            continue;
        }
        let (Ok(lat), Ok(lon)) = (f[2].parse::<f64>(), f[3].parse::<f64>()) else {
            continue;
        };
        let (x, z) = geo::latlon_to_local(lat, lon);
        let p = Vec2::new(x, z);
        let w = snap_to_water(coast, p);
        // snap_to_water gibt ohne Fund den Originalpunkt zurueck: wirklich im Wasser? (FEHLER.md Nr. 42)
        let wet = coast.signed_distance(w.x, w.y) < -10.0 && coast.reachable(w.x, w.y);
        if wet && w.distance(p) < 800.0 && !out.iter().any(|(q, _)| q.distance(w) < 400.0) {
            out.push((w, f[4].to_string()));
        }
    }
    out
}

impl Missions {
    fn region_place(&mut self) -> (Vec2, String) {
        if self.region_places.is_empty() {
            return (Vec2::ZERO, "Startpunkt".into());
        }
        let i = self.pick(self.region_places.len());
        self.region_places[i].clone()
    }

    /// Auftraege fuer beliebige Regionen (Seen, Kuesten): Orte aus OSM.
    fn generate_generic(&mut self, coast: &Coast, kind: Kind) -> Mission {
        let step = |pos: Vec2, radius: f32, max_kn: f32, hold: f32, text: String| Step { pos, radius, max_kn, hold, text };
        match kind {
            Kind::Feuer => {
                let (p, n) = self.region_place();
                Mission {
                    kind,
                    title: "Brand an Bord".into(),
                    brief: format!("Feuer auf einem Boot bei {n}. Sofort ausrücken und löschen."),
                    steps: vec![step(p, 70.0, 4.0, 25.0, format!("Löschen bei {n}: 25 s in Wurfweite bleiben"))],
                    reward: 3_000.0,
                    time_limit: 900.0,
                }
            }
            Kind::Sar => {
                let (base, n) = self.region_place();
                let off = Vec2::new((self.rand() % 1600) as f32 - 800.0, (self.rand() % 1600) as f32 - 800.0);
                let pos = snap_to_water(coast, base + off);
                Mission {
                    kind,
                    title: "Person im Wasser".into(),
                    brief: format!("Notruf: Person im Wasser in der Nähe von {n}."),
                    steps: vec![step(pos, 10.0, 1.5, 4.0, "Person aufnehmen: ganz langsam heranfahren (max. 1,5 kn)".into())],
                    reward: 4_000.0,
                    time_limit: 1_200.0,
                }
            }
            Kind::Faehre => {
                let mut steps = Vec::new();
                let mut names: Vec<String> = Vec::new();
                for _ in 0..3 {
                    let (p, n) = self.region_place();
                    if names.last() == Some(&n) {
                        continue;
                    }
                    steps.push(step(p, 45.0, 2.0, 10.0, format!("Anleger {n}: festmachen, 10 s Fahrgastwechsel")));
                    names.push(n);
                }
                Mission {
                    kind,
                    title: "Kursschiff / Wassertaxi".into(),
                    brief: format!("Linie {}", names.join(" - ")),
                    steps,
                    reward: 1_500.0,
                    time_limit: 2_400.0,
                }
            }
            _ => {
                let (p, n) = self.region_place();
                Mission {
                    kind: Kind::Zoll,
                    title: "Kontrolle eines Bootes".into(),
                    brief: format!("Ein Boot ohne Kennzeichen wurde bei {n} gemeldet. Hinfahren und kontrollieren."),
                    steps: vec![step(p, 35.0, 3.0, 12.0, format!("Kontrolle bei {n}: 12 s langsam nebenher"))],
                    reward: 1_200.0,
                    time_limit: 1_200.0,
                }
            }
        }
    }

    fn rand(&mut self) -> u32 {
        // xorshift: reicht fuer Spielzufall
        let mut x = self.rng.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    fn pick(&mut self, n: usize) -> usize {
        (self.rand() as usize) % n
    }

    fn generate(&mut self, coast: &Coast, kind: Kind) -> Mission {
        let step = |pos: Vec2, radius: f32, max_kn: f32, hold: f32, text: String| Step {
            pos,
            radius,
            max_kn,
            hold,
            text,
        };
        match kind {
            Kind::Lotse => {
                let (station, sname) = place(coast, 3);
                let (outer, _) = place(coast, 8);
                Mission {
                    kind,
                    title: "Lotse zum einlaufenden Frachter".into(),
                    brief: format!("Lotse in {sname} abholen und am Leuchtturm Kiel versetzen."),
                    steps: vec![
                        step(station, 40.0, 3.0, 5.0, format!("Lotse in {sname} an Bord nehmen (langsam, 5 s halten)")),
                        step(outer, 60.0, 8.0, 10.0, "Längsseits am Frachter beim Leuchtturm Kiel: 10 s Kurs halten".into()),
                    ],
                    reward: 1_800.0,
                    time_limit: 1_500.0,
                }
            }
            Kind::Schlepper => {
                let (lock, _) = place(coast, 2);
                let target = if self.rand() % 2 == 0 { 7 } else { 0 };
                let (berth, bname) = place(coast, target);
                Mission {
                    kind,
                    title: "Assistenz für Containerfeeder".into(),
                    brief: format!("An der Schleuse Holtenau festmachen und das Schiff langsam nach {bname} begleiten."),
                    steps: vec![
                        step(lock, 50.0, 2.0, 8.0, "An der Schleuse Holtenau festmachen (8 s, max. 2 kn)".into()),
                        step(berth, 60.0, 5.0, 8.0, format!("Begleitung nach {bname} (max. 5 kn im Ziel)")),
                    ],
                    reward: 2_400.0,
                    time_limit: 1_800.0,
                }
            }
            Kind::Zoll => {
                let i = self.pick(PLACES.len());
                let (p, pname) = place(coast, i);
                Mission {
                    kind,
                    title: "Verdächtiges Sportboot".into(),
                    brief: format!("Ein Boot ohne AIS wurde bei {pname} gemeldet. Hinfahren und kontrollieren."),
                    steps: vec![step(p, 35.0, 3.0, 12.0, format!("Kontrolle bei {pname}: 12 s langsam nebenher"))],
                    reward: 1_200.0,
                    time_limit: 1_200.0,
                }
            }
            Kind::Feuer => {
                let i = [0usize, 1, 7, 10][self.pick(4)];
                let (p, pname) = place(coast, i);
                Mission {
                    kind,
                    title: "Brand im Hafen".into(),
                    brief: format!("Feuer an Bord eines Schiffs bei {pname}. Sofort ausrücken und löschen."),
                    steps: vec![step(p, 70.0, 4.0, 25.0, format!("Löschen bei {pname}: 25 s in Wurfweite bleiben"))],
                    reward: 3_000.0,
                    time_limit: 900.0,
                }
            }
            Kind::Sar => {
                let (base, _) = place(coast, 5);
                // Person im Wasser irgendwo in der Aussenfoerde
                let off = Vec2::new(
                    (self.rand() % 3000) as f32 - 1500.0,
                    -((self.rand() % 3000) as f32) - 500.0,
                );
                let pos = snap_to_water(coast, base + off);
                let (lat, lon) = geo::local_to_latlon(pos.x, pos.y);
                Mission {
                    kind,
                    title: "Person über Bord".into(),
                    brief: format!("MAYDAY: Person im Wasser bei {}.", geo::format_position(lat, lon)),
                    steps: vec![step(pos, 10.0, 1.5, 4.0, "Person aufnehmen: ganz langsam heranfahren (max. 1,5 kn)".into())],
                    reward: 4_000.0,
                    time_limit: 1_200.0,
                }
            }
            Kind::Faehre => {
                let route = [[0usize, 4, 5], [1, 3, 5], [0, 10, 4], [5, 3, 1]][self.pick(4)];
                let mut steps = Vec::new();
                let mut names = Vec::new();
                for i in route {
                    let (p, n) = place(coast, i);
                    names.push(n);
                    steps.push(step(p, 45.0, 2.0, 10.0, format!("Anleger {n}: festmachen, 10 s Fahrgastwechsel")));
                }
                Mission {
                    kind,
                    title: "Fördefähre".into(),
                    brief: format!("Linie {}", names.join(" - ")),
                    steps,
                    reward: 1_500.0,
                    time_limit: 2_400.0,
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Systeme
// ---------------------------------------------------------------------------

fn setup(mut commands: Commands, mut missions: ResMut<Missions>) {
    missions.rng = 0x9E37_79B9;
    let font = |s: f32| TextFont {
        font_size: s,
        ..default()
    };
    commands.spawn((
        Text::new(""),
        font(17.0),
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Percent(14.0),
            left: Val::Percent(22.0),
            width: Val::Percent(56.0),
            padding: UiRect::all(Val::Px(16.0)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.06, 0.12, 0.92)),
        GlobalZIndex(12),
        BoardText,
    ));
    commands.spawn((
        Text::new(""),
        font(16.0),
        TextColor(Color::srgb(1.0, 0.95, 0.7)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(12.0),
            left: Val::Percent(30.0),
            padding: UiRect::all(Val::Px(8.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.05, 0.1, 0.6)),
        GlobalZIndex(7),
        MissionText,
    ));
}

fn refresh_offers(coast: Res<Coast>, mut missions: ResMut<Missions>) {
    if !missions.offers.is_empty() {
        return;
    }
    // ausserhalb Kiels: Orte aus OSM, Auftraege ohne Kiel-Bezug
    if !crate::region::region().is_kiel() {
        if missions.region_places.is_empty() {
            missions.region_places = load_region_places(&coast);
            if missions.region_places.is_empty() {
                return;
            }
        }
        const GENERIC: [Kind; 4] = [Kind::Zoll, Kind::Feuer, Kind::Sar, Kind::Faehre];
        let offers: Vec<Mission> = GENERIC.iter().map(|&k| missions.generate_generic(&coast, k)).collect();
        missions.offers = offers;
        return;
    }
    const KINDS: [Kind; 6] = [Kind::Lotse, Kind::Schlepper, Kind::Zoll, Kind::Feuer, Kind::Sar, Kind::Faehre];
    let offers: Vec<Mission> = KINDS.iter().map(|&k| missions.generate(&coast, k)).collect();
    missions.offers = offers;
}

fn board_input(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut missions: ResMut<Missions>) {
    let now = time.elapsed_secs();
    if keys.just_pressed(KeyCode::KeyJ) {
        missions.board_open = !missions.board_open;
    }
    if keys.just_pressed(KeyCode::KeyX) && missions.active.is_some() {
        missions.active = None;
        missions.message = Some(("Auftrag abgebrochen".into(), now + 4.0));
    }
    if !missions.board_open {
        return;
    }
    const FKEYS: [KeyCode; 6] = [KeyCode::F1, KeyCode::F2, KeyCode::F3, KeyCode::F4, KeyCode::F6, KeyCode::F7];
    for (i, k) in FKEYS.iter().enumerate() {
        if keys.just_pressed(*k) && i < missions.offers.len() {
            let m = missions.offers.remove(i);
            missions.message = Some((format!("Angenommen: {}", m.title), now + 4.0));
            missions.active = Some(Active {
                mission: m,
                step: 0,
                held: 0.0,
                elapsed: 0.0,
                groundings: 0,
                on_ground: false,
            });
            missions.board_open = false;
            missions.offers.clear(); // neue Angebote fuer spaeter
            break;
        }
    }
}

fn run_mission(
    time: Res<Time>,
    coast: Res<Coast>,
    mut econ: ResMut<Economy>,
    mut missions: ResMut<Missions>,
    boat: Query<(&Transform, &Boat)>,
) {
    let now = time.elapsed_secs();
    let dt = time.delta_secs();
    let Ok((tf, b)) = boat.single() else {
        return;
    };
    let here = Vec2::new(tf.translation.x, tf.translation.z);
    let speed_kn = Vec2::new(b.velocity.x, b.velocity.z).length() / KN;
    let mut finished: Option<(bool, String)> = None;
    if let Some(a) = missions.active.as_mut() {
        a.elapsed += dt;
        // Grundberuehrung zaehlen (jedes Aufsetzen einmal)
        let ground = coast.hard_depth(here.x, here.y) < 0.6;
        if ground && !a.on_ground {
            a.groundings += 1;
        }
        a.on_ground = ground;

        let step = a.mission.steps[a.step].clone();
        let inside = here.distance(step.pos) < step.radius && speed_kn <= step.max_kn;
        a.held = if inside { a.held + dt } else { 0.0 };
        if a.held >= step.hold {
            a.step += 1;
            a.held = 0.0;
            if a.step >= a.mission.steps.len() {
                let late = (a.elapsed / a.mission.time_limit).max(1.0) - 1.0;
                let factor = (1.0 - 0.15 * a.groundings as f32 - late).clamp(0.2, 1.2);
                let bonus = if a.elapsed < a.mission.time_limit * 0.5 { 0.2 } else { 0.0 };
                let pay = (a.mission.reward * (factor + bonus)).round();
                econ.money += pay;
                finished = Some((
                    true,
                    format!(
                        "Auftrag erledigt: +{pay:.0} EUR  (Zeit {:.0}:{:02.0}, Grundberührungen {})",
                        (a.elapsed / 60.0).floor(),
                        a.elapsed % 60.0,
                        a.groundings
                    ),
                ));
            }
        } else if a.elapsed > a.mission.time_limit * 2.0 {
            finished = Some((false, "Auftrag gescheitert: Zeit weit überschritten".into()));
        }
    }
    if let Some((_, msg)) = finished {
        missions.active = None;
        missions.message = Some((msg, now + 8.0));
    }
}

fn draw_targets(
    mut commands: Commands,
    mut gizmos: Gizmos<ChartGizmos>,
    missions: Res<Missions>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut beam: Query<(&mut Transform, &mut Visibility), With<TargetBeam>>,
) {
    let target = missions.active.as_ref().map(|a| &a.mission.steps[a.step]);
    // Seekarte: Zielkreis + Kreuz
    if let Some(s) = target {
        let c = to_chart(s.pos.x, s.pos.y);
        let col = Color::srgb(1.0, 0.55, 0.0);
        gizmos.circle_2d(Isometry2d::from_translation(c), s.radius, col).resolution(48);
        gizmos.line_2d(c - Vec2::X * s.radius * 1.5, c + Vec2::X * s.radius * 1.5, col);
        gizmos.line_2d(c - Vec2::Y * s.radius * 1.5, c + Vec2::Y * s.radius * 1.5, col);
    }
    // 3D: halbdurchsichtige Lichtsaeule ueber dem Ziel
    match (beam.single_mut(), target) {
        (Ok((mut tf, mut vis)), Some(s)) => {
            // schlanke Saeule (r = 2.4 m): von weitem sichtbar, aus der Naehe nicht stoerend
            tf.translation = Vec3::new(s.pos.x, 30.0, s.pos.y);
            tf.scale = Vec3::new(0.6, 1.0, 0.6);
            vis.set_if_neq(Visibility::Inherited);
        }
        (Ok((_, mut vis)), None) => {
            vis.set_if_neq(Visibility::Hidden);
        }
        (Err(_), _) => {
            commands.spawn((
                Mesh3d(meshes.add(Cylinder::new(4.0, 60.0))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: Color::srgba(1.0, 0.6, 0.1, 0.25),
                    emissive: LinearRgba::rgb(2.0, 1.0, 0.2),
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    ..default()
                })),
                Transform::from_xyz(0.0, -1000.0, 0.0),
                Visibility::Hidden,
                TargetBeam,
            ));
        }
    }
}

// ---------------------------------------------------------------------------
// Sichtbare Auftragsobjekte: Person im Wasser, Brand mit Rauch, verdaechtiges Boot
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum PropKind {
    /// treibt auf der Welle, Blitzlicht der Rettungsweste
    Person,
    PersonStrobe,
    /// brennendes Schiff: Rumpf, flackernde Flammen, aufsteigender Rauch
    Hull,
    Flame,
    Smoke,
    FireLight,
    /// verdaechtiges Boot kreist langsam
    Suspect,
}

#[derive(Component)]
struct MissionProp {
    kind: PropKind,
    base: Vec2,
    phase: f32,
}

#[allow(clippy::too_many_arguments)]
fn mission_props(
    mut commands: Commands,
    time: Res<Time>,
    ocean: Res<crate::ocean::Ocean>,
    coast: Res<Coast>,
    missions: Res<Missions>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut current: Local<String>,
    mut props: Query<(Entity, &MissionProp, &mut Transform, &mut Visibility, Option<&mut PointLight>)>,
) {
    // Schluessel: welcher Auftrag laeuft (Objekte gelten fuer den ganzen Auftrag)
    let key = missions
        .active
        .as_ref()
        .map(|a| format!("{:?}|{}", a.mission.kind, a.mission.title))
        .unwrap_or_default();
    if *current != key {
        *current = key;
        for (e, ..) in &props {
            commands.entity(e).despawn();
        }
        let Some(a) = missions.active.as_ref() else {
            return;
        };
        let target = a.mission.steps.last().map(|s| s.pos).unwrap_or_default();
        let mut fire_light = false;
        let mut add = |kind: PropKind, mesh: Mesh, mat: StandardMaterial, phase: f32| {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(mat)),
                Transform::from_xyz(target.x, 0.0, target.y),
                MissionProp { kind, base: target, phase },
            ));
        };
        let glow = |c: Color, k: f32| StandardMaterial {
            base_color: Color::BLACK,
            emissive: c.to_linear() * k,
            ..default()
        };
        match a.mission.kind {
            Kind::Sar => {
                add(PropKind::Person, Sphere::new(0.35).into(), StandardMaterial::from(Color::srgb(1.0, 0.45, 0.0)), 0.0);
                add(PropKind::PersonStrobe, Sphere::new(0.08).into(), glow(Color::WHITE, 60.0), 0.0);
            }
            Kind::Feuer => {
                add(
                    PropKind::Hull,
                    Cuboid::new(9.0, 4.0, 45.0).into(),
                    StandardMaterial::from(Color::srgb(0.18, 0.18, 0.2)),
                    0.0,
                );
                for i in 0..6 {
                    add(PropKind::Flame, Sphere::new(1.6).into(), glow(Color::srgb(1.0, 0.45, 0.05), 25.0), i as f32);
                }
                for i in 0..10 {
                    add(
                        PropKind::Smoke,
                        Sphere::new(3.0).into(),
                        StandardMaterial {
                            base_color: Color::srgba(0.15, 0.15, 0.15, 0.45),
                            alpha_mode: AlphaMode::Blend,
                            unlit: true,
                            ..default()
                        },
                        i as f32 / 10.0,
                    );
                }
                fire_light = true;
            }
            Kind::Zoll => {
                add(
                    PropKind::Suspect,
                    Cuboid::new(2.4, 1.2, 8.0).into(),
                    StandardMaterial::from(Color::srgb(0.08, 0.08, 0.09)),
                    0.0,
                );
            }
            _ => {}
        }
        if fire_light {
            commands.spawn((
                PointLight {
                    color: Color::srgb(1.0, 0.5, 0.1),
                    intensity: 2.0e6,
                    range: 120.0,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_xyz(target.x, 8.0, target.y),
                MissionProp {
                    kind: PropKind::FireLight,
                    base: target,
                    phase: 0.0,
                },
            ));
        }
        return;
    }

    let t = time.elapsed_secs();
    for (_, p, mut tf, mut vis, light) in &mut props {
        let b = p.base;
        match p.kind {
            PropKind::Person | PropKind::PersonStrobe => {
                let h = crate::coast::water_height(&ocean, &coast, b.x, b.y);
                let up = if p.kind == PropKind::Person { 0.1 } else { 0.55 };
                tf.translation = Vec3::new(b.x, h + up, b.y);
                if p.kind == PropKind::PersonStrobe {
                    // Blitzlicht der Rettungsweste: kurz alle 1.5 s
                    vis.set_if_neq(if t % 1.5 < 0.12 { Visibility::Inherited } else { Visibility::Hidden });
                }
            }
            PropKind::Hull => {
                tf.translation = Vec3::new(b.x, 1.2, b.y);
            }
            PropKind::Flame => {
                let k = p.phase;
                let flicker = 0.7 + 0.3 * (t * 9.0 + k * 1.7).sin() * (t * 5.3 + k).cos();
                tf.translation = Vec3::new(b.x + (k - 2.5) * 1.2, 4.5 + flicker * 1.5, b.y + (k - 2.5) * 3.0);
                tf.scale = Vec3::new(1.0, 1.0 + flicker, 1.0) * (0.8 + 0.4 * flicker);
            }
            PropKind::Smoke => {
                // Rauchsaeule: steigt auf, wird groesser, treibt mit dem Wind ab
                let age = (t * 0.12 + p.phase).fract();
                tf.translation = Vec3::new(b.x + age * 25.0, 6.0 + age * 45.0, b.y - age * 10.0);
                tf.scale = Vec3::splat(1.0 + age * 4.0);
            }
            PropKind::FireLight => {
                if let Some(mut l) = light {
                    l.intensity = 2.0e6 * (0.75 + 0.25 * (t * 11.0).sin());
                }
            }
            PropKind::Suspect => {
                // kreist langsam im Kontrollgebiet
                let a = t * 0.08;
                let pos = b + Vec2::new(a.cos(), a.sin()) * 20.0;
                let h = crate::coast::water_height(&ocean, &coast, pos.x, pos.y);
                tf.translation = Vec3::new(pos.x, h + 0.3, pos.y);
                tf.rotation = Quat::from_rotation_y(-a);
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn update_ui(
    time: Res<Time>,
    econ: Res<Economy>,
    mut missions: ResMut<Missions>,
    boat: Query<&Transform, With<Boat>>,
    mut board: Query<(&mut Text, &mut Node), (With<BoardText>, Without<MissionText>)>,
    mut status: Query<&mut Text, (With<MissionText>, Without<BoardText>)>,
) {
    let now = time.elapsed_secs();
    if let Ok((mut t, mut n)) = board.single_mut() {
        let d = if missions.board_open { Display::Flex } else { Display::None };
        if n.display != d {
            n.display = d;
        }
        if missions.board_open {
            const LABELS: [&str; 6] = ["F1", "F2", "F3", "F4", "F6", "F7"];
            let mut s = format!("AUFTRAGSBRETT  -  Kontostand {:.0} EUR\n\n", econ.money);
            for (i, m) in missions.offers.iter().enumerate() {
                s += &format!(
                    "{}  {}: {}\n     {}\n     Lohn {:.0} EUR, Zeit {} min\n\n",
                    LABELS[i],
                    m.kind.name(),
                    m.title,
                    m.brief,
                    m.reward,
                    (m.time_limit / 60.0).round()
                );
            }
            s += "J schließen   X laufenden Auftrag abbrechen";
            if t.0 != s {
                t.0 = s;
            }
        }
    }
    if let Some((_, until)) = &missions.message {
        if now > *until {
            missions.message = None;
        }
    }
    let Ok(mut st) = status.single_mut() else {
        return;
    };
    let mut s = format!("{:.0} EUR", econ.money);
    if let Some(a) = &missions.active {
        let step = &a.mission.steps[a.step];
        let dist = boat
            .single()
            .map(|tf| Vec2::new(tf.translation.x, tf.translation.z).distance(step.pos))
            .unwrap_or(0.0);
        let left = (a.mission.time_limit - a.elapsed).max(0.0);
        s += &format!(
            "   |   {} ({}/{})   {}\n   Ziel {:.0} m   Restzeit {:.0}:{:02.0}{}",
            a.mission.title,
            a.step + 1,
            a.mission.steps.len(),
            step.text,
            dist,
            (left / 60.0).floor(),
            left % 60.0,
            if a.held > 0.0 { format!("   halten {:.0}/{:.0} s", a.held, step.hold) } else { String::new() }
        );
    } else {
        s += "   |   J Auftragsbrett";
    }
    if let Some((m, _)) = &missions.message {
        s += &format!("\n{m}");
    }
    if st.0 != s {
        st.0 = s;
    }
}
