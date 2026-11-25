//! Echte Kueste aus OpenStreetMap (natural=coastline).
//!
//! Aus den Kuestenlinien wird beim Start ein Raster mit dem vorzeichen-
//! behafteten Abstand zur Kueste berechnet ("Signed Distance Field"):
//! positiv = Land, negativ = Wasser, Wert = Meter bis zur Kueste.
//! Daraus entstehen Gelaende, Wassertiefe (Platzhalter bis EMODnet),
//! Wasserfarbe, Wellendaempfung im Flachwasser und Grundberuehrung.
//!
//! OSM-Konvention: Land liegt links der Laufrichtung einer Kuestenlinie.
//! Daten: (c) OpenStreetMap-Mitwirkende, ODbL 1.0

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::geo;
use crate::ocean::{smoothstep, Ocean};

const CELL: f32 = 25.0; // Rasterweite in Metern
const BUCKET: f32 = 250.0; // Suchgitter fuer Kuestensegmente
const RING_MAX: i32 = 6; // exakte Distanz bis RING_MAX * BUCKET
const MAX_DIST: f32 = 1_500.0;
const OUTSIDE: f32 = -MAX_DIST; // ausserhalb des Rasters: offenes Wasser
const MESH_STEP: f32 = 40.0; // Gitterweite des Gelaendes
const DATA_FILE: &str = "assets/coast/kiel.coast";
const DEPTH_FILE: &str = "assets/coast/kiel.depth";

/// Hoehenraster von EMODnet (Wassertiefe und Landhoehe, ~70 x 115 m).
/// Quelle: EMODnet Bathymetry Consortium, EMODnet Digital Bathymetry (DTM), CC BY 4.0
struct ElevationGrid {
    x0: f32,
    z0: f32,
    dx: f32,
    dz: f32,
    w: usize,
    h: usize,
    vals: Vec<f32>,
}

impl ElevationGrid {
    fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut header = None;
        let mut vals = Vec::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("# grid") {
                let v: Vec<f64> = rest.split_whitespace().filter_map(|s| s.parse().ok()).collect();
                if v.len() == 6 {
                    header = Some(v);
                }
                continue;
            }
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            // "nan" wird von Rust als f32::NAN geparst
            vals.extend(line.split_whitespace().map(|s| s.parse::<f32>().unwrap_or(f32::NAN)));
        }
        let v = header.ok_or("Zeile '# grid' fehlt")?;
        let (w, h) = (v[0] as usize, v[1] as usize);
        if vals.len() != w * h {
            return Err(format!("{} Werte statt {}", vals.len(), w * h));
        }
        let (lon0, lat0, dlon, dlat) = (v[2], v[3], v[4], v[5]);
        let (x0, z0) = geo::latlon_to_local(lat0, lon0);
        let (x1, z1) = geo::latlon_to_local(lat0 + dlat, lon0 + dlon);
        Ok(Self {
            x0,
            z0,
            dx: x1 - x0,
            dz: z1 - z0,
            w,
            h,
            vals,
        })
    }

    /// Hoehe ueber NN (bilinear), None ausserhalb oder ohne Daten.
    fn sample(&self, x: f32, z: f32) -> Option<f32> {
        let fx = (x - self.x0) / self.dx;
        let fz = (z - self.z0) / self.dz;
        if fx < 0.0 || fz < 0.0 || fx >= (self.w - 1) as f32 || fz >= (self.h - 1) as f32 {
            return None;
        }
        let (i, j) = (fx as usize, fz as usize);
        let (tx, tz) = (fx - i as f32, fz - j as f32);
        let s = |i: usize, j: usize| self.vals[j * self.w + i];
        let a = s(i, j) * (1.0 - tx) + s(i + 1, j) * tx;
        let b = s(i, j + 1) * (1.0 - tx) + s(i + 1, j + 1) * tx;
        let v = a * (1.0 - tz) + b * tz;
        v.is_finite().then_some(v)
    }
}

/// Mindestprofil an Land: flacher Strand direkt hinter der Kuestenlinie.
fn land_profile(d: f32) -> f32 {
    1.5 * (1.0 - (-d / 15.0).exp())
}

struct Segment {
    a: Vec2,
    b: Vec2,
    ta: Vec2, // Tangente am Anfangspunkt (fuer Vorzeichen an Ecken)
    tb: Vec2,
}

