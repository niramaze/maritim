//! Europa-Uebersichtskarte: 25 W bis 45 O, 30 N bis 72 N.
//!
//! Grundlage ist das EMODnet-Hoehenmodell in 1/30 Grad (~2-3.7 km), das
//! sowohl Wassertiefen als auch Landhoehen enthaelt. Daraus entstehen
//! Tiefenzonen, Kueste und eine leichte Reliefschattierung an Land.
//! Dazu Meeresnamen und Grossstaedte (OSM). Die Detailkarte (Kiel) liegt darueber.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;

use super::features::Assets2d;
use super::{layer, to_chart, LodRange, ScreenSized};
use crate::geo;
use crate::seamarks::ascii;

const DEPTH_FILE: &str = "assets/europe/europe.bin";
const PLACES_FILE: &str = "assets/europe/places.txt";
/// Pixel der Uebersichtskarte (Breite); Hoehe ergibt sich aus dem Gebiet
const IMAGE_W: u32 = 2400;
const Z_EUROPE: f32 = -5.0;
const Z_NAMES: f32 = 7.0;

struct Grid {
    w: usize,
    h: usize,
    lon0: f64,
    lat0: f64,
    dlon: f64,
    dlat: f64,
    v: Vec<f32>,
}

impl Grid {
    fn load() -> Option<Self> {
        let path = [PathBuf::from(DEPTH_FILE), Path::new(env!("CARGO_MANIFEST_DIR")).join(DEPTH_FILE)]
            .into_iter()
            .find(|p| p.exists())?;
        let b = std::fs::read(path).ok()?;
        if b.len() < 44 || &b[0..4] != b"MDEP" {
            return None;
        }
        let u32_at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize;
        let f64_at = |o: usize| f64::from_le_bytes(b[o..o + 8].try_into().unwrap());
        let (w, h) = (u32_at(4), u32_at(8));
        let (lon0, lat0, dlon, dlat) = (f64_at(12), f64_at(20), f64_at(28), f64_at(36));
        let data = &b[44..];
        if data.len() < w * h * 4 {
            return None;
        }
        let v = data
            .chunks_exact(4)
            .take(w * h)
            .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
            .collect();
        Some(Self { w, h, lon0, lat0, dlon, dlat, v })
    }

    /// Hoehe (m, negativ = Wassertiefe) bilinear; ohne Daten = Land.
    fn sample(&self, lat: f64, lon: f64) -> Option<f32> {
        let fx = (lon - self.lon0) / self.dlon;
        let fy = (lat - self.lat0) / self.dlat;
        if fx < 0.0 || fy < 0.0 || fx >= (self.w - 1) as f64 || fy >= (self.h - 1) as f64 {
            return None;
        }
        let (i, j) = (fx as usize, fy as usize);
        let (tx, ty) = ((fx - i as f64) as f32, (fy - j as f64) as f32);
        let g = |i: usize, j: usize| {
            let v = self.v[j * self.w + i];
            if v.is_finite() {
                v
            } else {
                50.0
            }
        };
        let a = g(i, j) * (1.0 - tx) + g(i + 1, j) * tx;
        let c = g(i, j + 1) * (1.0 - tx) + g(i + 1, j + 1) * tx;
        Some(a * (1.0 - ty) + c * ty)
    }

    fn bounds(&self) -> (f64, f64, f64, f64) {
        // west, sued, ost, nord (Zellraender)
        let west = self.lon0 - self.dlon * 0.5;
        let north = self.lat0 - self.dlat * 0.5;
        let east = west + self.dlon * self.w as f64;
        let south = north + self.dlat * self.h as f64;
        (west, south, east, north)
    }
}

fn water_tint(depth: f32) -> Vec3 {
    match depth {
        d if d < 5.0 => Vec3::new(0.55, 0.74, 0.89),
        d if d < 20.0 => Vec3::new(0.74, 0.85, 0.95),
        d if d < 50.0 => Vec3::new(0.86, 0.92, 0.98),
        d if d < 200.0 => Vec3::new(0.93, 0.96, 0.99),
        _ => Vec3::new(0.995, 0.997, 1.0),
    }
}

fn land_tint(h: f32) -> Vec3 {
    let low = Vec3::new(0.95, 0.88, 0.64);
    let mid = Vec3::new(0.88, 0.80, 0.58);
    let high = Vec3::new(0.78, 0.71, 0.56);
    if h < 500.0 {
        low.lerp(mid, h.max(0.0) / 500.0)
    } else {
        mid.lerp(high, ((h - 500.0) / 2000.0).min(1.0))
    }
}

/// Europa-Hoehenraster fuer die Zielwahl (destinations.rs): Wasser oder Land an einer Stelle?
#[derive(Resource)]
pub struct EuropeGrid(Grid);

impl EuropeGrid {
    /// Wassertiefe in Metern (positiv) oder None an Land / ausserhalb.
    pub fn water_depth(&self, lat: f64, lon: f64) -> Option<f32> {
        self.0.sample(lat, lon).filter(|h| *h < 0.0).map(|h| -h)
    }
}

