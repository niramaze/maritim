//! Gebaeude aus OpenStreetMap (Grundriss + Hoehe): Waende mit Fensterreihen (Textur in Metern,
//! 3 m je Stockwerk), Wohnhaeuser mit Satteldach (First entlang der laengsten Seite), sonst Flachdach.
//!
//! Daten: assets/coast/kiel.world (tools/fetch_buildings.py), (c) OpenStreetMap-Mitwirkende, ODbL.
//! Viele zehntausend Gebaeude: darum je 500-m-Kachel ein einziges Mesh,
//! weit entfernte Kacheln werden ausgeblendet (VisibilityRange).

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::view::VisibilityRange;

use crate::coast::Coast;
use crate::geo;


const CHUNK: f32 = 500.0;
/// Gebaeude kleiner als das (m^2) werden weggelassen (Schuppen, Garagen)
const MIN_AREA: f32 = 12.0;
/// So tief reichen die Waende in den Boden (Gelaende ist grob, nichts soll schweben)
const SINK: f32 = 8.0;
const VIEW_DISTANCE: f32 = 5000.0;

#[derive(Default)]
struct MeshData {
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    colour: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    index: Vec<u32>,
}

impl MeshData {
    fn vertex_uv(&mut self, p: Vec3, n: Vec3, c: [f32; 4], uv: [f32; 2]) -> u32 {
        self.pos.push(p.to_array());
        self.normal.push(n.to_array());
        self.colour.push(c);
        self.uv.push(uv);
        (self.pos.len() - 1) as u32
    }
}

/// Grundrisse fuer die Kollision zu Fuss (walk.rs): Polygone in 50-m-Zellen
#[derive(Resource, Default)]
pub struct Footprints {
    polys: Vec<Vec<Vec2>>,
    cells: HashMap<(i32, i32), Vec<u32>>,
}

const FP_CELL: f32 = 50.0;

impl Footprints {
    fn add(&mut self, pts: &[Vec2]) {
        let idx = self.polys.len() as u32;
        let lo = pts.iter().copied().reduce(Vec2::min).unwrap_or_default();
        let hi = pts.iter().copied().reduce(Vec2::max).unwrap_or_default();
        let (i0, j0) = ((lo.x / FP_CELL).floor() as i32, (lo.y / FP_CELL).floor() as i32);
        let (i1, j1) = ((hi.x / FP_CELL).floor() as i32, (hi.y / FP_CELL).floor() as i32);
        if (i1 - i0 + 1) * (j1 - j0 + 1) > 400 {
            return;
        }
        self.polys.push(pts.to_vec());
        for i in i0..=i1 {
            for j in j0..=j1 {
                self.cells.entry((i, j)).or_default().push(idx);
            }
        }
    }

    /// Liegt (x, z) in einem Gebaeude (mit kleinem Rand)?
    pub fn inside(&self, x: f32, z: f32) -> bool {
        let key = ((x / FP_CELL).floor() as i32, (z / FP_CELL).floor() as i32);
        let Some(list) = self.cells.get(&key) else {
            return false;
        };
        list.iter().any(|&i| {
            let poly = &self.polys[i as usize];
            let mut inside = false;
            let mut j = poly.len() - 1;
            for k in 0..poly.len() {
                let (a, b) = (poly[k], poly[j]);
                if (a.y > z) != (b.y > z) && x < (b.x - a.x) * (z - a.y) / (b.y - a.y + 1e-9) + a.x {
                    inside = !inside;
                }
                j = k;
            }
            inside
        })
    }
}

/// Stockwerkshoehe = Kachelgroesse der Fenstertextur (m)
const STOREY: f32 = 3.0;
/// Material der Hauswaende (fuer das Licht in den Fenstern nachts)
#[derive(Resource)]
pub struct WindowLights(Vec<Handle<StandardMaterial>>);

/// Nachts leuchten die Fenster (Emission ueber die Leuchtmaske), tagsueber nicht.
pub fn window_lights(
    daytime: Res<crate::daynight::DayTime>,
    lights: Option<Res<WindowLights>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(l) = lights else {
        return;
    };
    let el = daytime.sun_elevation_deg();
    let k = crate::ocean::smoothstep(4.0, -6.0, el);
    let want = LinearRgba::rgb(1.0, 0.85, 0.6) * (4.0 * k);
    for h in &l.0 {
        if materials.get(h).is_some_and(|m| m.emissive != want) {
            if let Some(m) = materials.get_mut(h) {
                m.emissive = want;
            }
        }
    }
}

