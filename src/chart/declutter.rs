//! Beschriftungen ohne Ueberlappung: Bei jedem Zoomschritt werden alle Kartentexte
//! nach Wichtigkeit sortiert; ein Text, der einen wichtigeren ueberdecken wuerde,
//! wird ausgeblendet. Ueberlappung haengt nur vom Massstab ab (nicht vom Verschieben),
//! darum wird nur nach einer Massstabsaenderung neu gerechnet.
//!
//! Dieses System entscheidet fuer markierte Texte auch ueber die Massstabsgrenzen
//! (Lod/LodRange, eigene und die des Elternobjekts), damit sich nichts widerspricht.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::text::TextLayoutInfo;
use bevy::window::PrimaryWindow;

use super::{ChartView, Lod, LodRange};

/// Text, der beim Ueberlappen weichen darf. Wert = Wichtigkeit (groesser = wichtiger).
#[derive(Component)]
pub struct Declutter(pub f32);

/// Rastergroesse fuer die Belegungssuche (Bildschirmpixel)
const CELL: f32 = 64.0;
/// Mindestabstand zwischen Texten (Pixel)
const PAD: f32 = 2.0;

fn lod_ok(s: f32, lod: Option<&Lod>, range: Option<&LodRange>) -> bool {
    lod.is_none_or(|l| s <= l.max_scale) && range.is_none_or(|r| s >= r.min_scale && s <= r.max_scale)
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn declutter(
    view: Res<ChartView>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut frames: Local<u32>,
    mut pending: Local<u8>,
    parents: Query<(Option<&Lod>, Option<&LodRange>), Without<Declutter>>,
    mut labels: Query<
        (
            Entity,
            &Declutter,
            &GlobalTransform,
            &TextLayoutInfo,
            &Anchor,
            &mut Visibility,
            Option<&Lod>,
            Option<&LodRange>,
            Option<&ChildOf>,
        ),
    >,
) {
    *frames = frames.saturating_add(1);
    // Nach Zoom: in diesem und im naechsten Bild rechnen (dann stimmen die Positionen
    // der Kindobjekte); nach dem Start einmal, sobald die Texte gesetzt sind.
    if view.scale_changed || *frames == 20 {
        *pending = 2;
    }
    if *pending == 0 {
        return;
    }
    *pending -= 1;

    let s = view.scale;
    let sf = window.single().map(|w| w.scale_factor()).unwrap_or(1.0).max(0.1);
    let mut cands: Vec<(f32, Vec2, Vec2, Entity)> = Vec::new();
    for (e, prio, gt, info, anchor, mut vis, lod, range, child_of) in &mut labels {
        let mut ok = lod_ok(s, lod, range);
        if let Some(c) = child_of {
            if let Ok((pl, pr)) = parents.get(c.parent()) {
                ok &= lod_ok(s, pl, pr);
            }
        }
        if !ok {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let size = info.size / sf;
        if size.x <= 0.0 || size.y <= 0.0 {
            // noch nicht gesetzt: erst einmal zeigen
            vis.set_if_neq(Visibility::Inherited);
            continue;
        }
        // Position in Bildschirmpixeln (Karte ist bis auf den Massstab verschiebungsgleich)
        let p = gt.translation().truncate() / s;
        let centre = p - anchor.as_vec() * size;
        let half = size * 0.5 + Vec2::splat(PAD);
        cands.push((prio.0, centre - half, centre + half, e));
    }
    cands.sort_by(|a, b| b.0.total_cmp(&a.0));

    let mut grid: HashMap<(i32, i32), Vec<(Vec2, Vec2)>> = HashMap::new();
    let cell = |v: f32| (v / CELL).floor() as i32;
    for (_, lo, hi, e) in cands {
        let (x0, x1, y0, y1) = (cell(lo.x), cell(hi.x), cell(lo.y), cell(hi.y));
        let mut free = true;
        'outer: for gx in x0..=x1 {
            for gy in y0..=y1 {
                if let Some(list) = grid.get(&(gx, gy)) {
                    if list.iter().any(|(a, b)| lo.x < b.x && hi.x > a.x && lo.y < b.y && hi.y > a.y) {
                        free = false;
                        break 'outer;
                    }
                }
            }
        }
        if free {
            for gx in x0..=x1 {
                for gy in y0..=y1 {
                    grid.entry((gx, gy)).or_default().push((lo, hi));
                }
            }
        }
        if let Ok((.., mut vis, _, _, _)) = labels.get_mut(e) {
            vis.set_if_neq(if free { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}
