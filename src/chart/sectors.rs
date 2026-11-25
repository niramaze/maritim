//! Sektorenfeuer in der Seekarte (wie INT 1 P40): farbige Boegen um das Feuer
//! und gestrichelte Sektorgrenzen. Daten: assets/coast/kiel.sectors (tools/fetch_sectors.py).
//! Die Winkel in den Daten sind Peilungen VON SEE ZUM FEUER; vom Feuer aus gesehen +180 Grad.

use std::path::{Path, PathBuf};

use bevy::prelude::*;

use super::nav::ChartGizmos;
use super::{to_chart, ChartView};
use crate::geo;

const FILE: &str = "assets/coast/kiel.sectors";
/// Bogenradius und Laenge der Grenzlinien in Bildschirmpixeln
const ARC_PX: f32 = 38.0;
const LIMIT_PX: f32 = 95.0;
/// Nur bei feinem Massstab zeichnen (Meter pro Pixel)
const MAX_SCALE: f32 = 25.0;

pub struct Sector {
    pub pos: Vec2,
    pub colour: Color,
    /// Farbname aus den Daten (red, green, white ...)
    pub colour_name: String,
    /// Sektor als Peilung von See zum Feuer (Grad, wie in den Daten)
    pub sea_from_deg: f32,
    pub sea_to_deg: f32,
    /// Richtung vom Feuer aus, Bogenmass im Uhrzeigersinn von Nord
    pub from: f32,
    pub to: f32,
}

#[derive(Resource, Default)]
pub struct Sectors(pub Vec<Sector>);

fn colour(name: &str) -> Color {
    match name {
        "red" => Color::srgb(0.9, 0.1, 0.1),
        "green" => Color::srgb(0.05, 0.65, 0.2),
        "yellow" | "white" => Color::srgb(0.95, 0.72, 0.05),
        _ => Color::srgb(0.78, 0.0, 0.56),
    }
}

pub fn load() -> Sectors {
    let path: Option<PathBuf> = [PathBuf::from(FILE), Path::new(env!("CARGO_MANIFEST_DIR")).join(FILE)]
        .into_iter()
        .find(|p| p.exists());
    let Some(text) = path.and_then(|p| std::fs::read_to_string(p).ok()) else {
        return Sectors::default();
    };
    let mut out = Vec::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split('|').collect();
        if f.len() < 5 {
            continue;
        }
        let (Ok(lat), Ok(lon), Ok(a), Ok(b)) = (
            f[0].parse::<f64>(),
            f[1].parse::<f64>(),
            f[3].parse::<f32>(),
            f[4].parse::<f32>(),
        ) else {
            continue;
        };
        let (x, z) = geo::latlon_to_local(lat, lon);
        out.push(Sector {
            pos: to_chart(x, z),
            colour: colour(f[2]),
            colour_name: f[2].to_string(),
            sea_from_deg: a,
            sea_to_deg: b,
            from: (a + 180.0).to_radians(),
            to: (b + 180.0).to_radians(),
        });
    }
    Sectors(out)
}

fn dir(bearing: f32) -> Vec2 {
    Vec2::new(bearing.sin(), bearing.cos())
}

pub fn draw_sectors(mut gizmos: Gizmos<ChartGizmos>, view: Res<ChartView>, sectors: Res<Sectors>) {
    let s = view.scale;
    if s > MAX_SCALE {
        return;
    }
    let half = (view.size * 0.5 * s).length() + LIMIT_PX * s;
    for sec in &sectors.0 {
        if sec.pos.distance(view.center) > half {
            continue;
        }
        // Bogen im Uhrzeigersinn von "from" nach "to"
        let mut span = (sec.to - sec.from).rem_euclid(std::f32::consts::TAU);
        if span < 1e-3 {
            span = std::f32::consts::TAU; // Rundum
        }
        let steps = ((span / 0.05) as usize).clamp(4, 128);
        let r = ARC_PX * s;
        let pts: Vec<Vec2> = (0..=steps)
            .map(|i| sec.pos + dir(sec.from + span * i as f32 / steps as f32) * r)
            .collect();
        gizmos.linestrip_2d(pts, sec.colour);
        // gestrichelte Sektorgrenzen
        for b in [sec.from, sec.to] {
            let d = dir(b);
            let mut t = 0.0;
            while t < LIMIT_PX {
                let a = sec.pos + d * t * s;
                let e = sec.pos + d * (t + 6.0).min(LIMIT_PX) * s;
                gizmos.line_2d(a, e, Color::srgba(0.1, 0.1, 0.1, 0.7));
                t += 10.0;
            }
        }
    }
}
