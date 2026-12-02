//! Seezeichen aus OpenSeaMap (OSM-Tags seamark:*).
//!
//! - Tonnen schwimmen auf den Wellen (Form, Farben, Topzeichen wie in der Seekarte)
//! - Baken, Feuer, Leuchttuerme und Dalben stehen fest auf Grund bzw. an Land
//! - Leuchtfeuer blinken mit ihrer echten Kennung (Fl, Q, VQ, Iso, Oc, Gruppen)
//!
//! Formen werden als Drehkoerper ("Lathe") aus einem Profil erzeugt; Farbstreifen
//! (waagerecht/senkrecht) stecken in den Vertex-Farben.
//! Daten: (c) OpenStreetMap-Mitwirkende, ODbL 1.0

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::coast::Coast;
use crate::daynight::DayTime;
use crate::geo;
use crate::ocean::Ocean;


const SEGMENTS: usize = 16;
const MAX_PIECE: f32 = 0.2; // Profil wird fein unterteilt, damit Farbbaender sauber sind

pub struct Data {
    pub lat: f64,
    pub lon: f64,
    pub kind: String,
    pub shape: String,
    pub colours: Vec<String>,
    pub pattern: String,
    pub category: String,
    pub topmark: String,
    pub light_colour: String,
    pub light_char: String,
    pub light_period: f32,
    pub light_group: u32,
    pub name: String,
}

impl Data {
    /// Kennung fuer die Seekarte, z. B. "Fl(2)R.9s".
    pub fn light_text(&self) -> Option<String> {
        if self.light_colour.is_empty() {
            return None;
        }
        let col: String = self
            .light_colour
            .split(';')
            .map(|c| match c {
                "red" => "R",
                "green" => "G",
                "white" => "W",
                "yellow" => "Y",
                _ => "",
            })
            .collect();
        let group = if self.light_group > 1 { format!("({})", self.light_group) } else { String::new() };
        let period = if self.light_period > 0.0 { format!(".{}s", self.light_period) } else { String::new() };
        Some(format!("{}{}{}{}", self.light_char, group, col, period))
    }
}

/// Alle Seezeichen (fuer die Seekarte).
pub fn load_data() -> Vec<Data> {
    load()
}

/// Fuer die Anzeige (naechstes Seezeichen).
#[derive(Component)]
pub struct Seamark {
    pub label: String,
}

/// Schwimmt auf der Wasseroberflaeche.
#[derive(Component)]
pub struct Floating;

/// Blinkendes Leuchtfeuer.
#[derive(Component)]
pub struct Lamp {
    character: String,
    period: f32,
    group: u32,
    phase: f32,
    base_scale: f32,
}

/// Sektorenfeuer: Farbe haengt von der Peilung des Beobachters ab.
/// (Peilung von See zum Feuer in Grad, von, bis, Material)
#[derive(Component)]
pub struct SectorLamp {
    sectors: Vec<(f32, f32, Handle<StandardMaterial>)>,
}

/// Leuchtpunkte wachsen mit der Entfernung, damit sie wie echte Feuer
/// auch in mehreren Kilometern noch als heller Punkt sichtbar sind.
const LAMP_MIN_ANGULAR: f32 = 0.006;

// ---------------------------------------------------------------------------
// Laden
// ---------------------------------------------------------------------------

