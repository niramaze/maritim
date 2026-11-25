//! Gebaeude aus OpenStreetMap (Grundriss + Hoehe) als 3D-Klotzmodelle.
//!
//! Daten: assets/coast/kiel.world (tools/fetch_buildings.py), (c) OpenStreetMap-Mitwirkende, ODbL.
//! Viele zehntausend Gebaeude: darum je 500-m-Kachel ein einziges Mesh,
//! weit entfernte Kacheln werden ausgeblendet (VisibilityRange).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::view::VisibilityRange;

use crate::coast::Coast;
use crate::geo;

const WORLD_FILE: &str = "assets/coast/kiel.world";
const CHUNK: f32 = 500.0;
/// Gebaeude kleiner als das (m^2) werden weggelassen (Schuppen, Garagen)
const MIN_AREA: f32 = 30.0;
/// So tief reichen die Waende in den Boden (Gelaende ist grob, nichts soll schweben)
const SINK: f32 = 8.0;
const VIEW_DISTANCE: f32 = 5000.0;

#[derive(Default)]
struct MeshData {
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    colour: Vec<[f32; 4]>,
    index: Vec<u32>,
}

impl MeshData {
    fn vertex(&mut self, p: Vec3, n: Vec3, c: [f32; 4]) -> u32 {
        self.pos.push(p.to_array());
        self.normal.push(n.to_array());
        self.colour.push(c);
        (self.pos.len() - 1) as u32
    }
}

fn find_file(file: &str) -> Option<PathBuf> {
    [PathBuf::from(file), Path::new(env!("CARGO_MANIFEST_DIR")).join(file)]
        .into_iter()
        .find(|p| p.exists())
}

/// Vorzeichenbehaftete Flaeche (positiv = gegen den Uhrzeigersinn in x/z)
fn signed_area(p: &[Vec2]) -> f32 {
    let n = p.len();
    (0..n).map(|i| p[i].perp_dot(p[(i + 1) % n])).sum::<f32>() * 0.5
}

fn in_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let d1 = (b - a).perp_dot(p - a);
    let d2 = (c - b).perp_dot(p - b);
    let d3 = (a - c).perp_dot(p - c);
    d1 > 0.0 && d2 > 0.0 && d3 > 0.0
}

/// Ohrenschneiden fuer ein einfaches Polygon (gegen den Uhrzeigersinn).
/// Liefert Indexdreiecke; bei kaputten Polygonen Faecher als Notloesung (keine Endlosschleife).
fn triangulate(p: &[Vec2]) -> Vec<[usize; 3]> {
    let mut idx: Vec<usize> = (0..p.len()).collect();
    let mut tris = Vec::with_capacity(p.len().saturating_sub(2));
    let mut guard = p.len() * p.len() + 10;
    while idx.len() > 3 && guard > 0 {
        guard -= 1;
        let n = idx.len();
        let mut found = false;
        for i in 0..n {
            let (ia, ib, ic) = (idx[(i + n - 1) % n], idx[i], idx[(i + 1) % n]);
            let (a, b, c) = (p[ia], p[ib], p[ic]);
            if (b - a).perp_dot(c - b) <= 0.0 {
                continue; // nicht konvex
            }
            if idx.iter().any(|&k| k != ia && k != ib && k != ic && in_triangle(p[k], a, b, c)) {
                continue;
            }
            tris.push([ia, ib, ic]);
            idx.remove(i);
            found = true;
            break;
        }
        if !found {
            break;
        }
    }
    if idx.len() >= 3 {
        // Rest (oder kaputtes Polygon): Faecher
        for k in 1..idx.len() - 1 {
            tris.push([idx[0], idx[k], idx[k + 1]]);
        }
    }
    tris
}

fn srgb(r: f32, g: f32, b: f32) -> [f32; 4] {
    Color::srgb(r, g, b).to_linear().to_f32_array()
}

