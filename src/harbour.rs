//! Hafenanlagen in 3D: Kraene aus OSM (man_made=crane, Zeilen "C|typ|breite|laenge|richtung" in der
//! Seekarten-Datei der Region). Eigene, vereinfachte Bauformen nach Kranart:
//! - Wippdrehkran (floor-mounted/portal/unbekannt): Portal, Drehhaus, Gitterausleger, Gegengewicht
//! - Containerbruecke (gantry/container): Portalbeine, Quertraeger, Ausleger ueber das Wasser
//! - Turmdrehkran (tower): Turm, Ausleger, Gegenausleger

use bevy::prelude::*;

use crate::coast::Coast;
use crate::geo;
use crate::shipmodels::Builder;

pub fn spawn_cranes(
    mut commands: Commands,
    coast: Res<Coast>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(text) = crate::region::region().find("chart").and_then(|p| std::fs::read_to_string(p).ok()) else {
        return;
    };
    let mut paint = Builder::default();
    let mut n = 0;
    for line in text.lines() {
        let f: Vec<&str> = line.split('|').collect();
        if f.len() < 5 || f[0] != "C" {
            continue;
        }
        let (Ok(lat), Ok(lon)) = (f[2].parse::<f64>(), f[3].parse::<f64>()) else {
            continue;
        };
        let (x, z) = geo::latlon_to_local(lat, lon);
        let base = Vec3::new(x, coast.ground_height(x, z).max(1.0), z);
        // Ausleger zeigt zum Wasser: Richtung mit dem staerksten Abfall des Uferabstands
        let mut to_water = Vec2::X;
        let mut best = f32::MAX;
        for k in 0..16 {
            let a = k as f32 / 16.0 * std::f32::consts::TAU;
            let d = Vec2::new(a.cos(), a.sin());
            let sd = coast.signed_distance(x + d.x * 40.0, z + d.y * 40.0);
            if sd < best {
                best = sd;
                to_water = d;
            }
        }
        let seed = (lat * 1e5) as i64 as u64 ^ (lon * 1e5) as i64 as u64;
        match f[1] {
            "gantry_crane" | "container_crane" => container_crane(&mut paint, base, to_water, seed),
            "tower_crane" => tower_crane(&mut paint, base, to_water),
            _ => jib_crane(&mut paint, base, to_water, seed),
        }
        n += 1;
    }
    if paint.is_empty() {
        return;
    }
    commands.spawn((
        Mesh3d(meshes.add(paint.mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.6,
            metallic: 0.2,
            cull_mode: None,
            ..default()
        })),
        Transform::default(),
    ));
    println!("Kraene: {n}");
}

fn crane_colour(seed: u64) -> Color {
    match seed % 4 {
        0 => Color::srgb(0.9, 0.7, 0.1),
        1 => Color::srgb(0.75, 0.15, 0.1),
        2 => Color::srgb(0.15, 0.35, 0.6),
        _ => Color::srgb(0.85, 0.85, 0.82),
    }
}

/// Gitterstab aus zwei Gurten mit Diagonalen (wirkt wie Fachwerk).
fn lattice(b: &mut Builder, a: Vec3, c: Vec3, width: f32, up: Vec3, colour: Color) {
    let d = c - a;
    let len = d.length();
    let side = d.cross(up).normalize_or(Vec3::X) * width * 0.5;
    let segs = (len / width.max(0.5)).clamp(2.0, 40.0) as usize;
    for s in [-1.0f32, 1.0] {
        b.rod(a + side * s, c + side * s * 0.4, 0.08 + width * 0.03, colour);
    }
    for k in 0..segs {
        let t0 = k as f32 / segs as f32;
        let t1 = (k + 1) as f32 / segs as f32;
        let w0 = 1.0 - 0.6 * t0;
        let w1 = 1.0 - 0.6 * t1;
        let p0 = a + d * t0 + side * w0 * if k % 2 == 0 { 1.0 } else { -1.0 };
        let p1 = a + d * t1 + side * w1 * if k % 2 == 0 { -1.0 } else { 1.0 };
        b.rod(p0, p1, 0.05 + width * 0.015, colour);
    }
}

