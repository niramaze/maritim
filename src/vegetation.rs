//! Baeume in Waeldern und Parks (OSM-Landnutzung aus assets/coast/kiel.world).
//!
//! Streuung auf einem verwackelten Gitter (16 m) innerhalb der Flaechen, nur an Land.
//! Einfache Baeume (Stamm + Krone aus zwei Pyramiden), je 500-m-Kachel ein Mesh,
//! ab 4 km ausgeblendet. Hoechstens MAX_TREES Baeume (Grafikspeicher).

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::view::VisibilityRange;

use crate::coast::Coast;
use crate::geo;


const SPACING: f32 = 16.0;
const CHUNK: f32 = 500.0;
/// Grafikspeicher-Budget: 36 Eckpunkte x 40 Byte je Baum = ~1,4 KB. Laptop (Intel, geteilter RAM):
/// 20 000 (FEHLER.md Nr. 26); Linux-PC mit RTX 5060 (8 GB): 200 000 = ~290 MB.
/// MARITIM_BAEUME=20000 fuer schwache Rechner.
const MAX_TREES: usize = 200_000;
const VIEW_DISTANCE: f32 = 6000.0;

#[derive(Default)]
struct MeshData {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

fn inside(p: Vec2, poly: &[Vec2]) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            c = !c;
        }
    }
    c
}

fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^ (h >> 15)
}

fn srgb(r: f32, g: f32, b: f32) -> [f32; 4] {
    Color::srgb(r, g, b).to_linear().to_f32_array()
}

/// Dreieck mit flacher Normale anfuegen
fn tri(m: &mut MeshData, a: Vec3, b: Vec3, c: Vec3, col: [f32; 4]) {
    let n = (b - a).cross(c - a).normalize_or_zero();
    let base = m.pos.len() as u32;
    for v in [a, b, c] {
        m.pos.push(v.to_array());
        m.nrm.push(n.to_array());
        m.col.push(col);
    }
    m.idx.extend_from_slice(&[base, base + 1, base + 2]);
}

/// Baum: Stamm (4 Seiten) + Krone aus zwei vierseitigen Pyramiden (Raute)
/// Eckpunkt mit eigener Normale (Kronen: kugelfoermige Normalen wirken weich statt facettiert).
fn vtx(m: &mut MeshData, p: Vec3, n: Vec3, col: [f32; 4]) -> u32 {
    m.pos.push(p.to_array());
    m.nrm.push(n.normalize_or(Vec3::Y).to_array());
    m.col.push(col);
    (m.pos.len() - 1) as u32
}

fn shade(c: [f32; 4], f: f32) -> [f32; 4] {
    [c[0] * f, c[1] * f, c[2] * f, 1.0]
}

fn tree(m: &mut MeshData, at: Vec3, height: f32, seed: u32, leaves: f32, leaf_col: Vec3) {
    let conifer = seed % 3 == 0;
    let trunk_h = height * if conifer { 0.18 } else { 0.32 };
    let tw = (height * 0.03).max(0.2);
    let bark = srgb(0.28, 0.2, 0.13);
    let v = ((seed >> 8) % 100) as f32 / 100.0 * 0.12;
    // Laubfarbe nach Jahreszeit (trees.rs); kahl: graubraune, lichte Krone
    let lc = if leaves < 0.35 { Vec3::new(0.36, 0.3, 0.25) } else { leaf_col * 0.6 };
    let leaf = if conifer { srgb(0.08 + v * 0.3, 0.2 + v, 0.1) } else { srgb(lc.x + v, lc.y + v, lc.z + v * 0.5) };
    let rot = ((seed >> 4) % 90) as f32 * std::f32::consts::PI / 180.0;
    let ring = |k: usize, r: f32, n: usize| {
        let a = rot + k as f32 * std::f32::consts::TAU / n as f32;
        Vec3::new(a.cos() * r, 0.0, a.sin() * r)
    };
    // Stamm: zwei gekreuzte Flaechen (beidseitig sichtbar)
    for k in 0..2 {
        let (p0, p1) = (at + ring(k, tw, 4), at + ring(k + 2, tw, 4));
        let up = Vec3::Y * trunk_h * 1.1;
        tri(m, p0, p1 + up, p1, bark);
        tri(m, p0, p0 + up, p1 + up, bark);
    }
    const N: usize = 6;
    if conifer {
        // drei gestapelte Kegel, nach oben schmaler
        let crown_h = height - trunk_h;
        for tier in 0..3 {
            let t = tier as f32;
            let y0 = trunk_h + crown_h * (0.0 + t * 0.27);
            let y1 = trunk_h + crown_h * (0.45 + t * 0.275);
            let r = height * 0.24 * (1.0 - t * 0.28);
            let base = at + Vec3::Y * y0;
            let apex = at + Vec3::Y * y1;
            let col = shade(leaf, 0.85 + t * 0.1);
            let top_i = vtx(m, apex, Vec3::Y, shade(col, 1.15));
            let idx: Vec<u32> = (0..N)
                .map(|k| {
                    let d = ring(k, r, N);
                    vtx(m, base + d, d.normalize() + Vec3::Y * 0.6, col)
                })
                .collect();
            let under = vtx(m, base + Vec3::Y * 0.3, -Vec3::Y, shade(col, 0.6));
            for k in 0..N {
                let (a, b) = (idx[k], idx[(k + 1) % N]);
                m.idx.extend_from_slice(&[a, top_i, b, a, b, under]);
            }
        }
    } else {
        // runde, unregelmaessige Krone: zwei versetzte Sechseck-Ringe, Spitze, Unterseite
        let cy = trunk_h + (height - trunk_h) * 0.5;
        let r = height * 0.33;
        let c = at + Vec3::Y * cy;
        let jit = |k: usize, salt: u32| 0.8 + ((seed.wrapping_mul(2_654_435_761).wrapping_add(k as u32 * 97 + salt) >> 24) % 40) as f32 / 100.0;
        let top = vtx(m, c + Vec3::Y * r * 1.05, Vec3::Y, shade(leaf, 1.2));
        let bottom = vtx(m, at + Vec3::Y * trunk_h, -Vec3::Y, shade(leaf, 0.55));
        let upper: Vec<u32> = (0..N)
            .map(|k| {
                let d = ring(k, r * 0.85 * jit(k, 1), N) + Vec3::Y * r * 0.45;
                vtx(m, c + d, d, shade(leaf, 1.05))
            })
            .collect();
        let lower: Vec<u32> = (0..N)
            .map(|k| {
                let a = rot + (k as f32 + 0.5) * std::f32::consts::TAU / N as f32;
                let d = Vec3::new(a.cos(), 0.0, a.sin()) * r * jit(k, 7) - Vec3::Y * r * 0.25;
                vtx(m, c + d, d, shade(leaf, 0.8))
            })
            .collect();
        for k in 0..N {
            let (u0, u1) = (upper[k], upper[(k + 1) % N]);
            let (l0, l1) = (lower[k], lower[(k + 1) % N]);
            m.idx.extend_from_slice(&[u0, top, u1]);
            m.idx.extend_from_slice(&[u0, u1, l0, l0, u1, l1]);
            m.idx.extend_from_slice(&[l0, l1, bottom]);
        }
    }
}

