//! Inhalt der Seekarte: Grundkarte, Linien, Seezeichen, Namen, Tiefenzahlen.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::declutter::Declutter;
use super::lines::LineLayer;
use super::symbols::{self, SymbolKind, MAGENTA};
use super::{layer, to_chart, Lod, ScreenSized};
use crate::coast::Coast;
use crate::geo;
use crate::seamarks::{self, ascii};

const CHART_FILE: &str = "assets/coast/kiel.chart";

// Zeichenreihenfolge (z) innerhalb der Karte
const Z_BASE: f32 = 0.0;
const Z_CONTOUR: f32 = 1.0;
const Z_AREA: f32 = 2.0;
const Z_COAST: f32 = 3.0;
const Z_PIER: f32 = 4.0;
const Z_SOUNDING: f32 = 5.0;
const Z_PLACE: f32 = 6.0;
const Z_HAZARD: f32 = 7.0;
const Z_MARK: f32 = 10.0;

pub struct Assets2d<'a> {
    pub images: &'a mut Assets<Image>,
    pub meshes: &'a mut Assets<Mesh>,
    pub materials: &'a mut Assets<ColorMaterial>,
}

fn srgb(r: f32, g: f32, b: f32) -> Color {
    Color::srgb(r, g, b)
}

pub fn spawn_line_layer(
    commands: &mut Commands,
    a: &mut Assets2d,
    polylines: Vec<Vec<Vec2>>,
    width_px: f32,
    dash_px: Option<(f32, f32)>,
    colour: Color,
    z: f32,
) -> Entity {
    let mesh = a.meshes.add(super::lines::build(&[], 1.0, None));
    commands
        .spawn((
            Mesh2d(mesh.clone()),
            MeshMaterial2d(a.materials.add(ColorMaterial::from_color(colour))),
            Transform::from_xyz(0.0, 0.0, z),
            layer(),
            LineLayer {
                polylines,
                width_px,
                dash_px,
                mesh,
                dirty: true,
            },
        ))
        .id()
}

fn label_font(size: f32) -> TextFont {
    TextFont {
        font_size: size,
        ..default()
    }
}

