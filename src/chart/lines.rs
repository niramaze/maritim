//! Linien fuer die Seekarte als 2D-Meshes.
//!
//! Die Linienbreite ist in Bildschirmpixeln angegeben; beim Zoomen wird das
//! Mesh neu aufgebaut, damit Linien in jeder Massstabsstufe gleich scharf
//! und gleich dick bleiben (wie in einem echten Kartenplotter).

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

#[derive(Component)]
pub struct LineLayer {
    pub polylines: Vec<Vec<Vec2>>,
    pub width_px: f32,
    /// (Strich, Luecke) in Pixeln fuer gestrichelte Linien
    pub dash_px: Option<(f32, f32)>,
    pub mesh: Handle<Mesh>,
    pub dirty: bool,
}

fn push_quad(pos: &mut Vec<[f32; 3]>, idx: &mut Vec<u32>, a: Vec2, b: Vec2, hw: f32) {
    let d = b - a;
    let len = d.length();
    if len < 1e-6 {
        return;
    }
    let dir = d / len;
    let n = Vec2::new(-dir.y, dir.x) * hw;
    // leicht verlaengert, damit Knicke ohne Luecken ineinander uebergehen
    let (a, b) = (a - dir * hw * 0.5, b + dir * hw * 0.5);
    let base = pos.len() as u32;
    for p in [a + n, a - n, b - n, b + n] {
        pos.push([p.x, p.y, 0.0]);
    }
    idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Baut das Mesh; `width` und `dash` bereits in Metern.
pub fn build(polylines: &[Vec<Vec2>], width: f32, dash: Option<(f32, f32)>) -> Mesh {
    let hw = width * 0.5;
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    for line in polylines {
        match dash {
            None => {
                for w in line.windows(2) {
                    push_quad(&mut pos, &mut idx, w[0], w[1], hw);
                }
            }
            Some((on, off)) => {
                let period = on + off;
                let mut phase = 0.0f32;
                for w in line.windows(2) {
                    let (a, b) = (w[0], w[1]);
                    let len = (b - a).length();
                    if len < 1e-6 {
                        continue;
                    }
                    let dir = (b - a) / len;
                    // Mindestschritt: sonst kann Rundung bei langen Strecken
                    // eine Endlosschleife erzeugen (s + winzig == s)
                    let min_step = (period * 1e-3).max(len * 1e-5);
                    let mut s = 0.0f32;
                    while s < len {
                        let local = (phase + s).rem_euclid(period);
                        if local < on {
                            let e = (s + on - local).min(len);
                            if e > s {
                                push_quad(&mut pos, &mut idx, a + dir * s, a + dir * e, hw);
                            }
                            s = e.max(s + min_step);
                        } else {
                            s += (period - local).max(min_step);
                        }
                    }
                    phase = (phase + len).rem_euclid(period);
                }
            }
        }
    }
    if pos.is_empty() {
        // leeres Mesh vermeiden
        pos = vec![[0.0; 3]; 3];
        idx = vec![0, 1, 2];
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_indices(Indices::U32(idx))
}

pub fn rebuild_all(scale: f32, force: bool, layers: &mut Query<&mut LineLayer>, meshes: &mut Assets<Mesh>) {
    for mut layer in layers.iter_mut() {
        if !force && !layer.dirty {
            continue;
        }
        let dash = layer.dash_px.map(|(a, b)| (a * scale, b * scale));
        let mesh = build(&layer.polylines, layer.width_px * scale, dash);
        if let Some(m) = meshes.get_mut(&layer.mesh) {
            *m = mesh;
        }
        layer.dirty = false;
    }
}