/// Kleinstes umschliessendes Rechteck (Kantenrichtungen probieren): (Mitte, Achse lang, halbe Laenge, halbe Breite)
fn oriented_box(pts: &[Vec2]) -> (Vec2, Vec2, f32, f32) {
    let mut best = (Vec2::ZERO, Vec2::X, 0.0, 0.0, f32::MAX);
    for i in 0..pts.len() {
        let d = (pts[(i + 1) % pts.len()] - pts[i]).normalize_or_zero();
        if d == Vec2::ZERO {
            continue;
        }
        let n = Vec2::new(-d.y, d.x);
        let (mut u0, mut u1, mut v0, mut v1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in pts {
            let (u, v) = (p.dot(d), p.dot(n));
            u0 = u0.min(u);
            u1 = u1.max(u);
            v0 = v0.min(v);
            v1 = v1.max(v);
        }
        let area = (u1 - u0) * (v1 - v0);
        if area < best.4 {
            let c = d * (u0 + u1) * 0.5 + n * (v0 + v1) * 0.5;
            best = (c, d, (u1 - u0) * 0.5, (v1 - v0) * 0.5, area);
        }
    }
    let (c, d, hu, hv, _) = best;
    if hu >= hv {
        (c, d, hu, hv)
    } else {
        (c, Vec2::new(-d.y, d.x), hv, hu)
    }
}

/// Wohnhaus-artig (bekommt Satteldach)?
fn pitched(kind: &str, height: f32, area: f32, n: usize) -> bool {
    matches!(
        kind,
        "house" | "detached" | "semidetached_house" | "terrace" | "residential" | "yes" | "bungalow" | "farm"
            | "farm_auxiliary" | "barn" | "church" | "chapel" | "apartments" | "cabin" | "boathouse"
    ) && height < 14.0
        && area < 600.0
        && n <= 16
}

fn windowless(kind: &str) -> bool {
    matches!(kind, "industrial" | "warehouse" | "hangar" | "roof" | "garage" | "garages" | "shed" | "hut" | "carport" | "barn" | "farm_auxiliary" | "silo" | "storage_tank")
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
fn colours(kind: &str, height: f32, seed: u32) -> ([f32; 4], [f32; 4], bool) {
    let v = ((seed.wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0 - 0.5) * 0.12;
    let (wall, roof) = match kind {
        "industrial" | "warehouse" | "hangar" | "roof" => ((0.62, 0.63, 0.62), (0.45, 0.46, 0.47)),
        "church" | "cathedral" | "chapel" => ((0.55, 0.30, 0.22), (0.30, 0.34, 0.32)),
        "commercial" | "office" | "retail" | "university" | "hospital" | "school" => {
            ((0.78, 0.76, 0.72), (0.40, 0.40, 0.41))
        }
        "lighthouse" => ((0.92, 0.92, 0.9), (0.6, 0.12, 0.1)),
        _ if height < 11.0 => {
            // Wohnhaeuser: im Norden (Kiel, Nordsee/Ostsee) oft Klinker, im Sueden (Alpen, Mittelmeer)
            // heller Putz mit Ziegeldach
            let north = crate::region::region().origin_lat > 53.0;
            match (north, seed % 5) {
                (true, 0 | 1) => ((0.86, 0.83, 0.76), (0.42, 0.20, 0.16)),
                (true, _) => ((0.58, 0.30, 0.22), (0.30, 0.22, 0.20)),
                (false, 0) => ((0.93, 0.88, 0.76), (0.55, 0.25, 0.16)),
                (false, 1) => ((0.88, 0.86, 0.82), (0.36, 0.30, 0.28)),
                (false, 2) => ((0.95, 0.93, 0.88), (0.62, 0.30, 0.18)),
                (false, _) => ((0.90, 0.84, 0.72), (0.50, 0.22, 0.15)),
            }
        }
        _ => ((0.80, 0.78, 0.74), (0.38, 0.38, 0.40)),
    };
    // Klinker: Farbe steckt in der Textur (Steine/Fugen), Vertex-Farbe nur leichte Toenung
    let brick = wall.0 > wall.1 * 1.5 && wall.0 < 0.7;
    let wall_c = if brick { srgb(1.0 + v, 0.97 + v, 0.95 + v) } else { srgb(wall.0 + v, wall.1 + v, wall.2 + v) };
    (wall_c, srgb(roof.0 + v * 0.5, roof.1 + v * 0.5, roof.2 + v * 0.5), brick)
}

pub fn spawn_buildings(
    mut commands: Commands,
    coast: Res<Coast>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    // Fehlersuche: ohne Gebaeude starten
    if std::env::var("MARITIM_OHNE_GEBAEUDE").is_ok() {
        return;
    }
    let Some(path) = crate::region::region().find("world") else {
        eprintln!("{} fehlt - keine Gebaeude", crate::region::region().file("world"));
        return;
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let started = std::time::Instant::now();
    // je Kachel: Putzwaende, Klinkerwaende, Hallenwaende (Blech), Ziegeldaecher, Flachdaecher
    let mut chunks: HashMap<(i32, i32), [MeshData; 5]> = HashMap::new();
    let mut footprints = Footprints::default();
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

        footprints.add(&pts);
        let key = ((centre.x / CHUNK).floor() as i32, (centre.y / CHUNK).floor() as i32);
        let set = chunks.entry(key).or_default();
        let (wall_c, roof_c, brick) = colours(kind, height, count);
        let gable = pitched(kind, height, area.abs(), pts.len());
        let plain = windowless(kind);
        let [plaster_m, brick_m, clad_m, tiles_m, flat_m] = set;
        let m = if plain { clad_m } else if brick { brick_m } else { plaster_m };
        let obb = oriented_box(&pts);
        // Dachhoehe: ~38 Grad ueber die kurze Seite, hoechstens 45 % der Gebaeudehoehe
        let roof_h = if gable { (obb.3 * 0.78).min(height * 0.45).max(1.0) } else { 0.0 };
        let eave = top - roof_h;
        let mut run = 0.0f32;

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
            // UV in Stockwerken ab Gebaeudesockel: Fensterreihen stehen auf jedem Geschoss
            let len = d.length();
            // je Gebaeude anderer Versatz: Muster der beleuchteten Fenster wiederholt sich nicht sichtbar
            let off = (count % 4) as f32 * STOREY;
            // Blech: u, v in Metern; Fassade: Kachel 12 x 6 m ab Traufe (Fensterraster passt zu den Geschossen)
            let uv = |u: f32, y: f32| {
                if plain {
                    [u, top - y]
                } else {
                    [(u + off) / crate::facades::FACADE_W, (eave - y) / crate::facades::FACADE_H]
                }
            };
            let wall_top = if gable { eave } else { top };
            let i0 = m.vertex_uv(Vec3::new(a.x, bottom, a.y), nrm, wall_c, uv(run, bottom));
            let i1 = m.vertex_uv(Vec3::new(b.x, bottom, b.y), nrm, wall_c, uv(run + len, bottom));
            let i2 = m.vertex_uv(Vec3::new(b.x, wall_top, b.y), nrm, wall_c, uv(run + len, wall_top));
            let i3 = m.vertex_uv(Vec3::new(a.x, wall_top, a.y), nrm, wall_c, uv(run, wall_top));
            m.index.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
            run += len;
        }
        if gable {
            // Satteldach ueber dem umschliessenden Rechteck, 0,4 m Ueberstand
            let (c, du, hu, hv) = obb;
            let dv = Vec2::new(-du.y, du.x);
            let (hu, hv) = (hu + 0.4, hv + 0.4);
            let at = |u: f32, v: f32, y: f32| {
                let p = c + du * u + dv * v;
                Vec3::new(p.x, y, p.y)
            };
            let drop = 0.4 * roof_h / (hv - 0.4).max(0.5); // Ueberstand senkt die Traufe etwas
            let (e, rr) = (eave - drop, top);
            let slope_n = |side: f32| {
                let n2 = dv * side;
                Vec3::new(n2.x * roof_h, hv, n2.y * roof_h).normalize()
            };
            for side in [-1.0f32, 1.0] {
                let n = slope_n(side);
                let q = [at(-hu, side * hv, e), at(hu, side * hv, e), at(hu, 0.0, rr), at(-hu, 0.0, rr)];
                // UV in Metern: u entlang First, v von der Traufe zum First (Ziegelreihen)
                let slope = (hv * hv + (rr - e) * (rr - e)).sqrt();
                let uvs = [[0.0, slope], [2.0 * hu, slope], [2.0 * hu, 0.0], [0.0, 0.0]];
                let ids: Vec<u32> = q.iter().zip(uvs).map(|(p, uv)| tiles_m.vertex_uv(*p, n, roof_c, uv)).collect();
                // Umlaufsinn so, dass die Vorderseite nach aussen zeigt (doppelseitig: sonst falsches Licht)
                if (q[1] - q[0]).cross(q[2] - q[0]).dot(n) > 0.0 {
                    tiles_m.index.extend_from_slice(&[ids[0], ids[1], ids[2], ids[0], ids[2], ids[3]]);
                } else {
                    tiles_m.index.extend_from_slice(&[ids[0], ids[2], ids[1], ids[0], ids[3], ids[2]]);
                }
            }
            // Giebeldreiecke in Wandfarbe
            for end in [-1.0f32, 1.0] {
                let n3 = Vec3::new(du.x * end, 0.0, du.y * end);
                let tri = [at(end * (hu - 0.4), -hv + 0.4, eave), at(end * (hu - 0.4), hv - 0.4, eave), at(end * (hu - 0.4), 0.0, rr)];
                let ids: Vec<u32> = tri
                    .iter()
                    .map(|p| {
                        let u = Vec2::new(p.x, p.z).dot(dv);
                        let uv = if plain { [u, top - p.y] } else { [u / crate::facades::FACADE_W, (eave - p.y) / crate::facades::FACADE_H] };
                        m.vertex_uv(*p, n3, wall_c, uv)
                    })
                    .collect();
                m.index.extend_from_slice(&[ids[0], ids[1], ids[2]]);
            }
        } else {
            // Flachdach
            let first = flat_m.pos.len() as u32;
            for p in &pts {
                flat_m.vertex_uv(Vec3::new(p.x, top, p.y), Vec3::Y, roof_c, [p.x, p.y]);
            }
            for t in triangulate(&pts) {
                flat_m.index.extend_from_slice(&[first + t[0] as u32, first + t[1] as u32, first + t[2] as u32]);
            }
        }
        count += 1;
    }

    let fac = crate::facades::facades(&mut images);
    let facade_mat = |t: &crate::textures::TexSet| StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(t.color.clone()),
        normal_map_texture: Some(t.normal.clone()),
        emissive_texture: Some(fac.glow.clone()),
        emissive: LinearRgba::BLACK,
        metallic_roughness_texture: Some(fac.mr.clone()),
        metallic: 1.0,
        perceptual_roughness: 1.0,
        cull_mode: None,
        double_sided: true,
        ..default()
    };
    let plaster_mat = materials.add(facade_mat(&fac.plaster));
    let brick_mat = materials.add(facade_mat(&fac.brick));
    let clad_tex = crate::facades::cladding(&mut images);
    let tiles_tex = crate::facades::roof_tiles(&mut images);
    let flat_tex = crate::facades::flat_roof(&mut images);
    let mut double = |t: &crate::textures::TexSet, rough: f32| {
        let mut m = t.material(rough);
        m.double_sided = true;
        materials.add(m)
    };
    let clad_mat = double(&clad_tex, 0.5);
    let tiles_mat = double(&tiles_tex, 0.75);
    let flat_mat = double(&flat_tex, 0.9);
    let mut verts = 0;
    let mats = [plaster_mat.clone(), brick_mat.clone(), clad_mat, tiles_mat, flat_mat];
    let parts = chunks.into_values().flat_map(|set| set.into_iter().zip(mats.clone()));
    for (m, material) in parts {
        if m.index.is_empty() {
            continue;
        }
        verts += m.pos.len();
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, m.colour)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, m.uv)
            .with_inserted_indices(Indices::U32(m.index));
        crate::textures::fast_tangents(&mut mesh);
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material),
            Transform::default(),
            VisibilityRange {
                start_margin: 0.0..0.0,
                end_margin: VIEW_DISTANCE..VIEW_DISTANCE + 500.0,
                use_aabb: true,
            },
        ));
    }
    commands.insert_resource(footprints);
    commands.insert_resource(WindowLights(vec![plaster_mat, brick_mat]));
    println!(
        "{count} Gebaeude ({skipped} ausgelassen), {verts} Eckpunkte, in {:.2} s",
        started.elapsed().as_secs_f32()
    );
}