#[derive(Resource)]
pub struct Coast {
    /// Weltkoordinate (x, z) der Rasterzelle (0, 0)
    pub min: Vec2,
    w: usize,
    h: usize,
    sdf: Vec<f32>,
    /// Echte Tiefen/Hoehen (EMODnet), falls vorhanden
    elev: Option<ElevationGrid>,
    /// Kuestenlinien in (Ost, Nord) Metern - fuer die Seekarte
    pub coastlines: Vec<Vec<Vec2>>,
}

/// Ersatz-Gelaende aus dem Kuestenabstand (nur wenn keine EMODnet-Daten da sind).
/// Land: flacher Strand, dann sanft ansteigend. Wasser: geschaetzte Tiefe.
pub fn terrain_height(d: f32) -> f32 {
    if d >= 0.0 {
        1.5 * (1.0 - (-d / 15.0).exp()) + 10.0 * (1.0 - (-d / 400.0).exp())
    } else {
        (d * 0.05).max(-18.0)
    }
}

impl Coast {
    pub fn load_default() -> Result<Self, String> {
        let find = |file: &str| {
            [PathBuf::from(file), Path::new(env!("CARGO_MANIFEST_DIR")).join(file)]
                .into_iter()
                .find(|p| p.exists())
        };
        let path = find(DATA_FILE)
            .ok_or_else(|| format!("{DATA_FILE} nicht gefunden (tools/fetch_coast.py ausfuehren)"))?;
        let mut coast = Self::load(&path)?;
        match find(DEPTH_FILE) {
            Some(p) => match ElevationGrid::load(&p) {
                Ok(g) => coast.elev = Some(g),
                Err(e) => eprintln!("Tiefendaten fehlerhaft, nutze Schaetzung: {e}"),
            },
            None => eprintln!("{DEPTH_FILE} fehlt (tools/fetch_depth.py), nutze geschaetzte Tiefen"),
        }
        Ok(coast)
    }

    pub fn has_real_depth(&self) -> bool {
        self.elev.is_some()
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;

        // --- Datei lesen ---------------------------------------------------
        let mut bbox = None;
        let mut lines: Vec<Vec<Vec2>> = Vec::new(); // in (Ost, Nord)
        for line in text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("# bbox") {
                let v: Vec<f64> = rest.split_whitespace().filter_map(|s| s.parse().ok()).collect();
                if v.len() == 4 {
                    bbox = Some([v[0], v[1], v[2], v[3]]);
                }
                continue;
            }
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let v: Vec<f64> = line.split_whitespace().filter_map(|s| s.parse().ok()).collect();
            let pts: Vec<Vec2> = v
                .chunks_exact(2)
                .map(|c| {
                    let (x, z) = geo::latlon_to_local(c[0], c[1]);
                    Vec2::new(x, -z)
                })
                .collect();
            if pts.len() >= 2 {
                lines.push(pts);
            }
        }
        let [s, w, n, e] = bbox.ok_or("Zeile '# bbox' fehlt")?;

        // Raster etwas innerhalb der Abfrage-Box (dort sind die Daten vollstaendig)
        const INSET: f64 = 0.01;
        let (x0, z_south) = geo::latlon_to_local(s + INSET, w + INSET);
        let (x1, z_north) = geo::latlon_to_local(n - INSET, e - INSET);
        let min = Vec2::new(x0, z_north);
        let max = Vec2::new(x1, z_south);
        let gw = ((max.x - min.x) / CELL) as usize + 1;
        let gh = ((max.y - min.y) / CELL) as usize + 1;

        // --- Segmente mit Tangenten -------------------------------------------
        let mut segs = Vec::new();
        for l in &lines {
            let n = l.len();
            let tangent = |j: usize| {
                let mut t = Vec2::ZERO;
                if j > 0 {
                    t += (l[j] - l[j - 1]).normalize_or_zero();
                }
                if j + 1 < n {
                    t += (l[j + 1] - l[j]).normalize_or_zero();
                }
                t
            };
            for j in 0..n - 1 {
                if l[j] != l[j + 1] {
                    segs.push(Segment {
                        a: l[j],
                        b: l[j + 1],
                        ta: tangent(j),
                        tb: tangent(j + 1),
                    });
                }
            }
        }

