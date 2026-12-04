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

use std::collections::{HashMap, VecDeque};
use std::path::Path;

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
const MESH_STEP: f32 = 30.0; // Gitterweite des Gelaendes (wie Copernicus DEM)
// Dateien kommen aus der aktiven Region (region.rs): <praefix>.coast (Ufer), .depth (Tiefen),
// .land (Copernicus DEM GLO-30, optional), .chart (Molen/Stege fuer die Kollision),
// <praefix>_sat.png (Sentinel-2 cloudless 2016 von EOX, CC BY 4.0, deckt den Regions-Ausschnitt ab)
use crate::region::region;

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
    /// vom Startpunkt (Ursprung) aus per Boot erreichbare Wasserzellen (Flutfuellung, mind. 5 m vom Ufer)
    reach: Vec<bool>,
    /// Echte Tiefen/Hoehen (EMODnet), falls vorhanden
    elev: Option<ElevationGrid>,
    /// Feine Landhoehen (Copernicus 30 m), falls vorhanden
    land: Option<ElevationGrid>,
    /// Wasserspiegel je Ort (Fluesse mit Gefaelle, <praefix>.pegel), relativ zum Bezug der Region
    level: Option<ElevationGrid>,
    /// Kuestenlinien in (Ost, Nord) Metern - fuer die Seekarte
    pub coastlines: Vec<Vec<Vec2>>,
    /// Unterwasser-Gefahren (Steine, Wracks, Hindernisse) aus OpenSeaMap
    pub hazards: Vec<Hazard>,
    hazard_buckets: HashMap<(i32, i32), Vec<u32>>,
    /// Feste Hindernisse ueber Wasser (Molen, Stege, Kaimauern, Dalben, Tonnen):
    /// Strecken a-b mit Radius (Punkt: a == b), Weltkoordinaten (x, z)
    obstacles: Vec<(Vec2, Vec2, f32)>,
    obstacle_buckets: HashMap<(i32, i32), Vec<u32>>,
    /// Begehbare Flaechen ueber Wasser (Stege, Molen, Buhnen, Kaimauern) - 3D und zu Fuss (walk.rs)
    pub walkways: Vec<Walkway>,
    walkway_buckets: HashMap<(i32, i32), Vec<u32>>,
    /// Als Flaeche erfasste Stege/Plattformen/Kais (geschlossene OSM-Wege): Umriss, Oberkante, Art
    pub walk_areas: Vec<(Vec<Vec2>, f32, &'static str)>,
    area_buckets: HashMap<(i32, i32), Vec<u32>>,
    /// exakter Uferstreifen an Kais und schmalen Landzungen (shore.rs)
    pub shore: crate::shore::Shore,
}

/// Steg/Mole als Band entlang einer OSM-Linie: Breite 2 * half, Oberkante deck (m ueber dem Wasser).
pub struct Walkway {
    pub a: Vec2,
    pub b: Vec2,
    pub half: f32,
    pub deck: f32,
    pub kind: &'static str,
}

/// Gefahrenstelle unter Wasser. Die OSM-Daten enthalten meist keine Tiefe,
/// darum vorsichtige Annahmen je Art (lieber zu flach als zu tief).
pub struct Hazard {
    pub x: f32,
    pub z: f32,
    /// Hoehe der Oberkante ueber NN (negativ = unter Wasser)
    pub top: f32,
    pub radius: f32,
}

const HAZARD_BUCKET: f32 = 50.0;

