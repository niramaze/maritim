//! Exakter Uferstreifen entlang der echten OSM-Kuestenlinie.
//!
//! Das Gelaende ist ein 30-m-Raster (Abstandsfeld 25 m). Schmale Molen, Kaizungen und
//! Hafenbecken-Kanten (oft nur 10-20 m breit) gehen darin verloren: Gebaeude stehen dann im
//! Wasser, Stege enden im Nichts. Hier wird entlang jeder Kuestenlinie ein Band zur Landseite
//! gelegt - genau bis zur gegenueberliegenden Kueste (Mitte), hoechstens 30 m - mit
//! senkrechter Kaimauer zum Wasser. Das Band ist begehbar und fuer Boote ein Hindernis.
//!
//! Nur wo noetig: an Kais/Haefen (harte Kante) und wo das Raster das Land verloren hat.
//! Natuerliche Ufer, die das Raster schon richtig zeigt, bleiben unveraendert.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::coast::Coast;

const BUCKET: f32 = 20.0;
const MAX_W: f32 = 30.0;
/// Kaihoehe ueber Wasser (m)
const QUAY_TOP: f32 = 1.6;
/// verlorenes natuerliches Land (Landzunge, schmale Insel)
const LAND_TOP: f32 = 0.9;

/// Ein Viereck des Uferstreifens (Welt x/z): aussen a-b (Wasserkante), innen bi-ai.
#[derive(Clone)]
pub struct ShoreQuad {
    pub a: Vec3,
    pub b: Vec3,
    pub bi: Vec3,
    pub ai: Vec3,
    pub hard: bool,
    /// Fuss der Mauer (unter Wasser)
    pub foot: f32,
}

#[derive(Resource, Default)]
pub struct Shore {
    pub quads: Vec<ShoreQuad>,
}

struct SegIndex {
    segs: Vec<(Vec2, Vec2)>,
    buckets: HashMap<(i32, i32), Vec<u32>>,
}

impl SegIndex {
    fn new(segs: Vec<(Vec2, Vec2)>) -> Self {
        let mut buckets: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (k, (a, b)) in segs.iter().enumerate() {
            let lo = a.min(*b) / BUCKET;
            let hi = a.max(*b) / BUCKET;
            for i in lo.x.floor() as i32..=hi.x.floor() as i32 {
                for j in lo.y.floor() as i32..=hi.y.floor() as i32 {
                    buckets.entry((i, j)).or_default().push(k as u32);
                }
            }
        }
        Self { segs, buckets }
    }

    /// Erster Treffer eines Strahls o + t*d (t in (0.3, max]) mit einem anderen Segment.
    fn ray(&self, o: Vec2, d: Vec2, max: f32, skip: usize) -> Option<f32> {
        let mut best: Option<f32> = None;
        let steps = (max / BUCKET).ceil() as i32 + 1;
        let mut seen = Vec::new();
        for s in 0..=steps {
            let p = o + d * (s as f32 * BUCKET).min(max);
            for di in -1..=1 {
                for dj in -1..=1 {
                    let key = ((p.x / BUCKET).floor() as i32 + di, (p.y / BUCKET).floor() as i32 + dj);
                    let Some(l) = self.buckets.get(&key) else { continue };
                    for &k in l {
                        let k = k as usize;
                        if k == skip || seen.contains(&k) {
                            continue;
                        }
                        seen.push(k);
                        let (a, b) = self.segs[k];
                        let e = b - a;
                        let den = d.perp_dot(e);
                        if den.abs() < 1e-6 {
                            continue;
                        }
                        let t = (a - o).perp_dot(e) / den;
                        let u = (a - o).perp_dot(d) / den;
                        if t > 0.3 && t <= max && (0.0..=1.0).contains(&u) && best.is_none_or(|b| t < b) {
                            best = Some(t);
                        }
                    }
                }
            }
        }
        best
    }
}