pub fn spawn_features(commands: &mut Commands, coast: &Coast, a: &mut Assets2d) {
    // --- Grundkarte --------------------------------------------------------
    let started = std::time::Instant::now();
    let base = super::base::build_base(coast);
    commands.spawn((
        Sprite {
            image: a.images.add(base.image),
            custom_size: Some(base.size),
            ..default()
        },
        Transform::from_translation(base.center.extend(Z_BASE)),
        layer(),
        // in der Europa-Uebersicht nicht als heller Kasten stehen lassen
        // ab 25 m/Pixel reicht die Europa-Uebersicht + Kuestenlinie (sonst heller Kasten)
        Lod { max_scale: 25.0 },
    ));

    // --- Tiefenlinien -------------------------------------------------------
    for (level, segs) in super::base::contours(coast) {
        let (w, c) = match level as u32 {
            2 => (1.1, srgb(0.30, 0.48, 0.68)),
            5 => (1.0, srgb(0.38, 0.55, 0.72)),
            10 => (0.9, srgb(0.48, 0.62, 0.76)),
            _ => (0.8, srgb(0.58, 0.68, 0.80)),
        };
        spawn_line_layer(commands, a, segs, w, None, c, Z_CONTOUR);
    }

    // --- Kuestenlinie -------------------------------------------------------
    spawn_line_layer(
        commands,
        a,
        coast.coastlines.clone(),
        1.6,
        None,
        srgb(0.25, 0.2, 0.12),
        Z_COAST,
    );

    // --- Molen, Bruecken, Fahrwasser, Sperrgebiete --------------------------
    let (lines, places) = load_chart_file();
    let mut by_kind: HashMap<&'static str, Vec<Vec<Vec2>>> = HashMap::new();
    for (kind, pts) in lines {
        let group = match kind.as_str() {
            "pier" | "breakwater" | "groyne" | "quay" => "pier",
            "restricted_area" => "restricted",
            "anchorage" => "anchorage",
            _ => "track",
        };
        by_kind.entry(group).or_default().push(pts);
    }
    for (group, polys) in by_kind {
        let (w, dash, c, z) = match group {
            "pier" => (2.4, None, srgb(0.25, 0.22, 0.2), Z_PIER),
            "restricted" => (1.3, Some((9.0, 5.0)), Color::srgb(MAGENTA.x, MAGENTA.y, MAGENTA.z), Z_AREA),
            "anchorage" => (1.3, Some((4.0, 4.0)), Color::srgb(MAGENTA.x, MAGENTA.y, MAGENTA.z), Z_AREA),
            _ => (1.3, Some((12.0, 6.0)), srgb(0.1, 0.1, 0.1), Z_AREA),
        };
        spawn_line_layer(commands, a, polys, w, dash, c, z);
    }

    // --- Ortsnamen ------------------------------------------------------------
    for (kind, lat, lon, name) in places {
        let (x, z) = geo::latlon_to_local(lat, lon);
        let (size, max_scale) = match kind.as_str() {
            "city" => (22.0, 40.0),
            "town" => (17.0, 40.0),
            "village" => (13.0, 20.0),
            _ => (12.0, 8.0),
        };
        commands.spawn((
            Text2d::new(ascii(&name)),
            label_font(size),
            TextColor(srgb(0.2, 0.18, 0.15)),
            Anchor::Center,
            Transform::from_translation(to_chart(x, z).extend(Z_PLACE)),
            layer(),
            ScreenSized,
            Lod { max_scale },
            Declutter(20.0 + size),
        ));
    }

    // --- Tiefenzahlen (Lotungen) ---------------------------------------------
    let ext = coast.extent();
    let spacing = 320.0;
    let mut count = 0;
    let mut row = 0;
    let mut zc = coast.min.y + spacing * 0.5;
    while zc < coast.min.y + ext.y {
        let offset = if row % 2 == 0 { 0.0 } else { spacing * 0.5 };
        let mut xc = coast.min.x + spacing * 0.5 + offset;
        while xc < coast.min.x + ext.x {
            let depth = coast.depth(xc, zc);
            if coast.signed_distance(xc, zc) < -45.0 && depth > 0.5 {
                let (whole, frac) = (depth.floor(), ((depth.fract()) * 10.0).floor());
                let mut e = commands.spawn((
                    Text2d::new(format!("{}", whole as i32)),
                    label_font(11.0),
                    TextColor(srgb(0.32, 0.32, 0.36)),
                    Anchor::Center,
                    Transform::from_translation(to_chart(xc, zc).extend(Z_SOUNDING)),
                    layer(),
                    ScreenSized,
                    Lod { max_scale: 5.0 },
                    Declutter(5.0),
                ));
                // unter 10 m mit tiefgestellter Dezimalstelle wie auf Papierkarten
                if depth < 10.0 && frac > 0.0 {
                    e.with_child((TextSpan::new(format!("{}", frac as i32)), label_font(8.0), TextColor(srgb(0.32, 0.32, 0.36))));
                }
                count += 1;
            }
            xc += spacing;
        }
        zc += spacing * 0.866;
        row += 1;
    }

    // --- Gefahrenstellen (Steine, Wracks, Hindernisse) ----------------------------
    let mut hz_cache: HashMap<String, Handle<Image>> = HashMap::new();
    let mut hazards = 0;
    for d in seamarks::load_data() {
        if !matches!(d.kind.as_str(), "rock" | "wreck" | "obstruction") {
            continue;
        }
        let (x, z) = geo::latlon_to_local(d.lat, d.lon);
        if coast.signed_distance(x, z) > -2.0 {
            continue; // Steine am Strand / an Land
        }
        let dangerous = d.category.contains("dangerous") || d.category.contains("mast");
        let (size, max_scale) = match d.kind.as_str() {
            "rock" => (14.0, 4.0),
            "wreck" if dangerous => (26.0, 15.0),
            "wreck" => (22.0, 15.0),
            _ => (18.0, 8.0),
        };
        let image = hz_cache
            .entry(format!("{}|{}", d.kind, d.category))
            .or_insert_with(|| a.images.add(symbols::hazard_image(&d.kind, &d.category)))
            .clone();
        let mut e = commands.spawn((
            Sprite {
                image,
                custom_size: Some(Vec2::splat(size)),
                ..default()
            },
            Transform::from_translation(to_chart(x, z).extend(Z_HAZARD + hazards as f32 * 1e-4)),
            layer(),
            ScreenSized,
            Lod { max_scale },
        ));
        let name = ascii(&d.name);
        if !name.is_empty() {
            e.with_child((
                Text2d::new(name),
                label_font(10.0),
                TextColor(srgb(0.1, 0.1, 0.15)),
                Anchor::TopCenter,
                Transform::from_xyz(0.0, -size * 0.45, 0.02),
                layer(),
                Lod { max_scale: 6.0 },
                Declutter(12.0),
            ));
        }
        hazards += 1;
    }
    println!("Seekarte: {hazards} Gefahrenstellen");

    // --- Seezeichen -------------------------------------------------------------
    let mut cache: HashMap<String, Handle<Image>> = HashMap::new();
    let mut flares: HashMap<String, Handle<Image>> = HashMap::new();
    let mut marks = 0;
    for d in seamarks::load_data() {
        let Some(kind) = SymbolKind::classify(&d) else {
            continue;
        };
        let (x, z) = geo::latlon_to_local(d.lat, d.lon);
        let key = symbols::symbol_key(&d, kind);
        let image = cache
            .entry(key)
            .or_insert_with(|| a.images.add(symbols::symbol_image(&d, kind)))
            .clone();
        let size = kind.size_px();
        let mut e = commands.spawn((
            Sprite {
                image,
                custom_size: Some(Vec2::splat(size)),
                anchor: Anchor::Custom(kind.anchor()),
                ..default()
            },
            Transform::from_translation(to_chart(x, z).extend(Z_MARK + marks as f32 * 1e-4)),
            layer(),
            ScreenSized,
            Lod {
                max_scale: kind.max_scale(&d),
            },
        ));
        e.with_children(|p| {
            if !d.light_colour.is_empty() {
                let flare = flares
                    .entry(d.light_colour.clone())
                    .or_insert_with(|| a.images.add(symbols::flare_image(&d.light_colour)))
                    .clone();
                let fs = if kind == SymbolKind::Lighthouse { 44.0 } else { 30.0 };
                p.spawn((
                    Sprite {
                        image: flare,
                        custom_size: Some(Vec2::splat(fs)),
                        ..default()
                    },
                    Transform::from_xyz(0.0, 0.0, -0.01),
                    layer(),
                ));
            }
            if kind != SymbolKind::Pile {
                let name = ascii(&d.name);
                let light = d.light_text().unwrap_or_default();
                if !name.is_empty() || !light.is_empty() {
                    let mut label = p.spawn((
                        Text2d::new(name.clone()),
                        label_font(11.0),
                        TextColor(srgb(0.08, 0.08, 0.1)),
                        Anchor::BottomLeft,
                        Transform::from_xyz(size * 0.42, 2.0, 0.02),
                        layer(),
                        Lod {
                            max_scale: if kind == SymbolKind::Lighthouse { 30.0 } else { 6.0 },
                        },
                        Declutter(if kind == SymbolKind::Lighthouse { 40.0 } else { 15.0 }),
                    ));
                    if !light.is_empty() {
                        let sep = if name.is_empty() { "" } else { "\n" };
                        label.with_child((
                            TextSpan::new(format!("{sep}{light}")),
                            label_font(11.0),
                            TextColor(Color::srgb(MAGENTA.x, MAGENTA.y, MAGENTA.z)),
                        ));
                    }
                }
            }
        });
        marks += 1;
    }

    println!(
        "Seekarte aufgebaut in {:.2} s: {count} Lotungen, {marks} Seezeichen",
        started.elapsed().as_secs_f32()
    );
}