/// Wippdrehkran am Kai (typisch Ostseehaefen): Portal 9 m, Drehhaus, Ausleger ~30 m.
fn jib_crane(b: &mut Builder, base: Vec3, dir: Vec2, seed: u64) {
    let c = crane_colour(seed);
    let dark = Color::srgb(0.2, 0.2, 0.22);
    let d3 = Vec3::new(dir.x, 0.0, dir.y);
    let side = Vec3::new(-dir.y, 0.0, dir.x);
    let portal = 9.0;
    for (u, v) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let foot = base + d3 * u * 3.5 + side * v * 3.5;
        b.rod(foot, base + Vec3::Y * portal + d3 * u * 1.5 + side * v * 1.5, 0.35, c);
    }
    b.cuboid(base + Vec3::Y * (portal + 0.4), Vec3::new(4.2, 0.8, 4.2), c);
    // Drehhaus mit Fuehrerhaus
    let turret = base + Vec3::Y * (portal + 0.8);
    b.cuboid(turret + Vec3::Y * 2.0 - d3 * 1.0, Vec3::new(4.0, 4.0, 4.0), c);
    b.cuboid(turret + Vec3::Y * 3.0 + d3 * 1.6 + side * 1.4, Vec3::new(1.4, 1.6, 1.4), Color::srgb(0.85, 0.85, 0.85));
    // Gegengewicht hinten
    b.cuboid(turret + Vec3::Y * 1.5 - d3 * 4.0, Vec3::new(3.0, 2.0, 2.0), dark);
    // A-Bock und Ausleger (schraeg nach oben, 30 m)
    let pivot = turret + Vec3::Y * 1.0 + d3 * 1.5;
    let tip = pivot + d3 * 24.0 + Vec3::Y * 14.0;
    lattice(b, pivot, tip, 1.6, Vec3::Y, c);
    let apex = turret + Vec3::Y * 9.0 - d3 * 1.0;
    b.rod(turret + Vec3::Y * 4.0 + side * 1.5, apex, 0.2, c);
    b.rod(turret + Vec3::Y * 4.0 - side * 1.5, apex, 0.2, c);
    b.rod(apex, tip, 0.06, dark);
    // Hakenseil und Haken
    b.rod(tip, tip - Vec3::Y * 12.0, 0.04, dark);
    b.cuboid(tip - Vec3::Y * 12.5, Vec3::new(0.5, 0.8, 0.5), Color::srgb(0.9, 0.75, 0.1));
}

/// Containerbruecke: 4 Beine (Spur 30 m), Quertraeger in 40 m, Ausleger 45 m ueber das Wasser.
fn container_crane(b: &mut Builder, base: Vec3, dir: Vec2, seed: u64) {
    let c = if seed % 2 == 0 { Color::srgb(0.15, 0.35, 0.6) } else { Color::srgb(0.85, 0.2, 0.12) };
    let d3 = Vec3::new(dir.x, 0.0, dir.y);
    let side = Vec3::new(-dir.y, 0.0, dir.x);
    let h = 40.0;
    for u in [-15.0f32, 15.0] {
        for v in [-9.0f32, 9.0] {
            let foot = base + d3 * u + side * v;
            b.rod(foot, foot + Vec3::Y * h, 0.8, c);
        }
        b.cuboid(base + d3 * u + Vec3::Y * 12.0, Vec3::new(1.2, 1.2, 1.2) + side.abs() * 18.0, c);
    }
    for v in [-9.0f32, 9.0] {
        // Haupttraeger von hinten (Land) bis weit ueber das Wasser
        b.rod(base - d3 * 30.0 + side * v + Vec3::Y * h, base + d3 * 60.0 + side * v + Vec3::Y * h, 1.0, c);
    }
    // Maschinenhaus und Laufkatze
    b.cuboid(base - d3 * 20.0 + Vec3::Y * (h + 2.5), Vec3::new(10.0, 4.0, 10.0), c);
    b.cuboid(base + d3 * 35.0 + Vec3::Y * (h - 1.5), Vec3::new(6.0, 2.0, 6.0), Color::srgb(0.85, 0.85, 0.85));
    // A-Rahmen oben mit Abspannung zum Ausleger
    let top = base + Vec3::Y * (h + 18.0) + d3 * 15.0;
    for v in [-9.0f32, 9.0] {
        b.rod(base + d3 * 15.0 + side * v + Vec3::Y * h, top + side * v * 0.3, 0.6, c);
        b.rod(top + side * v * 0.3, base + d3 * 60.0 + side * v + Vec3::Y * h, 0.15, c);
        b.rod(top + side * v * 0.3, base - d3 * 30.0 + side * v + Vec3::Y * h, 0.15, c);
    }
}

fn tower_crane(b: &mut Builder, base: Vec3, dir: Vec2) {
    let c = Color::srgb(0.95, 0.75, 0.1);
    let d3 = Vec3::new(dir.x, 0.0, dir.y);
    let h = 45.0;
    lattice(b, base, base + Vec3::Y * h, 2.0, Vec3::X, c);
    lattice(b, base + Vec3::Y * h, base + Vec3::Y * h + d3 * 50.0, 1.6, Vec3::Y, c);
    lattice(b, base + Vec3::Y * h, base + Vec3::Y * h - d3 * 15.0, 1.6, Vec3::Y, c);
    b.cuboid(base + Vec3::Y * (h - 0.5) - d3 * 14.0, Vec3::new(3.0, 3.0, 3.0), Color::srgb(0.6, 0.6, 0.6));
}