/// Uferstreifen berechnen (nach Stegen, weil Kais/Stege die "harte" Kante anzeigen).
pub fn build(coast: &Coast) -> Shore {
    let started = std::time::Instant::now();
    // Kuestenlinien in Welt (x, z); OSM: Land links der Laufrichtung (Ost/Nord) -> Welt: z gespiegelt
    let lines: Vec<Vec<Vec2>> = coast
        .coastlines
        .iter()
        .map(|l| l.iter().map(|p| Vec2::new(p.x, -p.y)).collect())
        .collect();
    let mut segs = Vec::new();
    let mut seg_of: Vec<Vec<usize>> = Vec::new();
    for l in &lines {
        let mut ids = Vec::new();
        for w in l.windows(2) {
            ids.push(segs.len());
            segs.push((w[0], w[1]));
        }
        seg_of.push(ids);
    }
    let index = SegIndex::new(segs.clone());
    // harte Kanten: in der Naehe von Kai/Steg/Mole
    let near_harbour = |p: Vec2| coast.walkway_near(p, 25.0);
    let mut quads = Vec::new();
    let mut lost_segments = 0;
    for (li, l) in lines.iter().enumerate() {
        if l.len() < 2 {
            continue;
        }
        // Landseite je Linie pruefen (Mehrheit ueber das Abstandsfeld) - falls die Richtung andersherum ist
        let mut vote = 0i32;
        for w in l.windows(2).step_by(3) {
            let d = (w[1] - w[0]).normalize_or_zero();
            let n = Vec2::new(d.y, -d.x);
            let m = (w[0] + w[1]) * 0.5;
            let s1 = coast.signed_distance(m.x + n.x * 30.0, m.y + n.y * 30.0);
            let s0 = coast.signed_distance(m.x - n.x * 30.0, m.y - n.y * 30.0);
            vote += if s1 > s0 { 1 } else { -1 };
        }
        let flip = if vote >= 0 { 1.0 } else { -1.0 };
        let nseg = l.len() - 1;
        let mut normal = Vec::with_capacity(nseg);
        let mut width = Vec::with_capacity(nseg);
        for k in 0..nseg {
            let (a, b) = (l[k], l[k + 1]);
            let d = (b - a).normalize_or_zero();
            let n = Vec2::new(d.y, -d.x) * flip;
            let m = (a + b) * 0.5;
            let w = index.ray(m, n, MAX_W * 2.0, seg_of[li][k]).map_or(MAX_W, |t| (t * 0.5 + 0.2).min(MAX_W));
            normal.push(n);
            width.push(w);
        }
        // Eckpunkte: gemittelte Normale (Gehrung begrenzt), Breite = kleinere der Nachbarn
        let vert = |j: usize| -> (Vec2, f32) {
            let (n0, w0) = if j > 0 { (normal[j - 1], width[j - 1]) } else { (normal[0], width[0]) };
            let (n1, w1) = if j < nseg { (normal[j], width[j]) } else { (normal[nseg - 1], width[nseg - 1]) };
            let n = (n0 + n1).normalize_or(n1);
            let miter = 1.0 / n.dot(n1).max(0.5);
            (n * miter, w0.min(w1))
        };
        for k in 0..nseg {
            let (a, b) = (l[k], l[k + 1]);
            if a.distance(b) < 0.05 {
                continue;
            }
            let m = (a + b) * 0.5;
            let n = normal[k];
            let w = width[k];
            let lv = coast.water_level(m.x, m.y);
            let probe = m + n * (w * 0.5).min(8.0);
            let lost = coast.rendered_height(probe.x, probe.y) < lv + 0.3;
            let hard = near_harbour(m);
            if !lost && !hard {
                continue;
            }
            if lost {
                lost_segments += 1;
            }
            let top = lv + if hard { QUAY_TOP } else { LAND_TOP };
            let (na, wa) = vert(k);
            let (nb, wb) = vert(k + 1);
            let ai = a + na * wa;
            let bi = b + nb * wb;
            let inner = |p: Vec2| coast.rendered_height(p.x, p.y).max(top);
            quads.push(ShoreQuad {
                a: Vec3::new(a.x, top, a.y),
                b: Vec3::new(b.x, top, b.y),
                bi: Vec3::new(bi.x, inner(bi).min(top + 2.0), bi.y),
                ai: Vec3::new(ai.x, inner(ai).min(top + 2.0), ai.y),
                hard,
                foot: lv - 3.0,
            });
        }
    }
    println!(
        "Uferstreifen: {} Stuecke ({} mit verlorenem Land) in {:.2} s",
        quads.len(),
        lost_segments,
        started.elapsed().as_secs_f32()
    );
    Shore { quads }
}

