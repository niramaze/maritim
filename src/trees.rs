//! Nahe Baeume in hoher Qualitaet: Laub als Buendel transparenter Blattkarten (Alpha-Maske),
//! Stamm mit Rinde und Hauptaesten, Nadelbaeume aus haengenden Zweigetagen.
//! Jahreszeit: Fruehling hellgruen, Sommer gruen, Oktober gelb/orange, November bis Maerz kahl
//! (Zweigkarten statt Laub). Nadelbaeume bleiben gruen.
//!
//! Nur Kacheln im Umkreis der Kamera werden aufgebaut (sonst einige hundert MB Grafikspeicher);
//! weiter weg zeichnet vegetation.rs die einfachen Baeume (je Kachel umgeschaltet).

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::camera::ChaseCam;
use crate::textures::{fbm, hash2};

const BUILD_RADIUS: f32 = 900.0;
const DROP_RADIUS: f32 = 1400.0;

#[derive(Clone, Copy)]
pub struct TreeInst {
    pub pos: Vec3,
    pub height: f32,
    pub seed: u32,
}

#[derive(Resource, Default)]
pub struct TreeChunks {
    pub chunk: f32,
    pub trees: HashMap<(i32, i32), Vec<TreeInst>>,
    built: HashMap<(i32, i32), Entity>,
    /// einfache Baeume je Kachel (vegetation.rs): ausgeblendet, solange die nahe Version steht
    pub far: HashMap<(i32, i32), Entity>,
    material: Option<Handle<StandardMaterial>>,
    timer: f32,
}

pub struct TreesPlugin;

impl Plugin for TreesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TreeChunks>().add_systems(Update, update_near_trees);
    }
}

/// Jahreszeit: (Laub vorhanden 0..1, Laubfarbe)
pub fn season(day_of_year: u32) -> (f32, Vec3) {
    let d = day_of_year as f32;
    let spring = Vec3::new(0.55, 0.78, 0.3);
    let summer = Vec3::new(0.36, 0.55, 0.2);
    let autumn = Vec3::new(0.85, 0.55, 0.18);
    let late = Vec3::new(0.6, 0.35, 0.15);
    let s = |a: f32, b: f32| crate::ocean::smoothstep(a, b, d);
    let leaves = s(95.0, 125.0) * (1.0 - s(290.0, 318.0));
    let col = spring.lerp(summer, s(130.0, 170.0)).lerp(autumn, s(262.0, 290.0)).lerp(late, s(290.0, 310.0));
    (leaves, col)
}

// ---------------------------------------------------------------------------
// Atlas 1024 x 1024: Laubbuendel | kahle Zweige / Nadelzweig | Rinde