        // --- Suchgitter (in Ost/Nord) ------------------------------------------
        let margin = RING_MAX as f32 * BUCKET + BUCKET;
        let b_orig = Vec2::new(min.x - margin, -max.y - margin);
        let bw = ((max.x - min.x + 2.0 * margin) / BUCKET) as i32 + 1;
        let bh = ((max.y - min.y + 2.0 * margin) / BUCKET) as i32 + 1;
        let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); (bw * bh) as usize];
        for (si, sg) in segs.iter().enumerate() {
            let lo = (sg.a.min(sg.b) - b_orig) / BUCKET;
            let hi = (sg.a.max(sg.b) - b_orig) / BUCKET;
            let (i0, j0) = ((lo.x as i32).max(0), (lo.y as i32).max(0));
            let (i1, j1) = ((hi.x as i32).min(bw - 1), (hi.y as i32).min(bh - 1));
            for bj in j0..=j1 {
                for bi in i0..=i1 {
                    buckets[(bj * bw + bi) as usize].push(si as u32);
                }
            }
        }

        // --- Abstand je Rasterzelle ---------------------------------------------
        let mut sdf = vec![f32::NAN; gw * gh];
        for j in 0..gh {
            for i in 0..gw {
                let x = min.x + i as f32 * CELL;
                let z = min.y + j as f32 * CELL;
                let p = Vec2::new(x, -z);
                let bi = ((p.x - b_orig.x) / BUCKET) as i32;
                let bj = ((p.y - b_orig.y) / BUCKET) as i32;
                let mut best = f32::MAX;
                let mut sign = 0.0;
                for r in 0..=RING_MAX {
                    for dj in -r..=r {
                        for di in -r..=r {
                            if di.abs() != r && dj.abs() != r {
                                continue;
                            }
                            let (ci, cj) = (bi + di, bj + dj);
                            if ci < 0 || cj < 0 || ci >= bw || cj >= bh {
                                continue;
                            }
                            for &si in &buckets[(cj * bw + ci) as usize] {
                                let sg = &segs[si as usize];
                                let ab = sg.b - sg.a;
                                let t = ((p - sg.a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
                                let d2 = p.distance_squared(sg.a + ab * t);
                                if d2 < best {
                                    best = d2;
                                    let c = if t <= 0.0 {
                                        sg.ta.perp_dot(p - sg.a)
                                    } else if t >= 1.0 {
                                        sg.tb.perp_dot(p - sg.b)
                                    } else {
                                        ab.perp_dot(p - sg.a)
                                    };
                                    sign = if c > 0.0 { 1.0 } else { -1.0 };
                                }
                            }
                        }
                    }
                    if best < f32::MAX && best.sqrt() <= r as f32 * BUCKET {
                        break;
                    }
                }
                if best < MAX_DIST * MAX_DIST {
                    sdf[j * gw + i] = sign * best.sqrt();
                }
            }
        }

        // --- Weit entfernte Zellen: Vorzeichen per Flutfuellung ------------------
        let mut queue: VecDeque<usize> = (0..sdf.len()).filter(|&k| !sdf[k].is_nan()).collect();
        if queue.is_empty() {
            sdf.fill(OUTSIDE);
        }
        while let Some(k) = queue.pop_front() {
            let v = sdf[k].signum() * MAX_DIST;
            let (i, j) = (k % gw, k / gw);
            let mut visit = |nk: usize| {
                if sdf[nk].is_nan() {
                    sdf[nk] = v;
                    queue.push_back(nk);
                }
            };
            if i > 0 {
                visit(k - 1);
            }
            if i + 1 < gw {
                visit(k + 1);
            }
            if j > 0 {
                visit(k - gw);
            }
            if j + 1 < gh {
                visit(k + gw);
            }
        }

        Ok(Self {
            min,
            w: gw,
            h: gh,
            sdf,
            elev: None,
            coastlines: lines,
        })
    }

    /// Abstand zur Kueste in Metern (positiv = Land), bilinear interpoliert.
    pub fn signed_distance(&self, x: f32, z: f32) -> f32 {
        let fx = (x - self.min.x) / CELL;
        let fz = (z - self.min.y) / CELL;
        if fx < 0.0 || fz < 0.0 || fx >= (self.w - 1) as f32 || fz >= (self.h - 1) as f32 {
            return OUTSIDE;
        }
        let (i, j) = (fx as usize, fz as usize);
        let (tx, tz) = (fx - i as f32, fz - j as f32);
        let s = |i: usize, j: usize| self.sdf[j * self.w + i];
        let a = s(i, j) * (1.0 - tx) + s(i + 1, j) * tx;
        let b = s(i, j + 1) * (1.0 - tx) + s(i + 1, j + 1) * tx;
        a * (1.0 - tz) + b * tz
    }

    /// Hoehe von Gelaende bzw. Meeresgrund (Meter ueber Normalnull).
    ///
    /// Die OSM-Kuestenlinie (25 m) bestimmt, wo Land und Wasser ist.
    /// EMODnet (~70-115 m) liefert Tiefe und Hoehe. Weil EMODnet groeber ist,
    /// wird es an der Kueste passend begrenzt: Wasser bleibt unter NN, Land darueber.
    pub fn ground_height(&self, x: f32, z: f32) -> f32 {
        let d = self.signed_distance(x, z);
        match self.elev.as_ref().and_then(|g| g.sample(x, z)) {
            None => terrain_height(d),
            Some(e) if d >= 0.0 => e.max(land_profile(d)),
            Some(e) => e.min(d * 0.02),
        }
    }

    /// Wassertiefe bei Normalnull (negativ = Land).
    pub fn depth(&self, x: f32, z: f32) -> f32 {
        -self.ground_height(x, z)
    }

    /// Wellen werden im Flachwasser und an der Kueste kleiner.
    pub fn wave_factor(&self, x: f32, z: f32) -> f32 {
        smoothstep(0.3, 6.0, self.depth(x, z))
    }

    pub fn extent(&self) -> Vec2 {
        Vec2::new((self.w - 1) as f32 * CELL, (self.h - 1) as f32 * CELL)
    }
}