/// Angenommene Oberkante und Radius einer Gefahrenstelle, None = kein Hindernis fuer den Rumpf.
pub fn hazard_params(kind: &str, category: &str) -> Option<(f32, f32)> {
    match (kind, category) {
        ("rock", _) => Some((-0.5, 3.0)),
        ("wreck", c) if c.contains("dangerous") || c.contains("mast") => Some((-1.5, 8.0)),
        ("wreck", _) => Some((-4.0, 10.0)),
        // "foul_ground" = unreiner Grund (nur fuers Ankern gefaehrlich)
        ("obstruction", c) if c.contains("foul") => None,
        ("obstruction", _) => Some((-2.0, 5.0)),
        _ => None,
    }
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
        let r = region();
        let path = r
            .find("coast")
            .ok_or_else(|| format!("{} nicht gefunden (tools/region_bauen.py ausfuehren)", r.file("coast")))?;
        let mut coast = Self::load(&path)?;
        match r.find("depth") {
            Some(p) => match ElevationGrid::load(&p) {
                Ok(g) => coast.elev = Some(g),
                Err(e) => eprintln!("Tiefendaten fehlerhaft, nutze Schaetzung: {e}"),
            },
            None => eprintln!("{} fehlt, nutze geschaetzte Tiefen", r.file("depth")),
        }
        if let Some(p) = r.find("land") {
            match ElevationGrid::load(&p) {
                Ok(g) => coast.land = Some(g),
                Err(e) => eprintln!("Landhoehen fehlerhaft: {e}"),
            }
        }
        if let Some(p) = r.find("pegel") {
            match ElevationGrid::load(&p) {
                Ok(g) => coast.level = Some(g),
                Err(e) => eprintln!("Pegel fehlerhaft: {e}"),
            }
        }
        coast.load_hazards();
        coast.load_obstacles();
        coast.add_shore();
        coast.compute_reach();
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
            reach: Vec::new(),
            sdf,
            elev: None,
            land: None,
            level: None,
            coastlines: lines,
            hazards: Vec::new(),
            hazard_buckets: HashMap::new(),
            obstacles: Vec::new(),
            walkways: Vec::new(),
            walkway_buckets: HashMap::new(),
            walk_areas: Vec::new(),
            area_buckets: HashMap::new(),
            shore: Default::default(),
            obstacle_buckets: HashMap::new(),
        })
    }

    fn add_obstacle(&mut self, a: Vec2, b: Vec2, r: f32) {
        let idx = self.obstacles.len() as u32;
        self.obstacles.push((a, b, r));
        let (lo, hi) = (a.min(b) - Vec2::splat(r), a.max(b) + Vec2::splat(r));
        let (i0, j0) = Self::hazard_key(lo.x, lo.y);
        let (i1, j1) = Self::hazard_key(hi.x, hi.y);
        // sehr lange Strecken (Fehldaten) nicht in tausende Zellen eintragen
        if (i1 - i0 + 1) * (j1 - j0 + 1) > 4000 {
            return;
        }
        for i in i0..=i1 {
            for j in j0..=j1 {
                self.obstacle_buckets.entry((i, j)).or_default().push(idx);
            }
        }
    }

    /// Molen/Stege aus kiel.chart und Seezeichen als Kollisionshindernisse.
    fn load_obstacles(&mut self) {
        let mut segs = 0;
        if let Some(text) = region().find("chart").and_then(|p| std::fs::read_to_string(p).ok()) {
            for line in text.lines() {
                let f: Vec<&str> = line.split('|').collect();
                if f.len() < 3 || f[0] != "L" || !matches!(f[1], "pier" | "breakwater" | "groyne" | "quay") {
                    continue;
                }
                let v: Vec<f64> = f[2].split_whitespace().filter_map(|s| s.parse().ok()).collect();
                let pts: Vec<Vec2> = v
                    .chunks_exact(2)
                    .map(|c| {
                        let (x, z) = geo::latlon_to_local(c[0], c[1]);
                        Vec2::new(x, z)
                    })
                    .collect();
                let r = if f[1] == "breakwater" { 3.0 } else { 1.5 };
                // Begehbar: Holzsteg 3 m breit, 1 m ueber Wasser; Mole 6 m, 2 m; Buhne 2 m, 0,6 m; Kai 4 m, 1,2 m
                let (kind, half, deck) = match f[1] {
                    "breakwater" => ("breakwater", 3.0, 2.0),
                    "groyne" => ("groyne", 1.0, 0.6),
                    "quay" => ("quay", 2.0, 1.2),
                    _ => ("pier", 1.5, 1.0),
                };
                // geschlossener Weg = Flaeche (Plattform, breiter Steg): Deck ausfuellen
                if pts.len() >= 4 && pts[0].distance(pts[pts.len() - 1]) < 0.5 {
                    let c = pts.iter().copied().sum::<Vec2>() / pts.len() as f32;
                    let area_deck = deck + self.water_level(c.x, c.y);
                    self.add_area(pts.clone(), area_deck, kind);
                }
                for w in pts.windows(2) {
                    self.add_obstacle(w[0], w[1], r);
                    let m = (w[0] + w[1]) * 0.5;
                    let deck = deck + self.water_level(m.x, m.y);
                    self.add_walkway(Walkway { a: w[0], b: w[1], half, deck, kind });
                    segs += 1;
                }
            }
        }
        // Bruecken ueber Wasser: begehbar, Deck zwischen den Gelaendehoehen der Enden, mind. 3 m Durchfahrt
        let mut bridges = 0;
        if let Some(text) = region().find("chart").and_then(|p| std::fs::read_to_string(p).ok()) {
            for line in text.lines() {
                let f: Vec<&str> = line.splitn(3, '|').collect();
                if f.len() < 3 || f[0] != "R" {
                    continue;
                }
                let v: Vec<f64> = f[2].split_whitespace().filter_map(|s| s.parse().ok()).collect();
                let pts: Vec<Vec2> = v
                    .chunks_exact(2)
                    .map(|c| {
                        let (x, z) = geo::latlon_to_local(c[0], c[1]);
                        Vec2::new(x, z)
                    })
                    .collect();
                if pts.len() < 2 || !pts.iter().any(|p| self.signed_distance(p.x, p.y) < -2.0) {
                    continue;
                }
                let half = match f[1] {
                    "motorway" | "trunk" => 7.0,
                    "primary" | "secondary" | "tertiary" => 5.0,
                    "railway" => 3.5,
                    "footway" | "path" | "cycleway" | "pedestrian" | "steps" => 1.6,
                    _ => 3.5,
                };
                let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>().max(0.1);
                let h0 = self.ground_height(pts[0].x, pts[0].y).max(0.0) + 0.4;
                let h1 = self.ground_height(pts[pts.len() - 1].x, pts[pts.len() - 1].y).max(0.0) + 0.4;
                let mut run = 0.0;
                for w in pts.windows(2) {
                    let len = w[0].distance(w[1]);
                    let t = (run + len * 0.5) / total;
                    run += len;
                    let mid = (w[0] + w[1]) * 0.5;
                    let over_water = self.signed_distance(mid.x, mid.y) < 0.0;
                    let deck = h0 + (h1 - h0) * t;
                    let deck = if over_water { deck.max(self.water_level(mid.x, mid.y) + 3.0) } else { deck };
                    self.add_walkway(Walkway { a: w[0], b: w[1], half, deck, kind: "bridge" });
                }
                bridges += 1;
            }
        }
        self.connect_detached_walkways();
        let mut marks = 0;
        for d in crate::seamarks::load_data() {
            let r = match d.kind.as_str() {
                "mooring" => 0.5,
                k if k.starts_with("beacon_") => 0.6,
                k if k.starts_with("buoy_") => 1.2,
                "light_minor" | "light_major" => 1.5,
                _ => continue,
            };
            let (x, z) = geo::latlon_to_local(d.lat, d.lon);
            let p = Vec2::new(x, z);
            self.add_obstacle(p, p, r);
            marks += 1;
        }
        println!("Kollision: {segs} Molen-/Stegstuecke, {marks} Seezeichen; {bridges} Bruecken ueber Wasser");
    }

    /// Stege/Kais ohne Landverbindung (OSM-Luecke, Ponton ohne erfasste Gangway, grobe Kuestenlinie):
    /// zusammenhaengende Gruppen bilden; beruehrt keine das Ufer, bekommt sie einen Zugangssteg
    /// vom landnaechsten Punkt zum Ufer (bis 250 m). Molen/Buhnen duerfen frei im Wasser stehen.
    fn connect_detached_walkways(&mut self) {
        let n = self.walkways.len();
        let mut parent: Vec<usize> = (0..n).collect();
        fn find(p: &mut Vec<usize>, mut i: usize) -> usize {
            while p[i] != i {
                p[i] = p[p[i]];
                i = p[i];
            }
            i
        }
        let seg_dist = |a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2| -> f32 {
            let pd = |p: Vec2, a: Vec2, b: Vec2| {
                let d = b - a;
                let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
                p.distance(a + d * t)
            };
            let cross = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o);
            let (d1, d2) = (cross(a0, a1, b0), cross(a0, a1, b1));
            let (d3, d4) = (cross(b0, b1, a0), cross(b0, b1, a1));
            if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
                return 0.0;
            }
            pd(a0, b0, b1).min(pd(a1, b0, b1)).min(pd(b0, a0, a1)).min(pd(b1, a0, a1))
        };
        for i in 0..n {
            let wi = &self.walkways[i];
            let (lo, hi) = (wi.a.min(wi.b), wi.a.max(wi.b));
            let (i0, j0) = Self::hazard_key(lo.x - 10.0, lo.y - 10.0);
            let (i1, j1) = Self::hazard_key(hi.x + 10.0, hi.y + 10.0);
            let mut cand = Vec::new();
            for bi in i0..=i1 {
                for bj in j0..=j1 {
                    if let Some(l) = self.walkway_buckets.get(&(bi, bj)) {
                        cand.extend(l.iter().map(|&k| k as usize).filter(|&k| k > i));
                    }
                }
            }
            cand.sort_unstable();
            cand.dedup();
            for k in cand {
                let wk = &self.walkways[k];
                if seg_dist(wi.a, wi.b, wk.a, wk.b) < wi.half + wk.half + 1.0 {
                    let (ra, rb) = (find(&mut parent, i), find(&mut parent, k));
                    parent[ra] = rb;
                }
            }
        }
        // je Gruppe: beruehrt sie Land? sonst landnaechster Eckpunkt
        let mut groups: HashMap<usize, (bool, bool, Vec2, f32)> = HashMap::new();
        for i in 0..n {
            let r = find(&mut parent, i);
            let w = &self.walkways[i];
            let needs = matches!(w.kind, "pier" | "quay");
            let land = w.kind == "bridge"
                || (0..=4).any(|k| {
                    let p = w.a.lerp(w.b, k as f32 / 4.0);
                    self.signed_distance(p.x, p.y) > -w.half - 1.0
                });
            let e = groups.entry(r).or_insert((false, false, Vec2::ZERO, f32::MIN));
            e.0 |= land;
            e.1 |= needs;
            for p in [w.a, w.b] {
                let d = self.signed_distance(p.x, p.y);
                if d > e.3 {
                    e.2 = p;
                    e.3 = d;
                }
            }
        }
        let (mut joined, mut left) = (0, 0);
        let mut drop = std::collections::HashSet::new();
        for (root, (land, needs, p, _)) in groups {
            if land || !needs {
                continue;
            }
            // dem Gradienten der Abstandsfunktion zum Ufer folgen
            let mut q = p;
            let mut ok = false;
            for _ in 0..40 {
                let d = self.signed_distance(q.x, q.y);
                if d > 2.0 {
                    ok = true;
                    break;
                }
                let e = 5.0;
                let g = Vec2::new(
                    self.signed_distance(q.x + e, q.y) - self.signed_distance(q.x - e, q.y),
                    self.signed_distance(q.x, q.y + e) - self.signed_distance(q.x, q.y - e),
                );
                if g.length() < 1e-4 {
                    break;
                }
                q += g.normalize() * (-d).max(0.0).mul_add(0.8, 3.0).min(40.0);
                if q.distance(p) > 250.0 {
                    break;
                }
            }
            if !ok || q.distance(p) > 250.0 {
                // flache Abstandsfunktion (Teich, Rand): Ufer ringweise suchen
                'ring: for r in (5..=250).step_by(5) {
                    let r = r as f32;
                    let steps = (r * 0.5).max(16.0) as usize;
                    for k in 0..steps {
                        let a = k as f32 / steps as f32 * std::f32::consts::TAU;
                        let c = p + Vec2::new(a.cos(), a.sin()) * r;
                        if self.signed_distance(c.x, c.y) > 2.0 && self.ground_height(c.x, c.y) > self.water_level(c.x, c.y) {
                            q = c;
                            ok = true;
                            break 'ring;
                        }
                    }
                }
            }
            if ok && q.distance(p) <= 250.0 {
                let m = (p + q) * 0.5;
                let deck = 1.0 + self.water_level(m.x, m.y);
                self.add_obstacle(p, q, 1.0);
                self.add_walkway(Walkway { a: p, b: q, half: 1.0, deck, kind: "pier" });
                joined += 1;
            } else {
                left += 1;
                drop.insert(root);
                if std::env::var("MARITIM_WALK_DEBUG").is_ok() {
                    let (la, lo) = geo::local_to_latlon(p.x, p.y);
                    println!("  Steg frei im Wasser: {la:.5}, {lo:.5} (Ufer {:.0} m)", -self.signed_distance(p.x, p.y));
                }
            }
        }
        // ohne erreichbares Ufer (ausserhalb der Daten): nicht zeichnen statt frei schwebend.
        // Kleine Plattformen (Leuchtturm, Dalben) bleiben: die stehen wirklich frei im Wasser.
        let mut ext: HashMap<usize, (Vec2, Vec2)> = HashMap::new();
        for i in 0..n {
            let r = find(&mut parent, i);
            let w = &self.walkways[i];
            let e = ext.entry(r).or_insert((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)));
            e.0 = e.0.min(w.a.min(w.b));
            e.1 = e.1.max(w.a.max(w.b));
        }
        drop.retain(|r| ext.get(r).is_some_and(|(lo, hi)| (*hi - *lo).max_element() > 60.0));
        let mut hidden_pts = Vec::new();
        for i in 0..n {
            if drop.contains(&find(&mut parent, i)) {
                self.walkways[i].half = 0.0;
                hidden_pts.push(self.walkways[i].a);
            }
        }
        // zugehoerige Flaechen ebenfalls ausblenden
        for area in &mut self.walk_areas {
            if hidden_pts.iter().any(|p| p.distance(area.0[0]) < 0.01) {
                area.2 = "hidden";
            }
        }
        println!("Stege ohne Landverbindung: {joined} mit Zugangssteg verbunden, {left} ohne Ufer ausgeblendet");
    }

    /// Eindringen in ein Hindernis: (Richtung nach aussen, Tiefe in m) - das tiefste.
    fn add_walkway(&mut self, w: Walkway) {
        let idx = self.walkways.len() as u32;
        let (lo, hi) = (w.a.min(w.b) - Vec2::splat(w.half), w.a.max(w.b) + Vec2::splat(w.half));
        let (i0, j0) = Self::hazard_key(lo.x, lo.y);
        let (i1, j1) = Self::hazard_key(hi.x, hi.y);
        self.walkways.push(w);
        if (i1 - i0 + 1) * (j1 - j0 + 1) > 4000 {
            return;
        }
        for i in i0..=i1 {
            for j in j0..=j1 {
                self.walkway_buckets.entry((i, j)).or_default().push(idx);
            }
        }
    }

    /// Uferstreifen berechnen und begehbar/fest machen (Boote prallen an der Kaimauer ab).
    fn add_shore(&mut self) {
        let shore = crate::shore::build(self);
        for q in &shore.quads {
            let poly = vec![Vec2::new(q.a.x, q.a.z), Vec2::new(q.b.x, q.b.z), Vec2::new(q.bi.x, q.bi.z), Vec2::new(q.ai.x, q.ai.z)];
            self.add_area(poly, q.a.y, if q.hard { "shore" } else { "land" });
            let (a, b) = (Vec2::new(q.a.x, q.a.z), Vec2::new(q.b.x, q.b.z));
            let m = (a + b) * 0.5;
            if self.signed_distance(m.x, m.y) < 3.0 {
                self.add_obstacle(a, b, 1.0);
            }
        }
        self.shore = shore;
    }

    /// Liegt ein Steg/Kai/eine Mole naeher als r Meter?
    pub fn walkway_near(&self, p: Vec2, r: f32) -> bool {
        let (i0, j0) = Self::hazard_key(p.x - r, p.y - r);
        let (i1, j1) = Self::hazard_key(p.x + r, p.y + r);
        for i in i0..=i1 {
            for j in j0..=j1 {
                let Some(list) = self.walkway_buckets.get(&(i, j)) else { continue };
                for &k in list {
                    let w = &self.walkways[k as usize];
                    if w.half <= 0.0 || w.kind == "bridge" {
                        continue;
                    }
                    let ab = w.b - w.a;
                    let t = if ab.length_squared() > 1e-6 { ((p - w.a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
                    if p.distance(w.a + ab * t) <= r + w.half {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn add_area(&mut self, poly: Vec<Vec2>, deck: f32, kind: &'static str) {
        let idx = self.walk_areas.len() as u32;
        let lo = poly.iter().fold(Vec2::splat(f32::MAX), |m, p| m.min(*p));
        let hi = poly.iter().fold(Vec2::splat(f32::MIN), |m, p| m.max(*p));
        let (i0, j0) = Self::hazard_key(lo.x, lo.y);
        let (i1, j1) = Self::hazard_key(hi.x, hi.y);
        self.walk_areas.push((poly, deck, kind));
        if (i1 - i0 + 1) * (j1 - j0 + 1) > 4000 {
            return;
        }
        for i in i0..=i1 {
            for j in j0..=j1 {
                self.area_buckets.entry((i, j)).or_default().push(idx);
            }
        }
    }

    /// Liegt (x, z) auf einer Steg-/Plattformflaeche? Dann deren Oberkante.
    fn area_deck(&self, p: Vec2) -> Option<f32> {
        let list = self.area_buckets.get(&Self::hazard_key(p.x, p.y))?;
        let mut best: Option<f32> = None;
        for &i in list {
            let (poly, deck, kind) = &self.walk_areas[i as usize];
            if *kind == "hidden" {
                continue;
            }
            let mut inside = false;
            let mut j = poly.len() - 1;
            for k in 0..poly.len() {
                let (a, b) = (poly[k], poly[j]);
                if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                    inside = !inside;
                }
                j = k;
            }
            if inside {
                best = Some(best.map_or(*deck, |b: f32| b.max(*deck)));
            }
        }
        best
    }

    /// Oberkante eines Stegs/einer Mole an der Stelle (x, z), falls dort einer ist.
    pub fn deck_height(&self, x: f32, z: f32) -> Option<f32> {
        let p = Vec2::new(x, z);
        let area = self.area_deck(p);
        let Some(list) = self.walkway_buckets.get(&Self::hazard_key(x, z)) else {
            return area;
        };
        let mut best: Option<f32> = area;
        for &i in list {
            let w = &self.walkways[i as usize];
            let ab = w.b - w.a;
            let t = if ab.length_squared() > 1e-6 { ((p - w.a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
            if p.distance(w.a + ab * t) <= w.half {
                best = Some(best.map_or(w.deck, |b| b.max(w.deck)));
            }
        }
        best
    }

    /// Hoehe des gezeichneten Gelaendenetzes (30-m-Raster wie spawn_terrain, bilinear). Am Ufer zieht
    /// das grobe Netz den Hang ueber flaches Wasser - zu Fuss zaehlt, was man sieht (FEHLER.md Nr. 39).
    pub fn rendered_height(&self, x: f32, z: f32) -> f32 {
        let fx = ((x - self.min.x) / MESH_STEP).max(0.0);
        let fz = ((z - self.min.y) / MESH_STEP).max(0.0);
        let (i, j) = (fx.floor(), fz.floor());
        let (tx, tz) = (fx - i, fz - j);
        let g = |i: f32, j: f32| self.ground_height(self.min.x + i * MESH_STEP, self.min.y + j * MESH_STEP);
        let a = g(i, j) * (1.0 - tx) + g(i + 1.0, j) * tx;
        let b = g(i, j + 1.0) * (1.0 - tx) + g(i + 1.0, j + 1.0) * tx;
        a * (1.0 - tz) + b * tz
    }

    /// Hoehe, auf der man zu Fuss steht (Steg oder Land), None = Wasser.
    pub fn walk_height(&self, x: f32, z: f32) -> Option<f32> {
        let deck = self.deck_height(x, z);
        let shown = self.rendered_height(x, z);
        // bis 0,5 m Wassertiefe kann man waten (Uferstreifen zwischen Stegende und Land)
        let lv = self.water_level(x, z);
        let ground = (self.signed_distance(x, z) > 0.0 || shown > lv - 0.5).then(|| shown.max(lv - 0.5));
        match (deck, ground) {
            (Some(d), Some(g)) => Some(d.max(g)),
            (d, g) => d.or(g),
        }
    }

    pub fn obstacle_push(&self, p: Vec2) -> Option<(Vec2, f32)> {
        let (ki, kj) = Self::hazard_key(p.x, p.y);
        let mut best: Option<(Vec2, f32)> = None;
        if let Some(list) = self.obstacle_buckets.get(&(ki, kj)) {
            for &i in list {
                let (a, b, r) = self.obstacles[i as usize];
                let ab = b - a;
                let t = if ab.length_squared() > 1e-6 {
                    ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let d = p - (a + ab * t);
                let dist = d.length();
                if dist < r {
                    let pen = r - dist;
                    if best.is_none_or(|(_, bp)| pen > bp) {
                        let n = if dist > 1e-4 { d / dist } else { Vec2::X };
                        best = Some((n, pen));
                    }
                }
            }
        }
        best
    }

    fn hazard_key(x: f32, z: f32) -> (i32, i32) {
        ((x / HAZARD_BUCKET).floor() as i32, (z / HAZARD_BUCKET).floor() as i32)
    }

    /// Gefahrenstellen aus den Seezeichen-Daten; Steine an Land werden ignoriert.
    fn load_hazards(&mut self) {
        for d in crate::seamarks::load_data() {
            let Some((top, radius)) = hazard_params(&d.kind, &d.category) else {
                continue;
            };
            let (x, z) = geo::latlon_to_local(d.lat, d.lon);
            // nur im Wasser (OSM-Steine liegen oft am Strand)
            if self.signed_distance(x, z) > -2.0 {
                continue;
            }
            let idx = self.hazards.len() as u32;
            self.hazards.push(Hazard { x, z, top, radius });
            self.hazard_buckets.entry(Self::hazard_key(x, z)).or_default().push(idx);
        }
        println!("{} Unterwasser-Gefahren geladen", self.hazards.len());
    }

    /// Hoechster harter Punkt: Meeresgrund oder Gefahrenstelle (fuer Rumpf, Lot, Alarm).
    pub fn hard_height(&self, x: f32, z: f32) -> f32 {
        let mut h = self.ground_height(x, z);
        let (ki, kj) = Self::hazard_key(x, z);
        for dj in -1..=1 {
            for di in -1..=1 {
                if let Some(list) = self.hazard_buckets.get(&(ki + di, kj + dj)) {
                    for &i in list {
                        let hz = &self.hazards[i as usize];
                        let (dx, dz) = (hz.x - x, hz.z - z);
                        if dx * dx + dz * dz < hz.radius * hz.radius {
                            h = h.max(hz.top);
                        }
                    }
                }
            }
        }
        h
    }

    /// Wassertiefe ueber dem hoechsten harten Punkt (Steine/Wracks eingerechnet).
    pub fn hard_depth(&self, x: f32, z: f32) -> f32 {
        self.water_level(x, z) - self.hard_height(x, z)
    }

    /// Abstand zur Kueste in Metern (positiv = Land), bilinear interpoliert.
    /// Flutfuellung der Wasserzellen ab dem Startpunkt (Spielursprung).
    fn compute_reach(&mut self) {
        let (w, h) = (self.w, self.h);
        self.reach = vec![false; w * h];
        let wet = |k: usize, sdf: &[f32]| sdf[k] < -5.0;
        let i0 = ((0.0 - self.min.x) / CELL).round() as i64;
        let j0 = ((0.0 - self.min.y) / CELL).round() as i64;
        if i0 < 0 || j0 < 0 || i0 >= w as i64 || j0 >= h as i64 {
            return;
        }
        // Startzelle: naechste nasse Zelle um den Ursprung
        let mut start = None;
        'search: for r in 0..20i64 {
            for dj in -r..=r {
                for di in -r..=r {
                    let (i, j) = (i0 + di, j0 + dj);
                    if i >= 0 && j >= 0 && i < w as i64 && j < h as i64 && wet(j as usize * w + i as usize, &self.sdf) {
                        start = Some(j as usize * w + i as usize);
                        break 'search;
                    }
                }
            }
        }
        let Some(k0) = start else {
            return;
        };
        let mut queue = VecDeque::from([k0]);
        self.reach[k0] = true;
        while let Some(k) = queue.pop_front() {
            let (i, j) = (k % w, k / w);
            for (ok, nk) in [(i > 0, k.wrapping_sub(1)), (i + 1 < w, k + 1), (j > 0, k.wrapping_sub(w)), (j + 1 < h, k + w)] {
                if ok && !self.reach[nk] && wet(nk, &self.sdf) {
                    self.reach[nk] = true;
                    queue.push_back(nk);
                }
            }
        }
    }

    /// Mit dem Boot vom Startpunkt aus erreichbar (gleiches zusammenhaengendes Gewaesser)?
    pub fn reachable(&self, x: f32, z: f32) -> bool {
        let i = ((x - self.min.x) / CELL).round();
        let j = ((z - self.min.y) / CELL).round();
        if i < 0.0 || j < 0.0 || i >= self.w as f32 || j >= self.h as f32 || self.reach.is_empty() {
            return false;
        }
        self.reach[j as usize * self.w + i as usize]
    }

    pub fn signed_distance(&self, x: f32, z: f32) -> f32 {
        let fx = (x - self.min.x) / CELL;
        let fz = (z - self.min.y) / CELL;
        if fx < 0.0 || fz < 0.0 || fx >= (self.w - 1) as f32 || fz >= (self.h - 1) as f32 {
            // ausserhalb der Daten: Meer offen, Binnengewaesser (See/Fluss) von Land umgeben (FEHLER.md Nr. 43)
            return if region().inland() { MAX_DIST } else { OUTSIDE };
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
    /// Wasserspiegel an der Stelle (0 = Bezug der Region; Fluesse mit Pegelraster abweichend).
    pub fn water_level(&self, x: f32, z: f32) -> f32 {
        self.level.as_ref().and_then(|g| g.sample(x, z)).unwrap_or(0.0)
    }

    /// Stroemung (m/s, Welt x/z): im Fluss bergab entlang des Pegelgefaelles, Staerke nach Neigung
    /// (Faktor 3500: 0,5 m/km -> 1,75 m/s, hoechstens 2,5 m/s), zum Ufer hin schwaecher. Ohne Pegel keine.
    pub fn current(&self, x: f32, z: f32) -> Vec2 {
        if self.level.is_none() {
            return Vec2::ZERO;
        }
        let d = self.signed_distance(x, z);
        if d >= 0.0 {
            return Vec2::ZERO;
        }
        let e = 60.0;
        let gx = (self.water_level(x + e, z) - self.water_level(x - e, z)) / (2.0 * e);
        let gz = (self.water_level(x, z + e) - self.water_level(x, z - e)) / (2.0 * e);
        let g = Vec2::new(gx, gz);
        let slope = g.length();
        if slope < 1e-6 {
            return Vec2::ZERO;
        }
        let speed = (slope * 3500.0).min(2.5) * smoothstep(0.0, 40.0, -d);
        -g / slope * speed
    }

    pub fn ground_height(&self, x: f32, z: f32) -> f32 {
        let d = self.signed_distance(x, z);
        // Tiefen und Uferprofil gelten relativ zum oertlichen Wasserspiegel (Fluss mit Gefaelle)
        let lv = self.water_level(x, z);
        // an Land: feines Copernicus-Modell bevorzugen
        if d >= 0.0 {
            if let Some(l) = self.land.as_ref().and_then(|g| g.sample(x, z)) {
                return l.max(lv + land_profile(d));
            }
        }
        match self.elev.as_ref().and_then(|g| g.sample(x, z)) {
            None => lv + terrain_height(d),
            Some(e) if d >= 0.0 => e.max(lv + land_profile(d)),
            Some(e) => lv + e.min(d * 0.02),
        }
    }

    /// Wassertiefe bei Normalnull (negativ = Land).
    pub fn depth(&self, x: f32, z: f32) -> f32 {
        self.water_level(x, z) - self.ground_height(x, z)
    }

    /// Wellen werden im Flachwasser und an der Kueste kleiner.
    pub fn wave_factor(&self, x: f32, z: f32) -> f32 {
        smoothstep(0.3, 6.0, self.depth(x, z))
    }

    /// Raster fuer den Wasser-Shader: Ursprung, Breite, Hoehe, Zellgroesse.
    pub fn grid_info(&self) -> (Vec2, usize, usize, f32) {
        (self.min, self.w, self.h, CELL)
    }

    pub fn extent(&self) -> Vec2 {
        Vec2::new((self.w - 1) as f32 * CELL, (self.h - 1) as f32 * CELL)
    }
}

/// Wasseroberflaeche inklusive Kuesteneinfluss (fuer Physik und Grafik).
pub fn water_height(ocean: &Ocean, coast: &Coast, x: f32, z: f32) -> f32 {
    coast.water_level(x, z) + ocean.height(x, z) * coast.wave_factor(x, z)
}

/// Wie `water_height`, aber ohne die Bug-/Heckwellen-Simulation (fuer Schiffe, die selbst Quelle sind).
pub fn water_height_base(ocean: &Ocean, coast: &Coast, x: f32, z: f32) -> f32 {
    coast.water_level(x, z) + ocean.base_height(x, z) * coast.wave_factor(x, z)
}

pub fn water_vertical_velocity(ocean: &Ocean, coast: &Coast, x: f32, z: f32) -> f32 {
    ocean.vertical_velocity(x, z) * coast.wave_factor(x, z)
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

/// Satellitenbild laden und Mipmaps erzeugen (sonst flimmert es in der Ferne).
fn load_satellite() -> Option<Image> {
    let path = region().find("sat")?;
    let started = std::time::Instant::now();
    // fuer die Ferne (nah: Luftbilder). Volle Groesse 2600 x 2900 (~40 MB mit Mipmaps);
    // Laptop: halbe Groesse (FEHLER.md Nr. 28), einstellbar mit MARITIM_SATELLIT=1400
    let max_px: u32 = std::env::var("MARITIM_SATELLIT").ok().and_then(|v| v.parse().ok()).unwrap_or(4096);
    let img = load_png_mipmapped(&path, max_px)?;
    println!(
        "Satellitenbild {}x{} geladen in {:.2} s",
        img.width(),
        img.height(),
        started.elapsed().as_secs_f32()
    );
    Some(img)
}

/// Bild auf halbe Breite/Hoehe verkleinern (2x2-Mittelwert, RGBA8).
fn downscale_half(img: &mut Image) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let Some(src) = img.data.as_ref() else {
        return;
    };
    let mut out = vec![0u8; nw * nh * 4];
    for y in 0..nh {
        let (y0, y1) = ((2 * y).min(h - 1), (2 * y + 1).min(h - 1));
        for x in 0..nw {
            let (x0, x1) = ((2 * x).min(w - 1), (2 * x + 1).min(w - 1));
            for c in 0..4 {
                let s = src[(y0 * w + x0) * 4 + c] as u32
                    + src[(y0 * w + x1) * 4 + c] as u32
                    + src[(y1 * w + x0) * 4 + c] as u32
                    + src[(y1 * w + x1) * 4 + c] as u32;
                out[(y * nw + x) * 4 + c] = ((s + 2) / 4) as u8;
            }
        }
    }
    img.data = Some(out);
    img.texture_descriptor.size.width = nw as u32;
    img.texture_descriptor.size.height = nh as u32;
}

/// PNG laden (RGBA8, sRGB), auf hoechstens `max_size` Pixel verkleinern,
/// mit Mipmaps und anisotroper Filterung.
fn load_png_mipmapped(path: &Path, max_size: u32) -> Option<Image> {
    use bevy::image::{
        CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType,
    };
    let bytes = std::fs::read(path).ok()?;
    let sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    let mut img = match Image::from_buffer(
        &bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        sampler,
        RenderAssetUsages::RENDER_WORLD,
    ) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("{} fehlerhaft: {e}", path.display());
            return None;
        }
    };
    if img.texture_descriptor.format.block_copy_size(None) != Some(4) {
        eprintln!("{}: unerwartetes Format {:?}", path.display(), img.texture_descriptor.format);
        return None;
    }
    while img.width().max(img.height()) > max_size {
        downscale_half(&mut img);
    }
    add_mipmaps(&mut img);
    Some(img)
}

/// Luftbild-Kachel (DOP20 Schleswig-Holstein) mit Lage in der Welt
struct DopTile {
    image: Handle<Image>,
    /// Sued, West, Nord, Ost (Grad)
    bbox: [f64; 4],
    /// Weltrechteck: x von..bis, z von (Nord)..bis (Sued)
    x0: f32,
    x1: f32,
    z0: f32,
    z1: f32,
}


fn load_dop_tiles(images: &mut Assets<Image>) -> Vec<DopTile> {
    let Some(index) = region().find("dop") else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(&index) else {
        return Vec::new();
    };
    let dir = index.parent().map(Path::to_path_buf).unwrap_or_default();
    let started = std::time::Instant::now();
    // Grafikspeicher (FEHLER.md Nr. 28/32): Standard 1024 px je 2-km-Kachel (~2 m/Pixel, Linux-PC
    // mit RTX 5060: ~1,5 GB Grafikspeicher gesamt); MARITIM_LUFTBILD=512 fuer schwache Rechner
    let max_px: u32 = std::env::var("MARITIM_LUFTBILD")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1024)
        .clamp(128, 1024);
    let mut tiles = Vec::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split('|').collect();
        if f.len() < 5 {
            continue;
        }
        let b: Vec<f64> = f[1..5].iter().filter_map(|v| v.parse().ok()).collect();
        if b.len() != 4 {
            continue;
        }
        let Some(img) = load_png_mipmapped(&dir.join(f[0]), max_px) else {
            continue;
        };
        let (x0, z1) = geo::latlon_to_local(b[0], b[1]);
        let (x1, z0) = geo::latlon_to_local(b[2], b[3]);
        tiles.push(DopTile {
            image: images.add(img),
            bbox: [b[0], b[1], b[2], b[3]],
            x0,
            x1,
            z0,
            z1,
        });
    }
    if !tiles.is_empty() {
        println!(
            "{} Luftbild-Kacheln (DOP20 SH) geladen in {:.2} s",
            tiles.len(),
            started.elapsed().as_secs_f32()
        );
    }
    tiles
}

/// Einfache Mipmap-Kette (2x2-Mittelwert) fuer ein RGBA8-Bild.
/// Mipmaps fuer RGBA8-Bilder (auch fuer selbst erzeugte Texturen: Fenster, Planken - ohne sie
/// flimmern sie in der Ferne und wirken grau).
pub fn add_mipmaps(img: &mut Image) {
    let (mut w, mut h) = (img.width() as usize, img.height() as usize);
    let Some(data) = img.data.as_mut() else {
        return;
    };
    let mut level = data.clone();
    let mut count = 1;
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            let (y0, y1) = ((2 * y).min(h - 1), (2 * y + 1).min(h - 1));
            for x in 0..nw {
                let (x0, x1) = ((2 * x).min(w - 1), (2 * x + 1).min(w - 1));
                for c in 0..4 {
                    let s = level[(y0 * w + x0) * 4 + c] as u32
                        + level[(y0 * w + x1) * 4 + c] as u32
                        + level[(y1 * w + x0) * 4 + c] as u32
                        + level[(y1 * w + x1) * 4 + c] as u32;
                    next[(y * nw + x) * 4 + c] = ((s + 2) / 4) as u8;
                }
            }
        }
        data.extend_from_slice(&next);
        level = next;
        (w, h) = (nw, nh);
        count += 1;
    }
    img.texture_descriptor.mip_level_count = count;
}

pub fn spawn_terrain(
    mut commands: Commands,
    coast: Res<Coast>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let satellite = load_satellite().map(|i| images.add(i));
    let [s_lat, w_lon, n_lat, e_lon] = region().bbox;
    let sat_uv = |x: f32, z: f32| {
        let (lat, lon) = geo::local_to_latlon(x, z);
        [
            ((lon - w_lon) / (e_lon - w_lon)) as f32,
            ((n_lat - lat) / (n_lat - s_lat)) as f32,
        ]
    };
    let white = Color::WHITE.to_linear().to_f32_array();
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
    let mut uvs = Vec::with_capacity(nx * nz);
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
            uvs.push(sat_uv(x, z));
            // mit Satellitenbild: Farbe kommt aus dem Bild (unter Wasser etwas Sand dazu)
            colors.push(match (&satellite, h < 0.0) {
                (Some(_), false) => white,
                (Some(_), true) => land_color(h),
                (None, _) => land_color(h),
            });
        }
    }
    // Gitterquadrate auf Luftbild-Kacheln verteilen (nach Mittelpunkt);
    // der Rest bekommt das Satellitenbild.
    let dop = load_dop_tiles(&mut images);
    let mut indices = Vec::with_capacity((nx - 1) * (nz - 1) * 6);
    let mut dop_quads: Vec<Vec<[u32; 4]>> = vec![Vec::new(); dop.len()];
    for j in 0..nz - 1 {
        for i in 0..nx - 1 {
            let a = (j * nx + i) as u32;
            let b = a + 1;
            let c = a + nx as u32;
            let d = c + 1;
            let cx = coast.min.x + (i as f32 + 0.5) * MESH_STEP;
            let cz = coast.min.y + (j as f32 + 0.5) * MESH_STEP;
            match dop.iter().position(|t| cx >= t.x0 && cx < t.x1 && cz >= t.z0 && cz < t.z1) {
                Some(k) => dop_quads[k].push([a, b, c, d]),
                None => indices.extend_from_slice(&[a, c, b, b, c, d]),
            }
        }
    }

    // je Luftbild-Kachel ein eigenes Mesh mit eigenen UV-Koordinaten
    for (tile, quads) in dop.iter().zip(&dop_quads) {
        if quads.is_empty() {
            continue;
        }
        let [s, w, n, e] = tile.bbox;
        let mut remap: HashMap<u32, u32> = HashMap::new();
        let (mut p, mut nrm, mut col, mut uv) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut idx = Vec::with_capacity(quads.len() * 6);
        for q in quads {
            let mut local = [0u32; 4];
            for (k, &g) in q.iter().enumerate() {
                local[k] = *remap.entry(g).or_insert_with(|| {
                    let v: [f32; 3] = positions[g as usize];
                    let (lat, lon) = geo::local_to_latlon(v[0], v[2]);
                    p.push(v);
                    nrm.push(normals[g as usize]);
                    col.push(colors[g as usize]);
                    uv.push([((lon - w) / (e - w)) as f32, ((n - lat) / (n - s)) as f32]);
                    (p.len() - 1) as u32
                });
            }
            let [a, b, c, d] = local;
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(idx));
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                // Luftbilder sind heller als das Satellitenmosaik: kaum aufhellen
                base_color: Color::srgb(0.95, 0.95, 0.95),
                base_color_texture: Some(tile.image.clone()),
                perceptual_roughness: 0.95,
                ..default()
            })),
            Transform::default(),
        ));
    }

    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices));

    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            // Sentinel-2 cloudless ist an Land etwa halb so hell wie die DOP-Luftbilder (gemessen 26.11.)
            base_color: if satellite.is_some() { Color::srgb(1.75, 1.75, 1.7) } else { Color::WHITE },
            base_color_texture: satellite,
            perceptual_roughness: 0.95,
            ..default()
        })),
        Transform::default(),
    ));
}