pub fn spawn_shore(
    mut commands: Commands,
    coast: Res<Coast>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let shore = &coast.shore;
    if shore.quads.is_empty() {
        return;
    }
    // drei Meshes: Kaiflaeche (Beton), Landstreifen (Wiese), Mauern (Steinquader)
    #[derive(Default)]
    struct M {
        p: Vec<[f32; 3]>,
        n: Vec<[f32; 3]>,
        uv: Vec<[f32; 2]>,
        i: Vec<u32>,
    }
    impl M {
        fn quad(&mut self, q: [Vec3; 4], uv: [Vec2; 4]) {
            let nrm = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Y);
            let base = self.p.len() as u32;
            for k in 0..4 {
                self.p.push(q[k].to_array());
                self.n.push(nrm.to_array());
                self.uv.push(uv[k].to_array());
            }
            self.i.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        fn mesh(self) -> Mesh {
            let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.p)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.n)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
                .with_inserted_indices(Indices::U32(self.i));
            crate::textures::fast_tangents(&mut m);
            m
        }
    }
    let (mut top_hard, mut top_soft, mut wall) = (M::default(), M::default(), M::default());
    let mut run = 0.0f32;
    for q in &shore.quads {
        let w2 = |p: Vec3| Vec2::new(p.x, p.z);
        let tgt = if q.hard { &mut top_hard } else { &mut top_soft };
        // Oberseite: Wasserkante a-b, innen bi-ai; Normale nach oben (Reihenfolge wie Builder::quad)
        let up = (q.b - q.a).cross(q.ai - q.a).y > 0.0;
        let quad = if up { [q.a, q.b, q.bi, q.ai] } else { [q.b, q.a, q.ai, q.bi] };
        tgt.quad([quad[3], quad[2], quad[1], quad[0]], [w2(quad[3]), w2(quad[2]), w2(quad[1]), w2(quad[0])]);
        // Mauer zur Wasserseite (senkrecht bis unter Wasser); u laeuft entlang der Kueste
        let len = q.a.distance(q.b);
        let (fa, fb) = (Vec3::new(q.a.x, q.foot, q.a.z), Vec3::new(q.b.x, q.foot, q.b.z));
        let h = q.a.y - q.foot;
        // nach aussen (zum Wasser) zeigen: Normale weg von der Landseite
        let land = (q.ai + q.bi) * 0.5 - (q.a + q.b) * 0.5;
        let face = [fa, fb, q.b, q.a];
        let nrm = (face[1] - face[0]).cross(face[3] - face[0]);
        let uvs = [Vec2::new(run, h), Vec2::new(run + len, h), Vec2::new(run + len, 0.0), Vec2::new(run, 0.0)];
        if nrm.dot(land) > 0.0 {
            wall.quad([fb, fa, q.a, q.b], [uvs[1], uvs[0], uvs[3], uvs[2]]);
        } else {
            wall.quad(face, uvs);
        }
        run += len;
    }
    let concrete = crate::textures::concrete(&mut images);
    let grass = crate::textures::grass(&mut images);
    let quay = crate::textures::quay_wall(&mut images);
    for (m, tex, rough) in [(top_hard, &concrete, 0.85), (top_soft, &grass, 0.95), (wall, &quay, 0.9)] {
        if m.i.is_empty() {
            continue;
        }
        commands.spawn((
            Mesh3d(meshes.add(m.mesh())),
            MeshMaterial3d(materials.add(tex.material(rough))),
            Transform::default(),
        ));
    }
}