/// Wand- und Dachfarbe nach Gebaeudeart, leicht zufaellig variiert
fn colours(kind: &str, height: f32, seed: u32) -> ([f32; 4], [f32; 4]) {
    let v = ((seed.wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0 - 0.5) * 0.12;
    let (wall, roof) = match kind {
        "industrial" | "warehouse" | "hangar" | "roof" => ((0.62, 0.63, 0.62), (0.45, 0.46, 0.47)),
        "church" | "cathedral" | "chapel" => ((0.55, 0.30, 0.22), (0.30, 0.34, 0.32)),
        "commercial" | "office" | "retail" | "university" | "hospital" | "school" => {
            ((0.78, 0.76, 0.72), (0.40, 0.40, 0.41))
        }
        "lighthouse" => ((0.92, 0.92, 0.9), (0.6, 0.12, 0.1)),
        _ if height < 11.0 => {
            // Wohnhaeuser: Klinker (typisch Norddeutschland) oder heller Putz
            if seed % 3 == 0 {
                ((0.86, 0.83, 0.76), (0.42, 0.20, 0.16))
            } else {
                ((0.58, 0.30, 0.22), (0.30, 0.22, 0.20))
            }
        }
        _ => ((0.80, 0.78, 0.74), (0.38, 0.38, 0.40)),
    };
    (
        srgb(wall.0 + v, wall.1 + v, wall.2 + v),
        srgb(roof.0 + v * 0.5, roof.1 + v * 0.5, roof.2 + v * 0.5),
    )
}

pub fn spawn_buildings(
    mut commands: Commands,
    coast: Res<Coast>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Fehlersuche: ohne Gebaeude starten
    if std::env::var("MARITIM_OHNE_GEBAEUDE").is_ok() {
        return;
    }
    let Some(path) = find_file(WORLD_FILE) else {
        eprintln!("{WORLD_FILE} fehlt (tools/fetch_buildings.py) - keine Gebaeude");
        return;
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let started = std::time::Instant::now();
    let mut chunks: HashMap<(i32, i32), MeshData> = HashMap::new();
    let (mut count, mut skipped) = (0u32, 0u32);

    for line in text.lines() {
        let mut f = line.splitn(4, '|');
        if f.next() != Some("B") {
            continue;
        }
        let (Some(h), Some(kind), Some(coords)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        let height: f32 = h.parse().unwrap_or(8.0);
        let v: Vec<f64> = coords.split_whitespace().filter_map(|s| s.parse().ok()).collect();
        let mut pts: Vec<Vec2> = v
            .chunks_exact(2)
            .map(|c| {
                let (x, z) = geo::latlon_to_local(c[0], c[1]);
                Vec2::new(x, z)
            })
            .collect();
        // geschlossener Ring: letzter Punkt = erster
        if pts.len() > 1 && pts.first() == pts.last() {
            pts.pop();
        }
        pts.dedup();
        if pts.len() < 3 {
            continue;
        }
        let area = signed_area(&pts);
        if area.abs() < MIN_AREA {
            skipped += 1;
            continue;
        }
        if area < 0.0 {
            pts.reverse(); // immer gegen den Uhrzeigersinn
        }

        // Gebaeude im Wasser (z. B. Pontons, Fehldaten) weglassen
        let centre = pts.iter().copied().sum::<Vec2>() / pts.len() as f32;
        if coast.signed_distance(centre.x, centre.y) < -5.0 {
            skipped += 1;
            continue;
        }
        let heights: Vec<f32> = pts.iter().map(|p| coast.ground_height(p.x, p.y)).collect();
        let base = heights.iter().copied().fold(f32::MAX, f32::min).max(0.0);
        let relief = heights.iter().copied().fold(f32::MIN, f32::max) - base;
        // Das Gelaendenetz (30 m) liegt am Hang tiefer als die exakte Hoehe an den Ecken:
        // Waende entsprechend tiefer in den Boden fuehren, damit nichts schwebt
        // und immer bis unter NN (unsichtbar im Boden, kostet keine Eckpunkte)
        let bottom = (base - SINK - relief).min(-2.0);
        let top = base + height;

        let key = ((centre.x / CHUNK).floor() as i32, (centre.y / CHUNK).floor() as i32);
        let m = chunks.entry(key).or_default();
        let (wall_c, roof_c) = colours(kind, height, count);

        // Waende
        let n = pts.len();
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let d = b - a;
            if d.length_squared() < 1e-4 {
                continue;
            }
            // Polygon gegen den Uhrzeigersinn in (x, z): aussen = (d.y, -d.x)
            let out = Vec2::new(d.y, -d.x).normalize();
            let nrm = Vec3::new(out.x, 0.0, out.y);
            let i0 = m.vertex(Vec3::new(a.x, bottom, a.y), nrm, wall_c);
            let i1 = m.vertex(Vec3::new(b.x, bottom, b.y), nrm, wall_c);
            let i2 = m.vertex(Vec3::new(b.x, top, b.y), nrm, wall_c);
            let i3 = m.vertex(Vec3::new(a.x, top, a.y), nrm, wall_c);
            m.index.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
        }
        // Flachdach
        let first = m.pos.len() as u32;
        for p in &pts {
            m.vertex(Vec3::new(p.x, top, p.y), Vec3::Y, roof_c);
        }
        for t in triangulate(&pts) {
            m.index.extend_from_slice(&[first + t[0] as u32, first + t[1] as u32, first + t[2] as u32]);
        }
        count += 1;
    }

    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.85,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let mut verts = 0;
    for (_, m) in chunks {
        if m.index.is_empty() {
            continue;
        }
        verts += m.pos.len();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, m.colour)
            .with_inserted_indices(Indices::U32(m.index));
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            VisibilityRange {
                start_margin: 0.0..0.0,
                end_margin: VIEW_DISTANCE..VIEW_DISTANCE + 500.0,
                use_aabb: true,
            },
        ));
    }
    println!(
        "{count} Gebaeude ({skipped} ausgelassen), {verts} Eckpunkte, in {:.2} s",
        started.elapsed().as_secs_f32()
    );
}