/// Ferne rund um die Region (Copernicus ~90 m + Satellitenbild, tools/region_bauen.py): grobes Gelaende
/// bis 20 km hinter den Rand, damit die Welt nicht am Ausschnitt aufhoert. Quadrate, die ganz im
/// Hauptgelaende liegen, werden weggelassen; am Rand ueberlappen beide (Ferne 1 m tiefer, kein Spalt).
pub fn spawn_far_terrain(
    mut commands: Commands,
    coast: Res<Coast>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let r = region();
    let Some(grid) = r.find("fern").and_then(|p| ElevationGrid::load(&p).map_err(|e| eprintln!("Ferne: {e}")).ok())
    else {
        return;
    };
    let started = std::time::Instant::now();
    let image = r.find("fern_sat").and_then(|p| load_png_mipmapped(&p, 4096)).map(|i| images.add(i));
    let (w, h) = (grid.w, grid.h);
    // Hauptgelaende (etwas verkleinert): dort keine Ferne
    let inner_min = coast.min + Vec2::splat(grid.dx.abs().max(grid.dz.abs()));
    let inner_max = coast.min + coast.extent() - Vec2::splat(grid.dx.abs().max(grid.dz.abs()));
    let at = |i: usize, j: usize| -> Vec3 {
        let v = grid.vals[j * w + i];
        let y = if v.is_finite() { v.max(-3.0) } else { -3.0 } - 1.0;
        Vec3::new(grid.x0 + i as f32 * grid.dx, y, grid.z0 + j as f32 * grid.dz)
    };
    let mut pos = Vec::with_capacity(w * h);
    let mut nrm = Vec::with_capacity(w * h);
    let mut uv = Vec::with_capacity(w * h);
    for j in 0..h {
        for i in 0..w {
            let p = at(i, j);
            let l = at(i.saturating_sub(1), j);
            let rr = at((i + 1).min(w - 1), j);
            let u = at(i, j.saturating_sub(1));
            let d = at(i, (j + 1).min(h - 1));
            let n = (d - u).cross(rr - l).normalize_or(Vec3::Y);
            pos.push(p.to_array());
            nrm.push(if n.y < 0.0 { (-n).to_array() } else { n.to_array() });
            uv.push([(i as f32 + 0.5) / w as f32, (j as f32 + 0.5) / h as f32]);
        }
    }
    let mut idx = Vec::with_capacity(w * h * 6);
    for j in 0..h - 1 {
        for i in 0..w - 1 {
            let a = at(i, j);
            let d = at(i + 1, j + 1);
            let (lo, hi) = (a.xz().min(d.xz()), a.xz().max(d.xz()));
            if lo.x >= inner_min.x && hi.x <= inner_max.x && lo.y >= inner_min.y && hi.y <= inner_max.y {
                continue;
            }
            let a = (j * w + i) as u32;
            let b = a + 1;
            let c = a + w as u32;
            let d = c + 1;
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let n_tris = idx.len() / 3;
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx));
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: if image.is_some() { Color::srgb(1.75, 1.75, 1.7) } else { Color::srgb(0.45, 0.55, 0.35) },
            base_color_texture: image,
            perceptual_roughness: 0.95,
            ..default()
        })),
        Transform::default(),
    ));
    println!("Ferne {w} x {h}, {n_tris} Dreiecke in {:.2} s", started.elapsed().as_secs_f32());
}