fn atlas() -> Image {
    const N: usize = 1024;
    let mut px = vec![[0.0f32; 4]; N * N];
    let put = |px: &mut Vec<[f32; 4]>, x: i32, y: i32, c: [f32; 4]| {
        if x >= 0 && y >= 0 && (x as usize) < N && (y as usize) < N {
            px[y as usize * N + x as usize] = c;
        }
    };
    // --- Laubbuendel (0..512, 0..512): viele kleine Blaetter, innen dunkler ---
    let mut k = 0u32;
    while k < 900 {
        k += 1;
        let (r, a) = (hash2(k as i32, 1, 11).sqrt() * 230.0, hash2(k as i32, 2, 11) * std::f32::consts::TAU);
        let (cx, cy) = (256.0 + r * a.cos(), 256.0 + r * a.sin() * 0.9);
        let rot = hash2(k as i32, 3, 11) * std::f32::consts::PI;
        let (lw, lh) = (5.0 + hash2(k as i32, 4, 11) * 5.0, 10.0 + hash2(k as i32, 5, 11) * 8.0);
        let shade = 0.5 + hash2(k as i32, 6, 11) * 0.35 - (cy - 256.0) / 512.0 * 0.25;
        let (cs, sn) = (rot.cos(), rot.sin());
        for dy in -18..=18 {
            for dx in -18..=18 {
                let (fx, fy) = (dx as f32 * cs + dy as f32 * sn, -dx as f32 * sn + dy as f32 * cs);
                let e = (fx / lw).powi(2) + (fy / lh).powi(2);
                if e <= 1.0 {
                    let vein = if fx.abs() < 0.7 { 0.85 } else { 1.0 };
                    let g = (shade * vein * (1.0 - e * 0.15)).clamp(0.2, 1.0);
                    put(&mut px, cx as i32 + dx, cy as i32 + dy, [g, g, g, 1.0]);
                }
            }
        }
    }
    // --- kahle Zweige (512..1024, 0..512): verzweigte duenne Aeste von unten ---
    fn branch(px: &mut Vec<[f32; 4]>, x: f32, y: f32, ang: f32, len: f32, w: f32, depth: u32, seed: u32) {
        let steps = (len / 1.5) as i32;
        let (mut cx, mut cy) = (x, y);
        let mut a = ang;
        for s in 0..steps {
            a += (hash2(seed as i32, s, 21) - 0.5) * 0.15;
            cx += a.cos() * 1.5;
            cy -= a.sin() * 1.5;
            let ww = w * (1.0 - s as f32 / steps as f32 * 0.6);
            let r = ww.ceil() as i32;
            for dy in -r..=r {
                for dx in -r..=r {
                    if ((dx * dx + dy * dy) as f32) <= ww * ww {
                        let (ix, iy) = (cx as i32 + dx, cy as i32 + dy);
                        if (512..1024).contains(&ix) && (0..512).contains(&iy) {
                            let g = 0.45 + hash2(ix, iy, 22) * 0.1;
                            px[iy as usize * 1024 + ix as usize] = [g, g * 0.92, g * 0.85, 1.0];
                        }
                    }
                }
            }
        }
        if depth > 0 && len > 12.0 {
            for b in 0..3 {
                let t = 0.35 + b as f32 * 0.22;
                let bx = x + ang.cos() * len * t;
                let by = y - ang.sin() * len * t;
                let side = if (seed + b) % 2 == 0 { 1.0 } else { -1.0 };
                let na = ang + side * (0.4 + hash2(seed as i32, b as i32, 23) * 0.5);
                branch(px, bx, by, na, len * 0.55, (w * 0.6).max(0.6), depth - 1, seed * 7 + b + 1);
            }
            branch(px, x + ang.cos() * len, y - ang.sin() * len, ang + (hash2(seed as i32, 9, 24) - 0.5) * 0.5, len * 0.6, (w * 0.7).max(0.6), depth - 1, seed * 13 + 5);
        }
    }
    for k in 0..5 {
        let a = std::f32::consts::FRAC_PI_2 + (k as f32 - 2.0) * 0.32;
        branch(&mut px, 768.0 + (k as f32 - 2.0) * 10.0, 505.0, a, 210.0, 4.0, 4, 100 + k);
    }
    // --- Nadelzweig (0..512, 512..1024): Mittelachse von links nach rechts, Nadeln schraeg ---
    for k in 0..6 {
        let y0 = 560.0 + k as f32 * 80.0;
        for x in 10..500 {
            let xf = x as f32;
            let droop = (xf / 500.0).powi(2) * 18.0;
            let yc = y0 + droop;
            put(&mut px, x, yc as i32, [0.35, 0.3, 0.25, 1.0]);
            put(&mut px, x, yc as i32 + 1, [0.35, 0.3, 0.25, 1.0]);
            if x % 3 == 0 {
                let len = 30.0 * (1.0 - xf / 560.0);
                for side in [-1.0f32, 1.0] {
                    for t in 0..(len as i32) {
                        let nx = xf - t as f32 * 0.5;
                        let ny = yc + side * t as f32 * 0.85 + t as f32 * 0.25;
                        let g = 0.55 + hash2(x, t, 31) * 0.3 - t as f32 / len * 0.15;
                        put(&mut px, nx as i32, ny as i32, [g, g, g, 1.0]);
                    }
                }
            }
        }
    }
    // --- Rinde (512..1024, 512..1024): Laengsrisse, opak ---
    for y in 512..1024 {
        for x in 512..1024 {
            let (u, v) = ((x - 512) as f32 / 512.0, (y - 512) as f32 / 512.0);
            let crack = (fbm(u * 2.0, v * 0.25, 16, 3, 41) - 0.5).abs() < 0.04;
            let g = 0.32 + fbm(u, v, 24, 4, 42) * 0.25;
            let c = if crack { [g * 0.45, g * 0.42, g * 0.4] } else { [g, g * 0.93, g * 0.85] };
            px[y * N + x] = [c[0], c[1], c[2], 1.0];
        }
    }
    let data: Vec<u8> = px
        .iter()
        .flat_map(|c| [(c[0].clamp(0.0, 1.0) * 255.0) as u8, (c[1].clamp(0.0, 1.0) * 255.0) as u8, (c[2].clamp(0.0, 1.0) * 255.0) as u8, (c[3] * 255.0) as u8])
        .collect();
    let mut img = Image::new(
        bevy::render::render_resource::Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        mag_filter: bevy::image::ImageFilterMode::Linear,
        min_filter: bevy::image::ImageFilterMode::Linear,
        mipmap_filter: bevy::image::ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    crate::coast::add_mipmaps(&mut img);
    img
}

// Atlasbereiche (u0, v0, u1, v1)
const LEAF: [f32; 4] = [0.0, 0.0, 0.5, 0.5];
const TWIGS: [f32; 4] = [0.5, 0.0, 1.0, 0.5];
const NEEDLES: [f32; 4] = [0.0, 0.5, 0.5, 1.0];
const BARK: [f32; 4] = [0.5, 0.5, 1.0, 1.0];

#[derive(Default)]
struct Geo {
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    c: Vec<[f32; 4]>,
    i: Vec<u32>,
}

impl Geo {
    fn v(&mut self, p: Vec3, n: Vec3, uv: Vec2, c: [f32; 4]) -> u32 {
        self.p.push(p.to_array());
        self.n.push(n.normalize_or(Vec3::Y).to_array());
        self.uv.push(uv.to_array());
        self.c.push(c);
        (self.p.len() - 1) as u32
    }

    /// Karte (Viereck) mit Atlasbereich; Normalen je Ecke vorgegeben
    fn card(&mut self, q: [Vec3; 4], n: [Vec3; 4], r: [f32; 4], c: [f32; 4]) {
        let uv = [Vec2::new(r[0], r[3]), Vec2::new(r[2], r[3]), Vec2::new(r[2], r[1]), Vec2::new(r[0], r[1])];
        let b = self.p.len() as u32;
        for k in 0..4 {
            self.v(q[k], n[k], uv[k], c);
        }
        self.i.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    /// Stamm/Ast als Kegelstumpf (5 Seiten), Rinde
    fn trunk(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, c: [f32; 4]) {
        let d = (b - a).normalize_or(Vec3::Y);
        let t = if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let u = d.cross(t).normalize();
        let w = d.cross(u);
        let len = a.distance(b);
        const S: usize = 5;
        let base = self.p.len() as u32;
        for k in 0..=S {
            let ang = k as f32 / S as f32 * std::f32::consts::TAU;
            let dir = u * ang.cos() + w * ang.sin();
            let uu = BARK[0] + (BARK[2] - BARK[0]) * k as f32 / S as f32;
            self.v(a + dir * r0, dir, Vec2::new(uu, BARK[3]), c);
            self.v(b + dir * r1, dir, Vec2::new(uu, BARK[1] + (BARK[3] - BARK[1]) * (1.0 - (len / 6.0).min(1.0))), c);
        }
        for k in 0..S as u32 {
            let (i0, i1, i2, i3) = (base + 2 * k, base + 2 * k + 1, base + 2 * k + 2, base + 2 * k + 3);
            self.i.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }
}

fn lin(c: Vec3) -> [f32; 4] {
    Color::srgb(c.x, c.y, c.z).to_linear().to_f32_array()
}

fn rnd(seed: u32, k: u32) -> f32 {
    hash2(seed as i32, k as i32, 501)
}

fn build_tree(g: &mut Geo, t: &TreeInst, leaves: f32, leaf_col: Vec3) {
    let s = t.seed;
    let h = t.height;
    let conifer = s % 3 == 0;
    let bark = lin(Vec3::new(0.85, 0.82, 0.78));
    let at = t.pos;
    if conifer {
        let trunk_h = h * 0.95;
        g.trunk(at, at + Vec3::Y * trunk_h, h * 0.022, h * 0.006, bark);
        // Etagen haengender Zweige
        let tiers = 9;
        let green = Vec3::new(0.2, 0.32, 0.17) * (0.85 + rnd(s, 1) * 0.3);
        for e in 0..tiers {
            let f = e as f32 / tiers as f32;
            let y = h * (0.18 + f * 0.78);
            let r = h * 0.27 * (1.0 - f).powf(0.9) + 0.4;
            let n_fr = 6;
            for k in 0..n_fr {
                let a = (k as f32 + rnd(s, 10 + e * 7 + k) * 0.6 + e as f32 * 0.5) / n_fr as f32 * std::f32::consts::TAU;
                let dir = Vec3::new(a.cos(), 0.0, a.sin());
                let side = Vec3::new(-dir.z, 0.0, dir.x);
                let root = at + Vec3::Y * y;
                let tip = root + dir * r - Vec3::Y * r * 0.28;
                let wdt = r * 0.32;
                let n_up = (dir * 0.6 + Vec3::Y).normalize();
                let col = lin(green * (0.75 + f * 0.35));
                // Zweig liegt etwas schraeg (leicht gekippte Karte)
                let q = [root - side * wdt * 0.3, tip - side * wdt + Vec3::Y * 0.1, tip + side * wdt + Vec3::Y * 0.1, root + side * wdt * 0.3];
                g.card(q, [n_up; 4], NEEDLES, col);
            }
        }
        return;
    }
    // Laubbaum: Stamm, 3-4 Hauptaeste, Krone aus Buendeln
    let trunk_h = h * 0.38;
    let r0 = h * 0.03;
    let top = at + Vec3::Y * trunk_h;
    g.trunk(at - Vec3::Y * 0.3, top, r0, r0 * 0.75, bark);
    let crown_c = at + Vec3::Y * (trunk_h + (h - trunk_h) * 0.48);
    let (rx, ry) = (h * (0.3 + rnd(s, 2) * 0.08), (h - trunk_h) * 0.52);
    let n_br = 3 + (s % 2);
    for b in 0..n_br {
        let a = (b as f32 + rnd(s, 20 + b) * 0.5) / n_br as f32 * std::f32::consts::TAU;
        let end = crown_c + Vec3::new(a.cos() * rx * 0.6, ry * (0.2 + rnd(s, 30 + b) * 0.4), a.sin() * rx * 0.6);
        g.trunk(top - Vec3::Y * 0.2, end, r0 * 0.55, r0 * 0.15, bark);
    }
    let bare = leaves < 0.35;
    let region = if bare { TWIGS } else { LEAF };
    let n_cl = if bare { 10 } else { 16 };
    // Laubfarbe je Baum leicht anders; kahl: Zweige grau-braun
    let base_col = if bare { Vec3::new(0.62, 0.56, 0.5) } else { leaf_col * (0.8 + rnd(s, 3) * 0.35) };
    for k in 0..n_cl {
        // Punkt im Ellipsoid, eher aussen (Krone ist innen leer)
        let (u, v, w) = (rnd(s, 100 + k) * 2.0 - 1.0, rnd(s, 200 + k) * 2.0 - 1.0, rnd(s, 300 + k) * 2.0 - 1.0);
        let d = Vec3::new(u, v * 0.8, w).normalize_or(Vec3::Y) * (0.55 + rnd(s, 400 + k) * 0.4);
        let p = crown_c + Vec3::new(d.x * rx, d.y * ry, d.z * rx);
        let size = (rx + ry) * if bare { 0.75 } else { 0.55 } * (0.8 + rnd(s, 500 + k) * 0.4);
        let outward = (p - crown_c).normalize_or(Vec3::Y);
        // Normale: von der Kronenmitte nach aussen, etwas nach oben -> weich beleuchtete Kugel
        let nrm = (outward + Vec3::Y * 0.5).normalize();
        // unten/innen dunkler (Selbstverschattung, ergaenzt SSAO)
        let shade = 0.65 + 0.35 * (outward.y * 0.5 + 0.5);
        let col = lin(base_col * shade);
        // drei Karten im gedrehten Kreuz
        let rot = Quat::from_euler(EulerRot::YXZ, rnd(s, 600 + k) * 6.28, (rnd(s, 700 + k) - 0.5) * 0.6, (rnd(s, 800 + k) - 0.5) * 0.6);
        for (ax, ay) in [(Vec3::X, Vec3::Y), (Vec3::Z, Vec3::Y), (Vec3::X, Vec3::Z)] {
            if bare && ay == Vec3::Z {
                continue;
            }
            let (ua, va) = (rot * ax * size * 0.5, rot * ay * size * 0.5);
            let (ua, va) = if bare && va.y < 0.0 { (ua, -va) } else { (ua, va) };
            let q = [p - ua - va, p + ua - va, p + ua + va, p - ua + va];
            g.card(q, [nrm; 4], region, col);
        }
    }
}

fn update_near_trees(
    mut commands: Commands,
    time: Res<Time>,
    mut tc: ResMut<TreeChunks>,
    cam: Query<&GlobalTransform, With<ChaseCam>>,
    dt: Option<Res<crate::daynight::DayTime>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    if tc.trees.is_empty() {
        return;
    }
    tc.timer -= time.delta_secs();
    if tc.timer > 0.0 {
        return;
    }
    tc.timer = 0.5;
    let Ok(cam) = cam.single() else { return };
    let c = cam.translation();
    let cp = Vec2::new(c.x, c.z);
    if tc.material.is_none() {
        let img = images.add(atlas());
        tc.material = Some(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(img),
            alpha_mode: AlphaMode::Mask(0.5),
            perceptual_roughness: 0.85,
            cull_mode: None,
            double_sided: true,
            // Licht scheint etwas durch die Blaetter
            diffuse_transmission: 0.25,
            ..default()
        }));
    }
    let chunk = tc.chunk;
    let center = |k: (i32, i32)| Vec2::new((k.0 as f32 + 0.5) * chunk, (k.1 as f32 + 0.5) * chunk);
    // wegraeumen
    let far: Vec<(i32, i32)> = tc.built.keys().copied().filter(|k| center(*k).distance(cp) > DROP_RADIUS).collect();
    for k in far {
        if let Some(e) = tc.built.remove(&k) {
            commands.entity(e).despawn();
        }
        if let Some(&f) = tc.far.get(&k) {
            commands.entity(f).insert(Visibility::Inherited);
        }
    }
    // hoechstens 2 Kacheln je Durchgang aufbauen (kein Ruckeln)
    let (leaves, leaf_col) = season(dt.map_or(172, |d| d.day_of_year));
    let mut want: Vec<((i32, i32), f32)> = tc
        .trees
        .keys()
        .filter(|k| !tc.built.contains_key(*k))
        .map(|k| (*k, center(*k).distance(cp)))
        .filter(|(_, d)| *d < BUILD_RADIUS)
        .collect();
    want.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mat = tc.material.clone().unwrap();
    for (k, _) in want.into_iter().take(2) {
        let mut g = Geo::default();
        for t in &tc.trees[&k] {
            build_tree(&mut g, t, leaves, leaf_col);
        }
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, g.p)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, g.n)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, g.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, g.c)
            .with_inserted_indices(Indices::U32(g.i));
        let e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat.clone()), Transform::default())).id();
        tc.built.insert(k, e);
        if let Some(&f) = tc.far.get(&k) {
            commands.entity(f).insert(Visibility::Hidden);
        }
    }
}
