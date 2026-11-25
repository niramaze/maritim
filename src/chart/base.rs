//! Grundkarte: Land/Wasser-Flaechen mit Tiefenstufen (Rasterbild) und
//! Tiefenlinien (Vektor, per "Marching Squares" aus den EMODnet-Tiefen).
//!
//! Farben angelehnt an amtliche Papierseekarten / ECDIS-Tagpalette:
//! Land gelblich, flaches Wasser kraeftiges Blau, tiefes Wasser weiss.

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::coast::Coast;
use crate::ocean::smoothstep;

/// Meter pro Pixel der Grundkarte
pub const BASE_RES: f32 = 10.0;
/// Rasterweite fuer die Tiefenlinien
const CONTOUR_RES: f32 = 20.0;
/// Tiefenlinien in Metern
pub const CONTOURS: [f32; 4] = [2.0, 5.0, 10.0, 20.0];

const LAND: Vec3 = Vec3::new(0.95, 0.88, 0.64);

fn water_tint(depth: f32) -> Vec3 {
    match depth {
        d if d < 2.0 => Vec3::new(0.47, 0.68, 0.86),
        d if d < 5.0 => Vec3::new(0.62, 0.79, 0.92),
        d if d < 10.0 => Vec3::new(0.77, 0.87, 0.96),
        d if d < 20.0 => Vec3::new(0.89, 0.94, 0.99),
        _ => Vec3::new(0.995, 0.997, 1.0),
    }
}

pub struct BaseChart {
    pub image: Image,
    /// Mittelpunkt in Kartenkoordinaten (Ost, Nord)
    pub center: Vec2,
    /// Groesse in Metern
    pub size: Vec2,
}

pub fn build_base(coast: &Coast) -> BaseChart {
    let ext = coast.extent();
    let w = (ext.x / BASE_RES).ceil() as u32;
    let h = (ext.y / BASE_RES).ceil() as u32;
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for j in 0..h {
        for i in 0..w {
            let x = coast.min.x + (i as f32 + 0.5) * BASE_RES;
            let z = coast.min.y + (j as f32 + 0.5) * BASE_RES;
            let sdf = coast.signed_distance(x, z);
            let water = water_tint(coast.depth(x, z).max(0.0));
            // weicher Uebergang an der Kueste (Kantenglaettung)
            let t = smoothstep(-BASE_RES * 0.5, BASE_RES * 0.5, sdf);
            let c = water.lerp(LAND, t);
            data.extend_from_slice(&[
                (c.x * 255.0) as u8,
                (c.y * 255.0) as u8,
                (c.z * 255.0) as u8,
                255,
            ]);
        }
    }
    let image = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    let size = Vec2::new(w as f32 * BASE_RES, h as f32 * BASE_RES);
    let center = Vec2::new(coast.min.x + size.x * 0.5, -(coast.min.y + size.y * 0.5));
    BaseChart { image, center, size }
}

/// Tiefenlinien je Stufe als Liste kurzer Linienstuecke (Kartenkoordinaten).
pub fn contours(coast: &Coast) -> Vec<(f32, Vec<Vec<Vec2>>)> {
    let ext = coast.extent();
    let nx = (ext.x / CONTOUR_RES) as usize + 1;
    let nz = (ext.y / CONTOUR_RES) as usize + 1;
    let pos = |i: usize, j: usize| Vec2::new(coast.min.x + i as f32 * CONTOUR_RES, -(coast.min.y + j as f32 * CONTOUR_RES));
    let mut v = vec![0.0f32; nx * nz];
    for j in 0..nz {
        for i in 0..nx {
            let p = pos(i, j);
            v[j * nx + i] = coast.depth(p.x, -p.y);
        }
    }

    CONTOURS
        .iter()
        .map(|&level| {
            let mut segs: Vec<Vec<Vec2>> = Vec::new();
            for j in 0..nz - 1 {
                for i in 0..nx - 1 {
                    // Ecken: a=(i,j) b=(i+1,j) c=(i+1,j+1) d=(i,j+1)
                    let (pa, pb, pc, pd) = (pos(i, j), pos(i + 1, j), pos(i + 1, j + 1), pos(i, j + 1));
                    let (va, vb, vc, vd) = (v[j * nx + i], v[j * nx + i + 1], v[(j + 1) * nx + i + 1], v[(j + 1) * nx + i]);
                    let case = (va > level) as u8 | ((vb > level) as u8) << 1 | ((vc > level) as u8) << 2 | ((vd > level) as u8) << 3;
                    if case == 0 || case == 15 {
                        continue;
                    }
                    let lerp = |p1: Vec2, v1: f32, p2: Vec2, v2: f32| p1 + (p2 - p1) * ((level - v1) / (v2 - v1));
                    let e0 = || lerp(pa, va, pb, vb);
                    let e1 = || lerp(pb, vb, pc, vc);
                    let e2 = || lerp(pc, vc, pd, vd);
                    let e3 = || lerp(pd, vd, pa, va);
                    let mut push = |p: Vec2, q: Vec2| segs.push(vec![p, q]);
                    match case {
                        1 | 14 => push(e3(), e0()),
                        2 | 13 => push(e0(), e1()),
                        3 | 12 => push(e3(), e1()),
                        4 | 11 => push(e1(), e2()),
                        6 | 9 => push(e0(), e2()),
                        7 | 8 => push(e3(), e2()),
                        5 => {
                            push(e3(), e0());
                            push(e1(), e2());
                        }
                        10 => {
                            push(e0(), e1());
                            push(e2(), e3());
                        }
                        _ => {}
                    }
                }
            }
            (level, segs)
        })
        .collect()
}