/// Wasseroberflaeche inklusive Kuesteneinfluss (fuer Physik und Grafik).
pub fn water_height(ocean: &Ocean, coast: &Coast, x: f32, z: f32) -> f32 {
    ocean.height(x, z) * coast.wave_factor(x, z)
}

pub fn water_vertical_velocity(ocean: &Ocean, coast: &Coast, x: f32, z: f32) -> f32 {
    ocean.vertical_velocity(x, z) * coast.wave_factor(x, z)
}

/// Farbe fuer Wasser je nach Tiefe (linear RGBA fuer Vertex-Farben).
pub fn water_color(depth: f32) -> [f32; 4] {
    let shallow = Vec3::new(0.10, 0.34, 0.34);
    let deep = Vec3::new(0.03, 0.15, 0.23);
    let c = shallow.lerp(deep, smoothstep(0.0, 10.0, depth));
    Color::srgb(c.x, c.y, c.z).to_linear().to_f32_array()
}

fn land_color(h: f32) -> [f32; 4] {
    let seabed = Vec3::new(0.45, 0.42, 0.32);
    let sand = Vec3::new(0.80, 0.74, 0.56);
    let grass = Vec3::new(0.33, 0.46, 0.22);
    let forest = Vec3::new(0.20, 0.31, 0.15);
    let c = if h < 0.0 {
        seabed
    } else if h < 1.4 {
        sand.lerp(grass, smoothstep(0.9, 1.4, h))
    } else {
        grass.lerp(forest, smoothstep(5.0, 35.0, h))
    };
    Color::srgb(c.x, c.y, c.z).to_linear().to_f32_array()
}

pub fn spawn_terrain(
    mut commands: Commands,
    coast: Res<Coast>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let ext = coast.extent();
    let nx = (ext.x / MESH_STEP) as usize + 1;
    let nz = (ext.y / MESH_STEP) as usize + 1;
    let at = |i: usize, j: usize| {
        let x = coast.min.x + i.min(nx - 1) as f32 * MESH_STEP;
        let z = coast.min.y + j.min(nz - 1) as f32 * MESH_STEP;
        (x, z, coast.ground_height(x, z))
    };

    let mut positions = Vec::with_capacity(nx * nz);
    let mut normals = Vec::with_capacity(nx * nz);
    let mut colors = Vec::with_capacity(nx * nz);
    for j in 0..nz {
        for i in 0..nx {
            let (x, z, h) = at(i, j);
            let hl = at(i.saturating_sub(1), j).2;
            let hr = at(i + 1, j).2;
            let hu = at(i, j.saturating_sub(1)).2;
            let hd = at(i, j + 1).2;
            let n = Vec3::new(-(hr - hl) / (2.0 * MESH_STEP), 1.0, -(hd - hu) / (2.0 * MESH_STEP)).normalize();
            positions.push([x, h, z]);
            normals.push(n.to_array());
            colors.push(land_color(h));
        }
    }
    let mut indices = Vec::with_capacity((nx - 1) * (nz - 1) * 6);
    for j in 0..nz - 1 {
        for i in 0..nx - 1 {
            let a = (j * nx + i) as u32;
            let b = a + 1;
            let c = a + nx as u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices));

    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.95,
            ..default()
        })),
        Transform::default(),
    ));
}