pub fn spawn_vegetation(
    mut commands: Commands,
    coast: Res<Coast>,
    mut near: ResMut<crate::trees::TreeChunks>,
    daytime: Option<Res<crate::daynight::DayTime>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(text) = crate::region::region().find("world").and_then(|p| std::fs::read_to_string(p).ok()) else {
        return;
    };
    let started = std::time::Instant::now();
    let (leaves, leaf_col) = crate::trees::season(daytime.map_or(172, |d| d.day_of_year));
    near.chunk = CHUNK;
    let mut chunks: HashMap<(i32, i32), MeshData> = HashMap::new();
    let mut count = 0usize;
    let max_trees: usize = std::env::var("MARITIM_BAEUME")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(MAX_TREES);
    'areas: for line in text.lines() {
        let mut f = line.splitn(3, '|');
        if f.next() != Some("U") {
            continue;
        }
        let (Some(kind), Some(coords)) = (f.next(), f.next()) else {
            continue;
        };
        // Wald dicht, Park locker
        let keep = match kind {
            "wald" => 1.0,
            "park" => 0.35,
            _ => continue,
        };
        let v: Vec<f64> = coords.split_whitespace().filter_map(|s| s.parse().ok()).collect();
        let poly: Vec<Vec2> = v
            .chunks_exact(2)
            .map(|c| {
                let (x, z) = geo::latlon_to_local(c[0], c[1]);
                Vec2::new(x, z)
            })
            .collect();
        if poly.len() < 3 {
            continue;
        }
        let lo = poly.iter().copied().reduce(Vec2::min).unwrap();
        let hi = poly.iter().copied().reduce(Vec2::max).unwrap();
        let (gx0, gy0) = ((lo.x / SPACING).floor() as i32, (lo.y / SPACING).floor() as i32);
        let (gx1, gy1) = ((hi.x / SPACING).ceil() as i32, (hi.y / SPACING).ceil() as i32);
        for gy in gy0..=gy1 {
            for gx in gx0..=gx1 {
                let h = hash(gx, gy);
                if (h % 1000) as f32 / 1000.0 > keep {
                    continue;
                }
                // auf dem Gitter verwackeln, damit keine Reihen entstehen
                let jx = ((h >> 10) % 1000) as f32 / 1000.0 - 0.5;
                let jy = ((h >> 20) % 1000) as f32 / 1000.0 - 0.5;
                let p = Vec2::new((gx as f32 + 0.5 + jx * 0.8) * SPACING, (gy as f32 + 0.5 + jy * 0.8) * SPACING);
                if !inside(p, &poly) || coast.signed_distance(p.x, p.y) < 15.0 {
                    continue;
                }
                let ground = coast.ground_height(p.x, p.y);
                if ground < 0.5 {
                    continue;
                }
                let height = 12.0 + (h % 13) as f32;
                let key = ((p.x / CHUNK).floor() as i32, (p.y / CHUNK).floor() as i32);
                tree(chunks.entry(key).or_default(), Vec3::new(p.x, ground - 0.3, p.y), height, h, leaves, leaf_col);
                near.trees.entry(key).or_default().push(crate::trees::TreeInst { pos: Vec3::new(p.x, ground, p.y), height, seed: h });
                count += 1;
                if count >= max_trees {
                    break 'areas;
                }
            }
        }
    }
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.9,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    for (key, m) in chunks {
        if m.idx.is_empty() {
            continue;
        }
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, m.col)
            .with_inserted_indices(Indices::U32(m.idx));
        let e = commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            VisibilityRange {
                start_margin: 0.0..0.0,
                end_margin: VIEW_DISTANCE..VIEW_DISTANCE + 500.0,
                use_aabb: true,
            },
        )).id();
        near.far.insert(key, e);
    }
    println!("{count} Baeume in {:.2} s", started.elapsed().as_secs_f32());
}