fn load() -> Vec<Data> {
    let path = crate::region::region().find("seamarks");
    let Some(path) = path else {
        eprintln!("{} fehlt, keine Seezeichen", crate::region::region().file("seamarks"));
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("{} nicht lesbar", path.display());
        return Vec::new();
    };
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            if f.len() < 13 {
                return None;
            }
            Some(Data {
                lat: f[0].parse().ok()?,
                lon: f[1].parse().ok()?,
                kind: f[2].to_string(),
                shape: f[3].to_string(),
                colours: f[4].split(';').filter(|s| !s.is_empty()).map(str::to_string).collect(),
                pattern: f[5].to_string(),
                category: f[6].to_string(),
                topmark: f[7].to_string(),
                light_colour: f[8].to_string(),
                light_char: f[9].to_string(),
                light_period: f[10].parse().unwrap_or(0.0),
                light_group: f[11]
                    .split('+')
                    .filter_map(|g| g.trim().parse::<u32>().ok())
                    .sum::<u32>()
                    .max(1),
                name: f[12].to_string(),
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Farben und Formen
// ---------------------------------------------------------------------------

pub fn colour_rgb(name: &str) -> Vec3 {
    match name.trim() {
        "red" => Vec3::new(0.78, 0.08, 0.06),
        "green" => Vec3::new(0.04, 0.50, 0.16),
        "yellow" => Vec3::new(0.96, 0.78, 0.05),
        "black" => Vec3::splat(0.04),
        "white" => Vec3::splat(0.92),
        "orange" => Vec3::new(0.95, 0.45, 0.05),
        "blue" => Vec3::new(0.05, 0.2, 0.7),
        "brown" => Vec3::new(0.38, 0.26, 0.15),
        _ => Vec3::splat(0.55),
    }
}

fn linear(c: Vec3) -> [f32; 4] {
    Color::srgb(c.x, c.y, c.z).to_linear().to_f32_array()
}

/// Drehkoerper aus einem Profil (Radius, Hoehe) von unten nach oben.
fn lathe(profile: &[Vec2], colours: &[Vec3], vertical_stripes: bool) -> Mesh {
    let colours: Vec<Vec3> = if colours.is_empty() { vec![Vec3::splat(0.55)] } else { colours.to_vec() };
    let n = colours.len();
    let y_min = profile.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let y_max = profile.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let span = (y_max - y_min).max(1e-3);

    // fein unterteilen
    let mut pts = vec![profile[0]];
    for w in profile.windows(2) {
        let pieces = ((w[1] - w[0]).length() / MAX_PIECE).ceil().max(1.0) as usize;
        for i in 1..=pieces {
            pts.push(w[0].lerp(w[1], i as f32 / pieces as f32));
        }
    }

    let (mut pos, mut nor, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for w in pts.windows(2) {
        let (p0, p1) = (w[0], w[1]);
        let d = p1 - p0;
        if d.length_squared() < 1e-10 {
            continue;
        }
        let n2 = Vec2::new(d.y, -d.x).normalize();
        let band = (((y_max - (p0.y + p1.y) * 0.5) / span) * n as f32).floor().clamp(0.0, n as f32 - 1.0) as usize;
        for k in 0..SEGMENTS {
            let a0 = k as f32 / SEGMENTS as f32 * TAU;
            let a1 = (k + 1) as f32 / SEGMENTS as f32 * TAU;
            let ci = if vertical_stripes { k * n / SEGMENTS } else { band };
            let c = linear(colours[ci]);
            let base = pos.len() as u32;
            for (a, p) in [(a0, p0), (a1, p0), (a1, p1), (a0, p1)] {
                let (s, co) = a.sin_cos();
                pos.push([p.x * co, p.y, p.x * s]);
                nor.push([n2.x * co, n2.y, n2.x * s]);
                col.push(c);
            }
            idx.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

fn v(r: f32, y: f32) -> Vec2 {
    Vec2::new(r, y)
}

fn sphere_profile(r: f32, cy: f32) -> Vec<Vec2> {
    (0..=10)
        .map(|i| {
            let t = -PI / 2.0 + PI * i as f32 / 10.0;
            v(r * t.cos(), cy + r * t.sin())
        })
        .collect()
}

/// Profil einer schwimmenden Tonne (Hoehe ueber Wasser in Metern).
fn buoy_profile(shape: &str) -> Vec<Vec2> {
    match shape {
        "spar" => vec![v(0.0, -0.5), v(0.25, -0.5), v(0.25, 4.5), v(0.0, 4.5)],
        "can" | "cylinder" => vec![v(0.0, -0.4), v(0.75, -0.4), v(0.75, 1.8), v(0.0, 1.8)],
        "conical" => vec![v(0.0, -0.4), v(0.85, -0.4), v(0.85, 0.3), v(0.0, 2.2)],
        "spherical" => sphere_profile(0.8, 0.35),
        "barrel" => vec![v(0.0, -0.4), v(0.55, -0.4), v(0.7, 0.3), v(0.55, 1.0), v(0.0, 1.0)],
        // pillar und Standard: Schwimmkoerper + Gestell
        _ => vec![
            v(0.0, -0.5),
            v(1.1, -0.5),
            v(1.1, 0.5),
            v(0.55, 0.7),
            v(0.45, 3.2),
            v(0.0, 3.2),
        ],
    }
}

/// Topzeichen als Profil (ab y = 0) und seine Hoehe.
fn topmark_profile(shape: &str) -> Option<(Vec<Vec2>, f32)> {
    let up = |y: f32| vec![v(0.0, y), v(0.35, y), v(0.0, y + 0.55)];
    let down = |y: f32| vec![v(0.0, y), v(0.35, y + 0.55), v(0.0, y + 0.55)];
    let join = |a: Vec<Vec2>, b: Vec<Vec2>| a.into_iter().chain(b).collect::<Vec<_>>();
    let s = shape.to_ascii_lowercase();
    Some(match s.as_str() {
        "cylinder" => (vec![v(0.0, 0.0), v(0.3, 0.0), v(0.3, 0.6), v(0.0, 0.6)], 0.6),
        "cone, point up" => (up(0.0), 0.55),
        "cone, point down" => (down(0.0), 0.55),
        "2 cones up" => (join(up(0.0), up(0.65)), 1.2),
        "2 cones down" => (join(down(0.0), down(0.65)), 1.2),
        "2 cones point together" => (join(up(0.0), down(0.65)), 1.2),
        "2 cones base together" => (join(down(0.0), up(0.65)), 1.2),
        "sphere" => (sphere_profile(0.3, 0.3), 0.6),
        "2 spheres" => (join(sphere_profile(0.28, 0.28), sphere_profile(0.28, 0.9)), 1.2),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Beschreibung fuer die Anzeige
// ---------------------------------------------------------------------------

/// Wandelt Namen in reines ASCII um (die eingebaute Schrift kennt keine Sonderzeichen).
/// Deutsche Umlaute werden ausgeschrieben, andere Akzente entfernt (Gdansk, Goeteborg...).
/// Alle Sonderzeichen stehen als Unicode-Escapes, damit diese Datei rein ASCII bleibt.
pub fn ascii(s: &str) -> String {
    // Grundbuchstaben fuer U+00C0..U+00DF bzw. U+00E0..U+00FF (Sonderfaelle s. u.)
    const LATIN1: &[u8; 32] = b"aaaaaaaceeeeiiiidnoooooxouuuuyts";
    // Grundbuchstaben fuer U+0100..U+017F (Latin Extended-A)
    const EXT_A: &[u8; 128] = b"aaaaaaccccccccddddeeeeeeeeeegggggggghhhhiiiiiiiiiiiijjkkkllllllllllnnnnnnnnnoooooooorrrrrrssssssssttttttuuuuuuuuuuuuwwyyyzzzzzzs";
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let up = c.is_uppercase();
        let special = match c {
            '\u{e4}' | '\u{c4}' => Some("ae"),
            '\u{f6}' | '\u{d6}' => Some("oe"),
            '\u{fc}' | '\u{dc}' => Some("ue"),
            '\u{df}' => Some("ss"),
            '\u{e6}' | '\u{c6}' => Some("ae"),
            '\u{fe}' | '\u{de}' => Some("th"),
            '\u{219}' | '\u{218}' => Some("s"),
            '\u{21b}' | '\u{21a}' => Some("t"),
            '\u{2019}' | '\u{2018}' => Some("'"),
            '\u{2013}' | '\u{2014}' => Some("-"),
            _ => None,
        };
        let base: Option<String> = if c.is_ascii() {
            Some(c.to_string())
        } else if let Some(sp) = special {
            Some(sp.to_string())
        } else {
            match c as u32 {
                0xC0..=0xDF => Some((LATIN1[(c as u32 - 0xC0) as usize] as char).to_string()),
                0xE0..=0xFF => Some((LATIN1[(c as u32 - 0xE0) as usize] as char).to_string()),
                0x100..=0x17F => Some((EXT_A[(c as u32 - 0x100) as usize] as char).to_string()),
                _ => None,
            }
        };
        match base {
            Some(b) if up && !c.is_ascii() => {
                let mut it = b.chars();
                if let Some(first) = it.next() {
                    out.extend(first.to_uppercase());
                    out.push_str(it.as_str());
                }
            }
            Some(b) => out.push_str(&b),
            None => out.push('?'),
        }
    }
    out
}

pub fn describe(d: &Data) -> String {
    let side = |cat: &str| match cat {
        "port" => "Backbord",
        "starboard" => "Steuerbord",
        c if c.starts_with("preferred_channel") => "Abzweigung",
        _ => "",
    };
    let kind = match d.kind.as_str() {
        "buoy_lateral" => format!("{}-Tonne", side(&d.category)),
        "beacon_lateral" => format!("{}-Bake", side(&d.category)),
        "buoy_cardinal" | "beacon_cardinal" => {
            let dir = match d.category.as_str() {
                "north" => "Nord",
                "east" => "Ost",
                "south" => "Sued",
                "west" => "West",
                _ => "",
            };
            format!("{dir}-Kardinal{}", if d.kind.starts_with("buoy") { "tonne" } else { "bake" })
        }
        "buoy_safe_water" => "Ansteuerungstonne".into(),
        "buoy_isolated_danger" | "beacon_isolated_danger" => "Einzelgefahrzeichen".into(),
        "buoy_special_purpose" => "Sondertonne".into(),
        "beacon_special_purpose" => "Sonderbake".into(),
        "light_major" => "Leuchtturm".into(),
        "light_minor" => "Leuchtfeuer".into(),
        "landmark" if !d.light_colour.is_empty() => "Leuchtturm".into(),
        "landmark" => "Landmarke".into(),
        "mooring" if d.category.contains("dolphin") => "Dalben".into(),
        "mooring" => "Pfahl".into(),
        k => k.into(),
    };
    let mut s = kind;
    if !d.name.is_empty() {
        s += &format!(" \"{}\"", ascii(&d.name));
    }
    if !d.light_colour.is_empty() {
        let col: String = d
            .light_colour
            .split(';')
            .map(|c| match c {
                "red" => "R",
                "green" => "G",
                "white" => "W",
                "yellow" => "Y",
                _ => "?",
            })
            .collect();
        let group = if d.light_group > 1 { format!("({})", d.light_group) } else { String::new() };
        let period = if d.light_period > 0.0 { format!(" {}s", d.light_period) } else { String::new() };
        s += &format!(", {}{} {}{}", d.light_char, group, col, period);
    }
    s
}

// ---------------------------------------------------------------------------
// Erzeugen
// ---------------------------------------------------------------------------

pub fn is_floating(kind: &str) -> bool {
    kind.starts_with("buoy_")
}

pub fn is_fixed(kind: &str) -> bool {
    kind.starts_with("beacon_") || kind.starts_with("light_") || kind == "landmark" || kind == "mooring"
}

pub fn spawn_seamarks(
    mut commands: Commands,
    coast: Res<Coast>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let data = load();
    let painted = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.6,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    // Laternenhaus der Leuchttuerme: getoentes Glas, damit das Feuer darin sichtbar bleibt
    let lantern_glass = materials.add(StandardMaterial {
        base_color: Color::srgba(0.6, 0.75, 0.8, 0.25),
        perceptual_roughness: 0.05,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    let lamp_mesh = meshes.add(Sphere::new(0.25));
    let mut lamp_mats: HashMap<String, Handle<StandardMaterial>> = HashMap::new();
    let mut plain_mats: HashMap<String, Handle<StandardMaterial>> = HashMap::new();
    let mut buoy_meshes: HashMap<String, Handle<Mesh>> = HashMap::new();
    let mut count = 0;
    let sectors = crate::chart::sectors::load();
    let mut sector_lamps = 0;

    for d in &data {
        if !is_floating(&d.kind) && !is_fixed(&d.kind) {
            continue;
        }
        let (x, z) = geo::latlon_to_local(d.lat, d.lon);
        let mut colours: Vec<Vec3> = d.colours.iter().map(|c| colour_rgb(c)).collect();
        if colours.is_empty() {
            colours = match (d.kind.as_str(), d.category.as_str()) {
                (_, "port") => vec![colour_rgb("red")],
                (_, "starboard") => vec![colour_rgb("green")],
                ("mooring", _) => vec![colour_rgb("brown")],
                ("light_minor", _) | ("light_major", _) => vec![colour_rgb("white")],
                _ => vec![colour_rgb("grey")],
            };
        }
        let vertical = d.pattern == "vertical";

        // Koerper: Profil + Weltposition des Fusspunkts
        let (body, base_y, top, floating) = if is_floating(&d.kind) {
            let key = format!("{}|{}|{}", d.shape, d.colours.join(";"), d.pattern);
            let profile = buoy_profile(&d.shape);
            let top = profile.iter().map(|p| p.y).fold(0.0, f32::max);
            let mesh = buoy_meshes
                .entry(key)
                .or_insert_with(|| meshes.add(lathe(&profile, &colours, vertical)))
                .clone();
            (mesh, 0.0, top, true)
        } else {
            let ground = coast.ground_height(x, z);
            let (above, r0, r1) = match (d.kind.as_str(), d.category.as_str()) {
                ("mooring", c) if c.contains("dolphin") => (2.6, 0.25, 0.25),
                ("mooring", _) => (2.2, 0.18, 0.18),
                ("landmark", _) | ("light_major", _) if !d.light_colour.is_empty() => (30.0, 2.6, 1.8),
                ("landmark", _) => (18.0, 1.5, 1.2),
                ("light_minor", _) => (6.0, 0.6, 0.45),
                (_, _) if d.shape == "tower" || d.shape == "lattice" => (5.0, 0.5, 0.35),
                _ => (3.5, 0.12, 0.12),
            };
            let height = ground.max(0.0) + above - ground;
            // Turm leicht konkav (Leuchtturm), Sockel etwas breiter
            let profile = if above >= 18.0 {
                vec![v(0.0, 0.0), v(r0 * 1.15, 0.0), v(r0 * 1.15, 1.2), v(r0, 1.4), v((r0 + r1) * 0.5 - 0.1, height * 0.55), v(r1, height), v(0.0, height)]
            } else {
                vec![v(0.0, 0.0), v(r0, 0.0), v(r1, height), v(0.0, height)]
            };
            (meshes.add(lathe(&profile, &colours, vertical)), ground, height, false)
        };

        let mut e = commands.spawn((
            Transform::from_xyz(x, base_y, z),
            Visibility::default(),
            Seamark { label: describe(d) },
        ));
        if floating {
            e.insert(Floating);
        }
        e.with_children(|p| {
            p.spawn((Mesh3d(body.clone()), MeshMaterial3d(painted.clone())));
            // Dalben: drei Pfaehle
            if d.kind == "mooring" && d.category.contains("dolphin") {
                for off in [Vec3::new(0.5, 0.0, 0.0), Vec3::new(-0.25, 0.0, 0.45)] {
                    p.spawn((Mesh3d(body.clone()), MeshMaterial3d(painted.clone()), Transform::from_translation(off)));
                }
            }

            // Leuchtturm: Galerie mit Umgang, Laternenhaus (dunkle Verglasung), Kuppel
            let tower_r = if top >= 18.0 && !floating {
                let r1 = if d.light_colour.is_empty() { 1.2 } else { 1.8 };
                let grey = colour_rgb("grey");
                let dark = Vec3::new(0.08, 0.1, 0.12);
                let dome = colour_rgb("red");
                let parts = [
                    (vec![v(0.0, 0.0), v(r1 + 0.9, 0.0), v(r1 + 0.9, 0.35), v(0.0, 0.35)], grey, 0.0, false),
                    (vec![v(r1 * 0.75, 0.0), v(r1 * 0.7, 2.6)], dark, 0.35, true),
                    (vec![v(0.0, 0.0), v(r1 * 0.85, 0.0), v(r1 * 0.55, 1.0), v(r1 * 0.15, 1.6), v(0.0, 1.9)], dome, 2.95, false),
                ];
                for (prof, c, dy, glass) in parts {
                    p.spawn((
                        Mesh3d(meshes.add(lathe(&prof, &[c], false))),
                        MeshMaterial3d(if glass { lantern_glass.clone() } else { painted.clone() }),
                        Transform::from_xyz(0.0, top + dy, 0.0),
                    ));
                }
                // Gelaender um die Galerie
                let rail = meshes.add(Cylinder::new(0.04, 1.0));
                for k in 0..16 {
                    let a = k as f32 / 16.0 * TAU;
                    p.spawn((
                        Mesh3d(rail.clone()),
                        MeshMaterial3d(painted.clone()),
                        Transform::from_xyz((r1 + 0.8) * a.cos(), top + 0.85, (r1 + 0.8) * a.sin()),
                    ));
                }
                Some(r1)
            } else {
                None
            };
            // Topzeichen
            let mut lamp_y = top + 0.3;
            let top_colour = match d.kind.as_str() {
                k if k.ends_with("cardinal") || k.ends_with("isolated_danger") => colour_rgb("black"),
                "buoy_safe_water" => colour_rgb("red"),
                _ => *colours.first().unwrap(),
            };
            if let Some((profile, h)) = topmark_profile(&d.topmark) {
                p.spawn((
                    Mesh3d(meshes.add(lathe(&profile, &[top_colour], false))),
                    MeshMaterial3d(painted.clone()),
                    Transform::from_xyz(0.0, top + 0.15, 0.0),
                ));
                lamp_y = top + 0.15 + h + 0.3;
            } else if d.topmark.contains("x-shape") || d.topmark.contains("cross") {
                let key = format!("{top_colour:?}");
                let mat = plain_mats
                    .entry(key)
                    .or_insert_with(|| materials.add(Color::srgb(top_colour.x, top_colour.y, top_colour.z)))
                    .clone();
                let bar = meshes.add(Cuboid::new(0.08, 0.8, 0.08));
                for angle in [0.7_f32, -0.7] {
                    p.spawn((
                        Mesh3d(bar.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform::from_xyz(0.0, top + 0.5, 0.0).with_rotation(Quat::from_rotation_z(angle)),
                    ));
                }
                lamp_y = top + 1.1;
            }
            if tower_r.is_some() {
                lamp_y = top + 1.6; // im Laternenhaus
            }

            // Leuchtfeuer
            if !d.light_colour.is_empty() {
                let lc = d.light_colour.split(';').next().unwrap_or("white").to_string();
                let mat = lamp_mats
                    .entry(lc.clone())
                    .or_insert_with(|| {
                        let c = colour_rgb(&lc);
                        // Hell genug (HDR > 1), damit der Bloom-Effekt einen Lichthof erzeugt
                        materials.add(StandardMaterial {
                            base_color: Color::BLACK,
                            emissive: Color::srgb(c.x, c.y, c.z).to_linear() * 40.0,
                            ..default()
                        })
                    })
                    .clone();
                let character = d.light_char.to_ascii_uppercase();
                let period = if d.light_period > 0.0 {
                    d.light_period
                } else if character.starts_with("VQ") {
                    0.5
                } else if character.starts_with('Q') {
                    1.0
                } else {
                    4.0
                };
                let phase = ((d.lat * 7919.0 + d.lon * 104_729.0).fract() as f32).abs() * period;
                let scale = if top > 20.0 { 4.0 } else { 1.0 };
                let mut lamp = p.spawn((
                    Mesh3d(lamp_mesh.clone()),
                    MeshMaterial3d(mat),
                    Transform::from_xyz(0.0, lamp_y, 0.0).with_scale(Vec3::splat(scale)),
                    Lamp {
                        character,
                        period,
                        group: d.light_group,
                        phase,
                        base_scale: scale,
                    },
                ));
                // Sektoren dieses Feuers (gleiche Position, Toleranz 15 m)
                let here = Vec2::new(x, -z);
                let mine: Vec<(f32, f32, Handle<StandardMaterial>)> = sectors
                    .0
                    .iter()
                    .filter(|s| s.pos.distance(here) < 15.0)
                    .map(|s| {
                        let m = lamp_mats
                            .entry(s.colour_name.clone())
                            .or_insert_with(|| {
                                let c = colour_rgb(&s.colour_name);
                                materials.add(StandardMaterial {
                                    base_color: Color::BLACK,
                                    emissive: Color::srgb(c.x, c.y, c.z).to_linear() * 40.0,
                                    ..default()
                                })
                            })
                            .clone();
                        (s.sea_from_deg, s.sea_to_deg, m)
                    })
                    .collect();
                if !mine.is_empty() {
                    sector_lamps += 1;
                    lamp.insert(SectorLamp { sectors: mine });
                }
            }
        });
        count += 1;
    }
    println!(
        "{count} Seezeichen aufgestellt (von {} Eintraegen), {sector_lamps} Sektorenfeuer",
        data.len()
    );
}

/// Sektorenfeuer: Farbe nach Peilung vom Beobachter (Kamera) zum Feuer;
/// ausserhalb aller Sektoren ist das Feuer dunkel. Laeuft nach blink_lamps.
#[allow(clippy::type_complexity)]
pub fn sector_lamps(
    camera: Query<&GlobalTransform, With<crate::camera::ChaseCam>>,
    mut lamps: Query<(
        &GlobalTransform,
        &SectorLamp,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut Visibility,
    )>,
) {
    let Ok(cam) = camera.single() else {
        return;
    };
    let eye = cam.translation();
    for (gt, sl, mut mat, mut vis) in &mut lamps {
        let d = gt.translation() - eye;
        // Peilung vom Beobachter zum Feuer (x = Ost, -z = Nord)
        let brg = d.x.atan2(-d.z).to_degrees().rem_euclid(360.0);
        let hit = sl.sectors.iter().find(|(from, to, _)| {
            let span = (to - from).rem_euclid(360.0);
            (brg - from).rem_euclid(360.0) <= span
        });
        match hit {
            Some((_, _, m)) => {
                if mat.0 != *m {
                    mat.0 = m.clone();
                }
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Laufzeit
// ---------------------------------------------------------------------------

/// Tonnen folgen der Welle (Hoehe und Neigung).
pub fn float_buoys(ocean: Res<Ocean>, coast: Res<Coast>, mut q: Query<&mut Transform, With<Floating>>) {
    let _t = crate::profil::span("tonnen");
    for mut tf in &mut q {
        let (x, z) = (tf.translation.x, tf.translation.z);
        let f = coast.wave_factor(x, z);
        let (h, gx, gz) = ocean.height_and_gradient(x, z);
        tf.translation.y = coast.water_level(x, z) + h * f;
        let n = Vec3::new(-gx * f * 0.7, 1.0, -gz * f * 0.7).normalize();
        tf.rotation = Quat::from_rotation_arc(Vec3::Y, n);
    }
}

impl Lamp {
    fn is_on(&self, t: f32) -> bool {
        let c = self.character.as_str();
        let period = self.period.max(0.1);
        let tt = (t + self.phase).rem_euclid(period);
        let n = self.group.max(1) as f32;
        if c == "F" {
            return true;
        }
        if c.starts_with("ISO") {
            return tt < period * 0.5;
        }
        if c.starts_with("OC") {
            // Unterbrechungen (dunkel), sonst an
            let e = (period / (2.0 * n)).min(1.0);
            let k = (tt / (2.0 * e)).floor();
            return !(k < n && tt - k * 2.0 * e < e);
        }
        let (flash, spacing) = if c.starts_with("VQ") {
            (0.15, 0.5)
        } else if c.starts_with('Q') {
            (0.3, 1.0)
        } else if c.starts_with("LFL") {
            (2.0, 3.0)
        } else {
            (0.5, 1.5)
        };
        if (c.starts_with('Q') || c.starts_with("VQ")) && self.group <= 1 {
            return tt.rem_euclid(spacing) < flash;
        }
        let k = (tt / spacing).floor();
        k < n && tt - k * spacing < flash
    }
}

/// Feuer brennen (wie in echt per Daemmerungsschalter) nur bei Dunkelheit.
pub fn blink_lamps(time: Res<Time>, daytime: Res<DayTime>, mut q: Query<(&Lamp, &mut Visibility)>) {
    let t = time.elapsed_secs();
    let dark = daytime.is_dark();
    for (lamp, mut vis) in &mut q {
        let want = if dark && lamp.is_on(t) { Visibility::Inherited } else { Visibility::Hidden };
        vis.set_if_neq(want);
    }
}

pub fn scale_lamps(
    camera: Query<&GlobalTransform, With<crate::camera::ChaseCam>>,
    mut lamps: Query<(&GlobalTransform, &mut Transform, &Lamp)>,
) {
    let Ok(cam) = camera.single() else {
        return;
    };
    let eye = cam.translation();
    for (gt, mut tf, lamp) in &mut lamps {
        let dist = gt.translation().distance(eye);
        tf.scale = Vec3::splat(lamp.base_scale.max(dist * LAMP_MIN_ANGULAR));
    }
}