pub fn spawn_europe(commands: &mut Commands, a: &mut Assets2d) {
    let started = std::time::Instant::now();
    let Some(grid) = Grid::load() else {
        eprintln!("{DEPTH_FILE} fehlt (tools/fetch_europe.py ausfuehren), keine Europa-Uebersicht");
        return;
    };
    let (west, south, east, north) = grid.bounds();
    // Kartenkoordinaten der Ecken (lokale Projektion um den Ursprung bei Kiel)
    let (x0, _) = geo::latlon_to_local(geo::origin().0, west);
    let (x1, _) = geo::latlon_to_local(geo::origin().0, east);
    let (_, z_n) = geo::latlon_to_local(north, geo::origin().1);
    let (_, z_s) = geo::latlon_to_local(south, geo::origin().1);
    let (min, max) = (to_chart(x0, z_s), to_chart(x1, z_n));
    let size = max - min;
    let w = IMAGE_W;
    let h = (IMAGE_W as f32 * size.y / size.x).round() as u32;
    let px = size.x / w as f32;

    // Hoehen auf das Bildraster abtasten
    let mut elev = vec![0.0f32; (w * h) as usize];
    for j in 0..h {
        for i in 0..w {
            let cx = min.x + (i as f32 + 0.5) * px;
            let cy = max.y - (j as f32 + 0.5) * px;
            let (lat, lon) = geo::local_to_latlon(cx, -cy);
            elev[(j * w + i) as usize] = grid.sample(lat, lon).unwrap_or(50.0);
        }
    }

    let at = |i: i64, j: i64| elev[(j.clamp(0, h as i64 - 1) * w as i64 + i.clamp(0, w as i64 - 1)) as usize];
    let light = Vec3::new(-0.6, 0.6, 0.55).normalize(); // Licht von Nordwesten
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for j in 0..h as i64 {
        for i in 0..w as i64 {
            let e = at(i, j);
            let land = e > 0.0;
            let mut c = if land { land_tint(e) } else { water_tint(-e) };
            if land {
                // Reliefschattierung (ueberhoeht, damit Gebirge sichtbar werden)
                let dx = (at(i + 1, j) - at(i - 1, j)) / (2.0 * px) * 8.0;
                let dy = (at(i, j - 1) - at(i, j + 1)) / (2.0 * px) * 8.0;
                let n = Vec3::new(-dx, -dy, 1.0).normalize();
                let shade = 0.82 + 0.3 * (n.dot(light) - light.z);
                c *= shade.clamp(0.6, 1.15);
            }
            // Kuestenlinie: Pixel mit Nachbarn auf der anderen Seite
            let coast = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(di, dj)| (at(i + di, j + dj) > 0.0) != land);
            if coast && land {
                c = c.lerp(Vec3::new(0.35, 0.28, 0.18), 0.75);
            }
            let c = c.clamp(Vec3::ZERO, Vec3::ONE);
            data.extend_from_slice(&[(c.x * 255.0) as u8, (c.y * 255.0) as u8, (c.z * 255.0) as u8, 255]);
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
    commands.spawn((
        Sprite {
            image: a.images.add(image),
            custom_size: Some(size),
            ..default()
        },
        Transform::from_translation(((min + max) * 0.5).extend(Z_EUROPE)),
        layer(),
    ));

    commands.insert_resource(EuropeGrid(grid));
    spawn_sea_names(commands);
    let cities = spawn_cities(commands, a);
    println!(
        "Europa-Uebersicht in {:.2} s: {w}x{h} Pixel ({:.1} km/Pixel), {cities} Staedte",
        started.elapsed().as_secs_f32(),
        px / 1000.0
    );
}

/// Meeresnamen (deutsch), Groesse nach Bedeutung.
fn spawn_sea_names(commands: &mut Commands) {
    // (Name, Breite, Laenge, Schriftgroesse, sichtbar ab/bis Meter pro Pixel)
    const SEAS: &[(&str, f64, f64, f32, f32, f32)] = &[
        ("ATLANTISCHER OZEAN", 46.0, -16.0, 22.0, 400.0, 1e9),
        ("Nordsee", 56.0, 3.2, 19.0, 150.0, 1e9),
        ("Ostsee", 57.2, 19.0, 19.0, 150.0, 1e9),
        ("Mittelmeer", 35.3, 18.0, 21.0, 300.0, 1e9),
        ("Europaeisches Nordmeer", 68.5, 2.0, 18.0, 300.0, 1e9),
        ("Schwarzes Meer", 43.3, 34.0, 18.0, 200.0, 1e9),
        ("Barentssee", 71.3, 38.0, 16.0, 300.0, 1e9),
        ("Golf von Biskaya", 45.2, -4.5, 15.0, 150.0, 2500.0),
        ("Aermelkanal", 50.1, -2.3, 13.0, 80.0, 1200.0),
        ("Irische See", 53.8, -5.0, 13.0, 80.0, 1200.0),
        ("Skagerrak", 57.9, 9.0, 13.0, 60.0, 1200.0),
        ("Kattegat", 56.8, 11.5, 13.0, 50.0, 1200.0),
        ("Bottnischer Meerbusen", 62.5, 19.8, 14.0, 100.0, 1800.0),
        ("Finnischer Meerbusen", 59.8, 25.8, 13.0, 80.0, 1500.0),
        ("Rigaer Bucht", 57.6, 23.6, 12.0, 60.0, 1000.0),
        ("Kieler Bucht", 54.62, 10.45, 13.0, 15.0, 300.0),
        ("Mecklenburger Bucht", 54.3, 11.4, 12.0, 25.0, 300.0),
        ("Balearenmeer", 40.3, 2.6, 13.0, 80.0, 1500.0),
        ("Ligurisches Meer", 43.6, 8.7, 12.0, 60.0, 1200.0),
        ("Tyrrhenisches Meer", 40.0, 12.3, 14.0, 80.0, 1800.0),
        ("Adria", 43.0, 15.5, 14.0, 80.0, 1800.0),
        ("Ionisches Meer", 37.6, 19.0, 14.0, 80.0, 1800.0),
        ("Aegaeis", 38.6, 25.0, 14.0, 80.0, 1800.0),
        ("Alboransee", 35.95, -3.6, 12.0, 60.0, 1200.0),
        ("Levantisches Meer", 33.8, 30.5, 14.0, 100.0, 2000.0),
        ("Marmarameer", 40.75, 28.2, 11.0, 40.0, 800.0),
        ("Asowsches Meer", 46.2, 36.6, 12.0, 60.0, 1200.0),
        ("Weisses Meer", 65.6, 37.5, 13.0, 80.0, 1500.0),
    ];
    for (name, lat, lon, size, min_scale, max_scale) in SEAS {
        let (x, z) = geo::latlon_to_local(*lat, *lon);
        commands.spawn((
            Text2d::new(*name),
            TextFont {
                font_size: *size,
                ..default()
            },
            TextColor(Color::srgb(0.22, 0.42, 0.72)),
            Anchor::Center,
            Transform::from_translation(to_chart(x, z).extend(Z_NAMES)),
            layer(),
            ScreenSized,
            LodRange {
                min_scale: *min_scale,
                max_scale: *max_scale,
            },
            super::declutter::Declutter(60.0 + size),
        ));
    }
}

/// Grossstaedte: je groesser, desto weiter herausgezoomt noch sichtbar.
fn spawn_cities(commands: &mut Commands, a: &mut Assets2d) -> usize {
    let path = [PathBuf::from(PLACES_FILE), Path::new(env!("CARGO_MANIFEST_DIR")).join(PLACES_FILE)]
        .into_iter()
        .find(|p| p.exists());
    let Some(text) = path.and_then(|p| std::fs::read_to_string(p).ok()) else {
        eprintln!("{PLACES_FILE} fehlt (tools/fetch_europe_places.py ausfuehren)");
        return 0;
    };
    let dot = a.images.add(super::symbols::dot_image());
    let mut n = 0;
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split('|').collect();
        if f.len() < 6 {
            continue;
        }
        let (Ok(lat), Ok(lon)) = (f[1].parse::<f64>(), f[2].parse::<f64>()) else { continue };
        let pop: u64 = f[4].parse().unwrap_or(0);
        let capital = f[5] == "1";
        let (max_scale, size) = match (capital, pop) {
            (true, _) => (5000.0, 14.0),
            (_, p) if p >= 1_000_000 => (2500.0, 13.0),
            (_, p) if p >= 400_000 => (1000.0, 12.0),
            (_, p) if p >= 150_000 => (400.0, 11.0),
            _ => (150.0, 10.0),
        };
        let (x, z) = geo::latlon_to_local(lat, lon);
        commands
            .spawn((
                Sprite {
                    image: dot.clone(),
                    custom_size: Some(Vec2::splat(if capital { 8.0 } else { 6.0 })),
                    ..default()
                },
                Transform::from_translation(to_chart(x, z).extend(Z_NAMES - 0.5)),
                layer(),
                ScreenSized,
                // in der Detailkarte uebernimmt OSM die Ortsnamen
                LodRange {
                    min_scale: 40.0,
                    max_scale,
                },
            ))
            .with_child((
                Text2d::new(ascii(f[3])),
                TextFont {
                    font_size: size,
                    ..default()
                },
                TextColor(Color::srgb(0.15, 0.13, 0.1)),
                Anchor::CenterLeft,
                Transform::from_xyz(6.0, 0.0, 0.1),
                layer(),
                // Hauptstaedte zuerst, dann nach Groesse
                super::declutter::Declutter(if capital { 50.0 } else { 20.0 + size }),
            ));
        n += 1;
    }
    n
}