type ChartLines = Vec<(String, Vec<Vec2>)>;
type ChartPlaces = Vec<(String, f64, f64, String)>;

fn load_chart_file() -> (ChartLines, ChartPlaces) {
    let path = [PathBuf::from(CHART_FILE), Path::new(env!("CARGO_MANIFEST_DIR")).join(CHART_FILE)]
        .into_iter()
        .find(|p| p.exists());
    let Some(text) = path.and_then(|p| std::fs::read_to_string(p).ok()) else {
        eprintln!("{CHART_FILE} fehlt (tools/fetch_chartdata.py ausfuehren)");
        return (Vec::new(), Vec::new());
    };
    let mut lines = Vec::new();
    let mut places = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('|').collect();
        match f.first() {
            Some(&"L") if f.len() >= 3 => {
                let v: Vec<f64> = f[2].split_whitespace().filter_map(|s| s.parse().ok()).collect();
                let pts: Vec<Vec2> = v
                    .chunks_exact(2)
                    .map(|c| {
                        let (x, z) = geo::latlon_to_local(c[0], c[1]);
                        to_chart(x, z)
                    })
                    .collect();
                if pts.len() >= 2 {
                    lines.push((f[1].to_string(), pts));
                }
            }
            Some(&"P") if f.len() >= 5 => {
                if let (Ok(lat), Ok(lon)) = (f[2].parse(), f[3].parse()) {
                    places.push((f[1].to_string(), lat, lon, f[4].to_string()));
                }
            }
            _ => {}
        }
    }
    (lines, places)
}
