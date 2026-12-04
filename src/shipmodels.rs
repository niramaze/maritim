//! Genauere prozedurale Schiffsmodelle (eigene Formen nach typischen Schiffsarten, keine fremden Modelle).
//!
//! - Rumpf als glatte Loft-Flaeche aus Spanten (Superellipsen-Querschnitt: voellig mittschiffs, V am Bug),
//!   Sprung (Deck steigt zum Bug), gerakter Steven, Spiegelheck. Farbbaender (Unterwasserschiff, Wasserpass,
//!   Rumpf, Zierstreifen) als scharfe Hoehen-Textur.
//! - Deck als eigene Flaeche, Reling (Stuetzen + Handlauf), Aufbauten mit Fensterreihen (wiederholte
//!   Textur in Metern), Bruecke mit Nocken, Schornstein konisch mit Kappe, Mast mit Radar, Container einzeln.
//!
//! Alles wird je Material zu wenigen Meshes zusammengefasst (schnell auch bei vielen KI-Schiffen).
//! Koordinaten: x = Steuerbord, y = oben (0 = Wasserlinie), -z = Bug.

use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::ships::{Role, ShipType};

/// Einfacher Mesh-Baukasten mit Vertex-Farben und UVs.
#[derive(Default)]
pub struct Builder {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Builder {
    fn vert(&mut self, p: Vec3, n: Vec3, uv: Vec2, c: Color) -> u32 {
        self.pos.push(p.to_array());
        self.nrm.push(n.normalize_or(Vec3::Y).to_array());
        self.uv.push(uv.to_array());
        self.col.push(c.to_linear().to_f32_array());
        (self.pos.len() - 1) as u32
    }

    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend_from_slice(&[a, b, c]);
    }

    /// Viereck a-b-c-d (gegen den Uhrzeigersinn von aussen), UV in Metern ab a.
    fn quad(&mut self, q: [Vec3; 4], c: Color) {
        let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Y);
        let u = (q[1] - q[0]).length();
        let v = (q[3] - q[0]).length();
        let a = self.vert(q[0], n, Vec2::new(0.0, v), c);
        let b = self.vert(q[1], n, Vec2::new(u, v), c);
        let cc = self.vert(q[2], n, Vec2::new(u, 0.0), c);
        let d = self.vert(q[3], n, Vec2::new(0.0, 0.0), c);
        self.tri(a, b, cc);
        self.tri(a, cc, d);
    }

    /// Waagrechte Flaeche (Vieleck in x/z) auf Hoehe y, Normale nach oben, UV = Weltmeter.
    pub fn flat_polygon(&mut self, pts: &[Vec2], y: f32, c: Color) {
        for t in triangulate(pts) {
            let v: Vec<u32> = t
                .iter()
                .map(|&i| self.vert(Vec3::new(pts[i].x, y, pts[i].y), Vec3::Y, pts[i], c))
                .collect();
            // nach oben zeigend: in x/z-Ebene (z nach Sueden) im Uhrzeigersinn von oben = CCW in Bevy
            let (a, b, cc) = (pts[t[0]], pts[t[1]], pts[t[2]]);
            if (b - a).perp_dot(cc - a) > 0.0 {
                self.tri(v[0], v[2], v[1]);
            } else {
                self.tri(v[0], v[1], v[2]);
            }
        }
    }

    /// Abgerundeter Koerper (Superellipsoid): halbe Abmessungen `half`, Rundung `e` (0.1 = fast Kasten
    /// mit weichen Kanten, 1.0 = Ellipsoid), gedreht um `rot`. Glatte Normalen (Gradient der Flaeche).
    pub fn rounded(&mut self, center: Vec3, half: Vec3, e: f32, rot: Quat, c: Color) {
        const LAT: usize = 14;
        const LON: usize = 20;
        let sp = |w: f32, m: f32| w.signum() * w.abs().powf(m);
        let mut ids = Vec::with_capacity((LAT + 1) * (LON + 1));
        for i in 0..=LAT {
            let th = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / LAT as f32;
            for j in 0..=LON {
                let ph = -std::f32::consts::PI + std::f32::consts::TAU * j as f32 / LON as f32;
                let (ct, st, cp, spn) = (th.cos(), th.sin(), ph.cos(), ph.sin());
                let local = Vec3::new(half.x * sp(ct, e) * sp(cp, e), half.y * sp(st, e), half.z * sp(ct, e) * sp(spn, e));
                // Normale der Superquadrik: (cos^(2-e)...) / Halbachsen
                let n = Vec3::new(sp(ct, 2.0 - e) * sp(cp, 2.0 - e) / half.x, sp(st, 2.0 - e) / half.y, sp(ct, 2.0 - e) * sp(spn, 2.0 - e) / half.z);
                let uv = Vec2::new(local.x + local.z, local.y);
                ids.push(self.vert(center + rot * local, rot * n, uv, c));
            }
        }
        for i in 0..LAT {
            for j in 0..LON {
                let a = ids[i * (LON + 1) + j];
                let b = ids[i * (LON + 1) + j + 1];
                let cc = ids[(i + 1) * (LON + 1) + j];
                let d = ids[(i + 1) * (LON + 1) + j + 1];
                self.tri(a, cc, b);
                self.tri(b, cc, d);
            }
        }
    }

    /// Viereck fuer andere Module (UV in Metern: u entlang q0->q1, v entlang q0->q3).
    pub fn quad_pub(&mut self, q: [Vec3; 4], c: Color) {
        self.quad(q, c);
    }

    /// Quader (Mitte, Groesse), UVs in Metern: Fenstertexturen wiederholen sich passend.
    pub fn cuboid(&mut self, center: Vec3, size: Vec3, c: Color) {
        let h = size * 0.5;
        let p = |x: f32, y: f32, z: f32| center + Vec3::new(x * h.x, y * h.y, z * h.z);
        // +x, -x, +z, -z, oben, unten
        self.quad([p(1., -1., 1.), p(1., -1., -1.), p(1., 1., -1.), p(1., 1., 1.)], c);
        self.quad([p(-1., -1., -1.), p(-1., -1., 1.), p(-1., 1., 1.), p(-1., 1., -1.)], c);
        self.quad([p(-1., -1., 1.), p(1., -1., 1.), p(1., 1., 1.), p(-1., 1., 1.)], c);
        self.quad([p(1., -1., -1.), p(-1., -1., -1.), p(-1., 1., -1.), p(1., 1., -1.)], c);
        self.quad([p(-1., 1., 1.), p(1., 1., 1.), p(1., 1., -1.), p(-1., 1., -1.)], c);
        self.quad([p(-1., -1., -1.), p(1., -1., -1.), p(1., -1., 1.), p(-1., -1., 1.)], c);
    }

    /// Senkrechter (Kegel-)Stumpf mit Deckel.
    pub fn frustum(&mut self, base: Vec3, r0: f32, r1: f32, h: f32, seg: usize, c: Color) {
        let mut ring = Vec::new();
        for k in 0..=seg {
            let a = k as f32 / seg as f32 * std::f32::consts::TAU;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            let n = Vec3::new(d.x * h, r0 - r1, d.z * h).normalize();
            let lo = self.vert(base + d * r0, n, Vec2::new(a * r0, h), c);
            let hi = self.vert(base + d * r1 + Vec3::Y * h, n, Vec2::new(a * r1, 0.0), c);
            ring.push((lo, hi));
        }
        for k in 0..seg {
            let (a, b) = ring[k];
            let (cc, d) = ring[k + 1];
            self.tri(a, b, d);
            self.tri(a, d, cc);
        }
        let top = self.vert(base + Vec3::Y * h, Vec3::Y, Vec2::ZERO, c);
        for k in 0..seg {
            let a = k as f32 / seg as f32 * std::f32::consts::TAU;
            let b = (k + 1) as f32 / seg as f32 * std::f32::consts::TAU;
            let pa = self.vert(base + Vec3::new(a.cos() * r1, h, a.sin() * r1), Vec3::Y, Vec2::ZERO, c);
            let pb = self.vert(base + Vec3::new(b.cos() * r1, h, b.sin() * r1), Vec3::Y, Vec2::ZERO, c);
            self.tri(top, pb, pa);
        }
    }

    /// Zylinder beliebiger Richtung mit glatten Normalen und Deckeln (Rohre, Poller, Rettungsinseln).
    pub fn cylinder(&mut self, a: Vec3, b: Vec3, r: f32, seg: usize, c: Color) {
        let d = (b - a).normalize_or(Vec3::Y);
        let side = if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let u = d.cross(side).normalize();
        let v = d.cross(u).normalize();
        let len = (b - a).length();
        let mut ring = Vec::with_capacity(seg + 1);
        for k in 0..=seg {
            let ang = k as f32 / seg as f32 * std::f32::consts::TAU;
            let n = u * ang.cos() + v * ang.sin();
            let ia = self.vert(a + n * r, n, Vec2::new(ang * r, len), c);
            let ib = self.vert(b + n * r, n, Vec2::new(ang * r, 0.0), c);
            ring.push((ia, ib, n));
        }
        for k in 0..seg {
            let (a0, b0, _) = ring[k];
            let (a1, b1, _) = ring[k + 1];
            self.tri(a0, a1, b1);
            self.tri(a0, b1, b0);
        }
        let ca = self.vert(a, -d, Vec2::ZERO, c);
        let cb = self.vert(b, d, Vec2::ZERO, c);
        for k in 0..seg {
            let (n0, n1) = (ring[k].2, ring[k + 1].2);
            let pa0 = self.vert(a + n0 * r, -d, Vec2::ZERO, c);
            let pa1 = self.vert(a + n1 * r, -d, Vec2::ZERO, c);
            self.tri(ca, pa1, pa0);
            let pb0 = self.vert(b + n0 * r, d, Vec2::ZERO, c);
            let pb1 = self.vert(b + n1 * r, d, Vec2::ZERO, c);
            self.tri(cb, pb0, pb1);
        }
    }

    /// Stab von a nach b: duenne (Reling, Antennen) vierkantig, dickere (Masten, Rohre) rund.
    pub fn rod(&mut self, a: Vec3, b: Vec3, r: f32, c: Color) {
        if r >= 0.04 {
            let seg = if r >= 0.15 { 12 } else { 8 };
            self.cylinder(a, b, r, seg, c);
            return;
        }
        let d = (b - a).normalize_or(Vec3::Y);
        let side = if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let u = d.cross(side).normalize() * r;
        let v = d.cross(u).normalize() * r;
        let corners = [u + v, -u + v, -u - v, u - v];
        for k in 0..4 {
            let (p, q) = (corners[k], corners[(k + 1) % 4]);
            self.quad([a + p, a + q, b + q, b + p], c);
        }
    }

    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.idx.len()
    }

    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Werkstoffe eines Schiffs; je Werkstoff ein Mesh.
pub struct ShipParts {
    /// Rumpf (Hoehen-Farbbaender per Textur)
    pub hull: Builder,
    /// lackierte Flaechen (Vertex-Farbe)
    pub paint: Builder,
    /// Aufbau-Waende mit Fensterreihen (Textur wiederholt, Vertex-Farbe = Wandfarbe)
    pub windows: Builder,
    /// Metall (Reling, Masten, Kraene)
    pub metal: Builder,
    /// Ladung mit Trapezblech-Textur (Container)
    pub cargo: Builder,
    pub hull_bands: Image,
}

fn sampler_repeat() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    })
}


/// Fenster-Textur: 1 Kachel = 2,4 m breit x 2,8 m hoch (ein Deck), weisse Wand (per Vertex-Farbe
/// eingefaerbt) mit dunklem Fenster. UV in Metern / Kachelgroesse -> im Mesh wird UV skaliert.
/// Fenster leuchten nachts (Leuchtmaske passend zu window_texture).
#[derive(Component)]
pub struct LitWindows(pub Handle<StandardMaterial>);

pub fn ship_window_lights(
    daytime: Res<crate::daynight::DayTime>,
    q: Query<&LitWindows>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let k = crate::ocean::smoothstep(4.0, -6.0, daytime.sun_elevation_deg());
    let want = LinearRgba::rgb(1.0, 0.88, 0.65) * (3.0 * k);
    for l in &q {
        if materials.get(&l.0).is_some_and(|m| m.emissive != want) {
            if let Some(m) = materials.get_mut(&l.0) {
                m.emissive = want;
            }
        }
    }
}

/// (Tag-Textur, Leuchtmaske) fuer Schiffsfenster.
pub fn window_textures() -> (Image, Image) {
    const W: u32 = 48;
    const H: u32 = 56;
    let mut data = Vec::with_capacity((W * H * 4) as usize);
    let mut glow = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        for x in 0..W {
            let fx = x as f32 / W as f32;
            let fy = y as f32 / H as f32;
            let win = (0.12..0.88).contains(&fx) && (0.25..0.62).contains(&fy);
            glow.extend_from_slice(&if win { [255u8, 215, 150, 255] } else { [0, 0, 0, 255] });
            let frame = !win && (0.09..0.91).contains(&fx) && (0.21..0.66).contains(&fy);
            let px = if win {
                // leichter Himmelsreflex oben im Fenster
                let r = 1.0 - (fy - 0.25) / 0.37;
                [(18.0 + 40.0 * r) as u8, (26.0 + 50.0 * r) as u8, (36.0 + 60.0 * r) as u8, 255]
            } else if frame {
                [150, 150, 150, 255]
            } else {
                [255, 255, 255, 255]
            };
            data.extend_from_slice(&px);
        }
    }
    let make = |d: Vec<u8>| {
        let mut img = Image::new(
            Extent3d { width: W, height: H, depth_or_array_layers: 1 },
            TextureDimension::D2,
            d,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        img.sampler = sampler_repeat();
        crate::coast::add_mipmaps(&mut img);
        img
    };
    (make(data), make(glow))
}

/// Rumpftextur wiederholt sich alle HULL_U Meter Schiffslaenge (u), v = Hoehe (0 Deck .. 1 Kiel).
pub const HULL_U: f32 = 24.0;

/// Rumpf-Farbbaender (Unterwasserschiff, Wasserpass, Rumpf, Zierstreifen) mit Gebrauchsspuren:
/// Schmutzrand ueber der Wasserlinie, Rostlaeufer unter Speigatten (je nach Schiffsart), leichte
/// Farbunterschiede der Platten. u laeuft entlang des Rumpfs (HULL_U Meter je Kachel).
fn hull_bands(t: &ShipType, top: f32, bottom: f32) -> Image {
    use crate::textures::{fbm, hash2};
    const W: u32 = 256;
    const H: u32 = 256;
    let antifouling = match t.role {
        Role::Segelboot | Role::Motoryacht => Color::srgb(0.12, 0.16, 0.32),
        _ => Color::srgb(0.45, 0.1, 0.08),
    }
    .to_srgba();
    let boot = Color::srgb(0.06, 0.06, 0.07).to_srgba();
    let stripe = match t.role {
        Role::Seenotretter | Role::Zoll | Role::Lotse => Some(Color::srgb(0.95, 0.4, 0.05).to_srgba()),
        Role::Faehre => Some(Color::srgb(0.95, 0.95, 0.95).to_srgba()),
        _ => None,
    };
    let hullc = t.hull.to_srgba();
    // Gebrauchsspuren je Schiffsart
    let (rust, grime) = match t.role {
        Role::Tanker | Role::Containerschiff | Role::Binnenschiff | Role::Fischkutter => (1.0, 1.0),
        Role::Schlepper | Role::Faehre => (0.6, 0.8),
        Role::Segelboot | Role::Motoryacht => (0.0, 0.25),
        _ => (0.25, 0.5),
    };
    let span = top - bottom;
    let boot_h = (t.freeboard * 0.12).clamp(0.12, 1.2);
    let mut data = Vec::with_capacity((W * H * 4) as usize);
    for j in 0..H {
        let y = top - (j as f32 + 0.5) / H as f32 * span;
        let v = j as f32 / H as f32;
        for i in 0..W {
            let u = (i as f32 + 0.5) / W as f32;
            let base = if y < -0.05 * t.draft.min(2.0) {
                antifouling
            } else if y < boot_h {
                boot
            } else if stripe.is_some() && y > top - (top - boot_h) * 0.35 && y < top - (top - boot_h) * 0.2 {
                stripe.unwrap()
            } else {
                hullc
            };
            let mut c = Vec3::new(base.red, base.green, base.blue);
            // Plattenweise leicht andere Farbe (Ausbesserungen), feines Rauschen
            let plate = hash2((u * 3.0) as i32, (v * 5.0) as i32, 17) - 0.5;
            c *= 1.0 + plate * 0.06 + (fbm(u, v, 8, 4, 3) - 0.5) * 0.12;
            if y > -0.05 {
                // Schmutzrand oberhalb der Wasserlinie (Algen/Oel), nach oben auslaufend, ausgefranst
                let h_above = y.max(0.0);
                let edge = 0.35 + fbm(u, 0.0, 16, 3, 5) * 0.5;
                let g = (1.0 - h_above / edge).clamp(0.0, 1.0) * grime;
                c = c.lerp(Vec3::new(0.16, 0.17, 0.11), g * 0.6);
                // Rostlaeufer: senkrechte Streifen von oben (Speigatten, Ankerklusen), unten ausfransend
                if rust > 0.0 && y > boot_h {
                    let col = (u * 48.0) as i32;
                    let seed = hash2(col, 0, 91);
                    if seed > 1.0 - 0.22 * rust {
                        let cx = (col as f32 + 0.5) / 48.0;
                        let width = 0.002 + hash2(col, 1, 92) * 0.004;
                        let len = 0.15 + hash2(col, 2, 93) * 0.45;
                        let from_top = (top - y) / (top - boot_h).max(0.1);
                        let du = (u - cx).abs() + fbm(u, v * 4.0, 32, 2, 94) * 0.002;
                        if du < width && from_top < len {
                            let k = (1.0 - from_top / len) * (1.0 - du / width);
                            c = c.lerp(Vec3::new(0.42, 0.22, 0.1), (k * 0.75 * rust).min(0.8));
                        }
                    }
                }
            }
            data.extend_from_slice(&[
                (c.x.clamp(0.0, 1.0) * 255.0) as u8,
                (c.y.clamp(0.0, 1.0) * 255.0) as u8,
                (c.z.clamp(0.0, 1.0) * 255.0) as u8,
                255,
            ]);
        }
    }
    let mut img = Image::new(
        Extent3d { width: W, height: H, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    crate::coast::add_mipmaps(&mut img);
    img
}

/// Gemeinsame Schiffstexturen (einmal erzeugt): Rumpf-Normalenkarte (Schweissnaehte, Beulen zwischen
/// den Spanten), Lack (feine Unruhe + Plattenstoesse), Fenster-Rauheit (Glas spiegelt).
pub struct ShipTex {
    pub hull_normal: Handle<Image>,
    pub paint_color: Handle<Image>,
    pub paint_normal: Handle<Image>,
    pub window_day: Handle<Image>,
    pub window_glow: Handle<Image>,
    pub window_mr: Handle<Image>,
    /// Container: Sicke (Trapezblech), Eckpfosten, Rahmen; eine Kachel = eine 40-Fuss-Seite
    pub box_color: Handle<Image>,
    pub box_normal: Handle<Image>,
}

static SHIP_TEX: std::sync::OnceLock<ShipTex> = std::sync::OnceLock::new();

pub fn ship_tex(images: &mut Assets<Image>) -> &'static ShipTex {
    SHIP_TEX.get_or_init(|| {
        let t0 = std::time::Instant::now();
        use crate::textures::{color_image, fbm, hash2, normal_image, normal_image_wh};
        // Rumpf: Kachel HULL_U m lang; Spanten alle 0,6 m (40 je Kachel), Plattenstoesse alle 8 m,
        // Laengsnaehte bei 30 % und 60 % der Hoehe
        let hull_normal = normal_image(512, 2.0, |u, v| {
            let frame = (u * 40.0).fract();
            let dent = (frame * std::f32::consts::PI).sin() * -0.08; // "hungry horse": Beulen zwischen Spanten
            let seam_u = ((u * 3.0).fract() - 0.5).abs() > 0.497;
            let seam_v = (v - 0.3).abs() < 0.003 || (v - 0.6).abs() < 0.003;
            let weld = if seam_u || seam_v { 1.5 } else { 0.0 };
            dent * (0.5 + 0.5 * v) + weld + fbm(u, v, 32, 3, 77) * 0.3
        });
        // Lack: fast weiss (wird per Vertex-Farbe eingefaerbt), leichte Wolken, Schmutz in Ecken
        let paint_color = color_image(256, |u, v| {
            let n = 0.93 + (fbm(u, v, 6, 4, 61) - 0.5) * 0.1 + hash2((u * 256.0) as i32, (v * 256.0) as i32, 62) * 0.03;
            let streak = (fbm(u * 0.5, v * 6.0, 4, 3, 63) - 0.6).max(0.0) * 0.4;
            let g = (n - streak).clamp(0.0, 1.0);
            [g, g, g * 0.98]
        });
        // Plattenstoesse 2 x 1 m auf 4-m-Kachel, Nieten/Schweisspunkte nicht noetig
        let paint_normal = normal_image(256, 1.2, |u, v| {
            let su = (u * 2.0).fract();
            let sv = (v * 4.0).fract();
            let seam = su < 0.008 || sv < 0.012;
            (if seam { -1.5 } else { 0.0 }) + fbm(u, v, 24, 3, 64) * 0.4
        });
        let (day, glow) = window_textures();
        // Rauheit (G) / Metall (B): Glas sehr glatt -> spiegelt den Himmel, Wand matt lackiert
        let window_mr = {
            const W: u32 = 48;
            const H: u32 = 56;
            let mut data = Vec::with_capacity((W * H * 4) as usize);
            for y in 0..H {
                for x in 0..W {
                    let fx = x as f32 / W as f32;
                    let fy = y as f32 / H as f32;
                    let win = (0.12..0.88).contains(&fx) && (0.25..0.62).contains(&fy);
                    let frame = !win && (0.09..0.91).contains(&fx) && (0.21..0.66).contains(&fy);
                    let (r, m) = if win { (8u8, 0u8) } else if frame { (90, 180) } else { (140, 0) };
                    data.extend_from_slice(&[255, r, m, 255]);
                }
            }
            let mut img = Image::new(
                Extent3d { width: W, height: H, depth_or_array_layers: 1 },
                TextureDimension::D2,
                data,
                TextureFormat::Rgba8Unorm,
                RenderAssetUsages::RENDER_WORLD,
            );
            img.sampler = sampler_repeat();
            crate::coast::add_mipmaps(&mut img);
            img
        };
        // Container-Seite 12,2 x 2,6 m: 44 Sicken, Eckpfosten, Ober-/Unterrahmen
        let rib = |u: f32| {
            let x = (u * 44.0).fract();
            // Trapez: flach - Flanke - flach - Flanke
            ((x * 4.0).min(1.0) - ((x - 0.5) * 4.0).clamp(0.0, 1.0)).clamp(0.0, 1.0)
        };
        let box_normal = normal_image_wh(1024, 256, 3.0, |u, v| {
            if !(0.012..0.988).contains(&u) {
                return 1.4;
            }
            if v < 0.05 || v > 0.94 {
                return 1.2;
            }
            rib(u) * 0.8 + fbm(u * 4.0, v, 16, 3, 91) * 0.15
        });
        let box_color = crate::textures::color_image_wh(1024, 256, |u, v| {
            // Rostlaeufer unter dem Oberrahmen, Schmutz unten, verblasste Flaechen
            let streak = (fbm(u * 8.0, v * 0.6, 24, 3, 92) - 0.55).max(0.0) * 1.6 * (1.0 - v * 0.6);
            let fade = 0.9 + (fbm(u, v, 4, 3, 93) - 0.5) * 0.25;
            let dirt = ((v - 0.75) * 2.0).max(0.0) * 0.35;
            let frame = !(0.012..0.988).contains(&u) || v < 0.05 || v > 0.94;
            let g = (fade - dirt - if frame { 0.12 } else { 0.0 }).clamp(0.0, 1.0);
            [g * (1.0 - streak * 0.3) + streak * 0.25, g * (1.0 - streak * 0.55) + streak * 0.08, g * (1.0 - streak * 0.7)]
        });
        println!("Schiffstexturen in {:.2} s", t0.elapsed().as_secs_f32());
        ShipTex {
            hull_normal: images.add(hull_normal),
            paint_color: images.add(paint_color),
            paint_normal: images.add(paint_normal),
            window_day: images.add(day),
            box_color: images.add(box_color),
            box_normal: images.add(box_normal),
            window_glow: images.add(glow),
            window_mr: images.add(window_mr),
        }
    })
}

/// Rumpfform je Schiffsart: (Voelligkeit Bug, Querschnitt-Exponent mittschiffs, Steven-Neigung, Spiegel)
fn hull_style(t: &ShipType) -> (f32, f32, f32, f32) {
    match t.role {
        Role::Binnenschiff => (0.08, 10.0, 0.15, 0.95),
        Role::Tanker => (0.18, 9.0, 0.25, 0.85),
        Role::Containerschiff => (0.28, 6.0, 0.45, 0.8),
        Role::Faehre => (0.3, 5.0, 0.55, 0.9),
        Role::Schlepper => (0.4, 3.5, 0.3, 0.85),
        Role::Segelboot => (0.5, 2.4, 0.6, 0.55),
        Role::Raddampfer | Role::Kursschiff => (0.3, 4.0, 0.6, 0.75),
        Role::Motoryacht => (0.45, 2.6, 1.0, 0.95),
        Role::Fischkutter => (0.4, 2.8, 0.25, 0.7),
        _ => (0.42, 3.0, 0.7, 0.8),
    }
}

/// Glatter Rumpf aus Spanten (Loft). Gibt auch die Deckskontur (Halbbreite je z) zurueck.
fn build_hull(b: &mut Builder, t: &ShipType) -> Vec<(f32, f32, f32)> {
    let (l, beam, f, d) = (t.length, t.beam, t.freeboard, t.draft);
    let (fine, n_mid, rake, transom) = hull_style(t);
    const STATIONS: usize = 48;
    const SEC: usize = 14; // Punkte je Halbspant (Deck -> Kiel)
    let top = f * 1.3;
    let bottom = -d;
    let mut rings: Vec<Vec<u32>> = Vec::new();
    let mut deck_line = Vec::new();
    for s in 0..=STATIONS {
        // Stationen zu den Enden hin dichter
        let u = s as f32 / STATIONS as f32;
        let t01 = 0.5 - 0.5 * (u * std::f32::consts::PI).cos();
        let z0 = l * 0.5 - t01 * l;
        let bow = ((t01 - (1.0 - fine)) / fine).clamp(0.0, 1.0);
        let stern = ((0.1 - t01) / 0.1).clamp(0.0, 1.0);
        // Halbbreite: am Bug spitz (Kreisbogen), am Heck leicht eingezogen
        let hw = beam * 0.5 * (1.0 - bow * bow).max(0.0).sqrt().max(0.015) * (1.0 - (1.0 - transom) * stern);
        let deck = f + f * 0.3 * bow * bow + f * 0.06 * stern;
        let keel = bottom + d * 0.65 * bow.powf(1.5) + d * 0.45 * stern * stern;
        // Querschnitt wird zum Bug V-foermig
        let n = n_mid + (2.0 - n_mid) * bow;
        deck_line.push((z0, hw, deck));
        let mut ring = Vec::new();
        for side in [-1.0f32, 1.0] {
            for k in 0..=SEC {
                let k = if side < 0.0 { k } else { SEC - k };
                let th = k as f32 / SEC as f32 * std::f32::consts::FRAC_PI_2;
                let (c, sn) = (th.cos(), th.sin());
                let x = hw * c.powf(2.0 / n) * side;
                let y = deck - (deck - keel) * sn.powf(2.0 / n);
                // Steven: am Bug oben weiter vorn
                let z = z0 - rake * (y - keel) * bow * bow;
                let p = Vec3::new(x, y, z);
                let v = (top - y) / (top - bottom);
                ring.push(b.vert(p, Vec3::new(x, 0.0, 0.0), Vec2::new(z / HULL_U, v), Color::WHITE));
            }
        }
        rings.push(ring);
    }
    let rl = rings[0].len();
    for s in 0..STATIONS {
        for k in 0..rl - 1 {
            let (a, bb) = (rings[s][k], rings[s][k + 1]);
            let (c, dd) = (rings[s + 1][k], rings[s + 1][k + 1]);
            b.tri(a, c, bb);
            b.tri(bb, c, dd);
        }
    }
    smooth_normals(b);
    // Spiegel (Heck) danach als eigene, flache Flaeche (sonst dunkler Keil durch geglaettete Normalen)
    let r0: Vec<Vec3> = rings[0].iter().map(|&i| Vec3::from(b.pos[i as usize])).collect();
    let centre_pos = Vec3::new(0.0, (deck_line[0].2 + bottom) * 0.5, deck_line[0].0);
    let v_of = |y: f32| (top - y) / (top - bottom);
    let cidx = b.vert(centre_pos, Vec3::Z, Vec2::new(0.0, v_of(centre_pos.y)), Color::WHITE);
    let ids: Vec<u32> = r0.iter().map(|p| b.vert(*p, Vec3::Z, Vec2::new(p.x / HULL_U, v_of(p.y)), Color::WHITE)).collect();
    for k in 0..ids.len() - 1 {
        b.tri(cidx, ids[k], ids[k + 1]);
    }
    // oben zwischen den Deckskanten schliessen (sonst klafft ein Dreieck im Spiegel)
    b.tri(cidx, ids[ids.len() - 1], ids[0]);
    deck_line
}

/// Rumpf aus den Spanten des Plans (gleiche Form wie in der Physik). Planrahmen: x ab Heck, z ab Basis.
fn plan_hull(b: &mut Builder, t: &ShipType, id: &str) -> Option<Vec<(f32, f32, f32)>> {
    const PUNKTE: usize = 24;
    let sp = crate::planphysik::spanten(id, PUNKTE)?;
    let (top, bottom) = (t.freeboard * 1.3, -t.draft);
    let v_of = |y: f32| (top - y) / (top - bottom);
    let mut line = Vec::new();
    let mut rings: Vec<Vec<u32>> = Vec::new();
    for (x, pts) in &sp {
        let z = t.length * 0.5 - x;
        let deck = pts[PUNKTE - 1];
        line.push((z, deck.x.max(0.015), deck.y - t.draft));
        // Ring: Bb-Deckskante -> Kiel -> Stb-Deckskante
        let ring = (0..PUNKTE)
            .rev()
            .map(|k| (-1.0f32, k))
            .chain((0..PUNKTE).map(|k| (1.0, k)))
            .map(|(side, k)| {
                let y = pts[k].y - t.draft;
                b.vert(Vec3::new(side * pts[k].x, y, z), Vec3::new(side, 0.0, 0.0), Vec2::new(z / HULL_U, v_of(y)), Color::WHITE)
            })
            .collect();
        rings.push(ring);
    }
    for w in rings.windows(2) {
        for k in 0..w[0].len() - 1 {
            b.tri(w[0][k], w[1][k], w[0][k + 1]);
            b.tri(w[0][k + 1], w[1][k], w[1][k + 1]);
        }
    }
    smooth_normals(b);
    // Heckspiegel
    let r0: Vec<Vec3> = rings[0].iter().map(|&i| Vec3::from(b.pos[i as usize])).collect();
    let mid = Vec3::new(0.0, (line[0].2 + r0[PUNKTE].y) * 0.5, line[0].0);
    let c = b.vert(mid, Vec3::Z, Vec2::new(0.0, v_of(mid.y)), Color::WHITE);
    let ids: Vec<u32> = r0.iter().map(|p| b.vert(*p, Vec3::Z, Vec2::new(p.x / HULL_U, v_of(p.y)), Color::WHITE)).collect();
    for k in 0..ids.len() {
        b.tri(c, ids[k], ids[(k + 1) % ids.len()]);
    }
    Some(line)
}

/// Glatte Normalen aus den Dreiecken (nur fuer den Rumpf, der als letztes gebaut wurde).
fn smooth_normals(b: &mut Builder) {
    let mut acc = vec![Vec3::ZERO; b.pos.len()];
    for t in b.idx.chunks_exact(3) {
        let (a, c, d) = (Vec3::from(b.pos[t[0] as usize]), Vec3::from(b.pos[t[1] as usize]), Vec3::from(b.pos[t[2] as usize]));
        let n = (c - a).cross(d - a);
        for &i in t {
            acc[i as usize] += n;
        }
    }
    for (i, n) in acc.into_iter().enumerate() {
        b.nrm[i] = n.normalize_or(Vec3::Y).to_array();
    }
}

/// Deck als Flaeche entlang der Deckskontur, Reling an Bord.
fn build_deck(paint: &mut Builder, metal: &mut Builder, line: &[(f32, f32, f32)], deck_c: Color, rail: bool) {
    for w in line.windows(2) {
        let (z0, h0, y0) = w[0];
        let (z1, h1, y1) = w[1];
        paint.quad(
            [Vec3::new(-h0, y0, z0), Vec3::new(h0, y0, z0), Vec3::new(h1, y1, z1), Vec3::new(-h1, y1, z1)],
            deck_c,
        );
    }
    if !rail {
        return;
    }
    let steel = Color::srgb(0.85, 0.86, 0.88);
    let mut last: Option<(Vec3, Vec3)> = None;
    let step = (line.len() / 24).max(1);
    for (i, &(z, h, y)) in line.iter().enumerate() {
        let l = Vec3::new(-h * 0.97, y, z);
        let r = Vec3::new(h * 0.97, y, z);
        if i % step == 0 {
            metal.rod(l, l + Vec3::Y * 1.0, 0.025, steel);
            metal.rod(r, r + Vec3::Y * 1.0, 0.025, steel);
        }
        if let Some((pl, pr)) = last {
            metal.rod(pl + Vec3::Y * 1.0, l + Vec3::Y * 1.0, 0.03, steel);
            metal.rod(pr + Vec3::Y * 1.0, r + Vec3::Y * 1.0, 0.03, steel);
            metal.rod(pl + Vec3::Y * 0.5, l + Vec3::Y * 0.5, 0.018, steel);
            metal.rod(pr + Vec3::Y * 0.5, r + Vec3::Y * 0.5, 0.018, steel);
        }
        last = Some((l, r));
    }
}

/// Aufbau mit Fensterreihen: Kasten, darauf je Deck ein Fensterband (UV in Kacheln 2,4 x 2,8 m).
fn house(win: &mut Builder, paint: &mut Builder, center_bottom: Vec3, size: Vec3, wall: Color, roof: Color) {
    let c = center_bottom + Vec3::Y * size.y * 0.5;
    let start = win.pos.len();
    // leicht abgerundete Kanten (Stahlaufbauten sind nie messerscharf)
    win.rounded(c, size * 0.5, 0.12, Quat::IDENTITY, wall);
    // UV auf Fensterkacheln: u entlang der Wand, v ab Oberkante je Deck (2,8 m) - Fensterband passt
    let top = c.y + size.y * 0.5;
    for i in start..win.uv.len() {
        let p = win.pos[i];
        win.uv[i] = [(p[0] + p[2]) / 2.4, (top - p[1]) / 2.8];
    }
    // Dach als lackierte Platte mit Ueberstand
    paint.cuboid(c + Vec3::Y * (size.y * 0.5 + 0.08), Vec3::new(size.x + 0.3, 0.16, size.z + 0.3), roof);
}

/// Bruecke: Kasten mit Fensterband rundum (schraeg gestellt wirkt durch dunkles Band), Nocken links/rechts.
fn bridge(win: &mut Builder, paint: &mut Builder, center_bottom: Vec3, width: f32, depth: f32, wings: f32, wall: Color) {
    house(win, paint, center_bottom, Vec3::new(width, 2.8, depth), wall, wall);
    // Sonnenblende ueber den Frontfenstern (Dachueberstand nach vorn, leicht abfallend)
    let front = center_bottom.z - depth * 0.5;
    paint.rounded(
        Vec3::new(center_bottom.x, center_bottom.y + 2.82, front - 0.35),
        Vec3::new(width * 0.5 + 0.1, 0.07, 0.5),
        0.15,
        Quat::from_rotation_x(-0.12),
        wall,
    );
    if wings > 0.0 {
        let y = center_bottom.y + 1.3;
        for s in [-1.0, 1.0] {
            paint.cuboid(
                Vec3::new(s * (width * 0.5 + wings * 0.5), y, center_bottom.z - depth * 0.3),
                Vec3::new(wings, 0.25, depth * 0.35),
                wall,
            );
        }
    }
}

fn funnel(paint: &mut Builder, base: Vec3, r: f32, h: f32, body: Color, cap: Color) {
    paint.frustum(base, r * 1.1, r * 0.85, h * 0.85, 14, body);
    paint.frustum(base + Vec3::Y * h * 0.85, r * 0.85, r * 0.8, h * 0.15, 14, cap);
}

fn mast(metal: &mut Builder, paint: &mut Builder, base: Vec3, h: f32, radar: bool) {
    let steel = Color::srgb(0.88, 0.88, 0.9);
    metal.rod(base, base + Vec3::Y * h, 0.08 + h * 0.008, steel);
    metal.rod(base + Vec3::new(-h * 0.15, h * 0.7, 0.0), base + Vec3::new(h * 0.15, h * 0.7, 0.0), 0.04, steel);
    if radar {
        paint.cuboid(base + Vec3::Y * (h * 0.55), Vec3::new(h * 0.35, 0.12, 0.25), Color::srgb(0.15, 0.15, 0.17));
    }
    // Antennen
    metal.rod(base + Vec3::new(0.2, h, 0.0), base + Vec3::new(0.2, h + h * 0.25, 0.0), 0.015, steel);
}

/// Tuer mit Rahmen, Griff und Schwelle an einer Seitenwand (sx = -1/1: Wand bei x = sx * half_x).
fn door(paint: &mut Builder, metal: &mut Builder, x_wall: f32, sx: f32, y0: f32, z: f32, wall: Color) {
    let frame = Color::srgb(0.55, 0.56, 0.57);
    let leaf = Color::srgb(
        wall.to_srgba().red * 0.86,
        wall.to_srgba().green * 0.86,
        wall.to_srgba().blue * 0.86,
    );
    let x = x_wall + sx * 0.02;
    paint.cuboid(Vec3::new(x, y0 + 0.98, z), Vec3::new(0.06, 2.0, 0.98), frame);
    paint.cuboid(Vec3::new(x + sx * 0.03, y0 + 1.0, z), Vec3::new(0.04, 1.8, 0.82), leaf);
    // kleines Bullauge in der Tuer
    paint.cuboid(Vec3::new(x + sx * 0.055, y0 + 1.5, z), Vec3::new(0.02, 0.3, 0.3), Color::srgb(0.05, 0.07, 0.09));
    metal.rod(Vec3::new(x + sx * 0.09, y0 + 1.0, z - 0.3), Vec3::new(x + sx * 0.09, y0 + 1.0, z - 0.18), 0.02, frame);
    paint.cuboid(Vec3::new(x + sx * 0.03, y0 + 0.06, z), Vec3::new(0.12, 0.12, 1.0), frame);
}

/// Tueren an beiden Seiten eines Aufbaus (hinteres Drittel).
fn house_doors(paint: &mut Builder, metal: &mut Builder, center_bottom: Vec3, size: Vec3, wall: Color) {
    let decks = (size.y / 2.7).round().max(1.0) as i32;
    for d in 0..decks {
        for sx in [-1.0f32, 1.0] {
            door(paint, metal, sx * size.x * 0.5, sx, center_bottom.y + d as f32 * 2.8, center_bottom.z + size.z * 0.32, wall);
        }
    }
}

/// Rettungsinsel-Behaelter (weisse Kapseln mit Baendern) in Halterung an der Seite.
fn liferafts(paint: &mut Builder, metal: &mut Builder, x: f32, y: f32, z0: f32, n: usize) {
    let white = Color::srgb(0.93, 0.93, 0.9);
    let band = Color::srgb(0.2, 0.22, 0.25);
    let cradle = Color::srgb(0.6, 0.62, 0.63);
    for k in 0..n {
        let z = z0 + k as f32 * 1.6;
        let c = Vec3::new(x, y + 0.45, z);
        paint.cylinder(c - Vec3::Z * 0.65, c + Vec3::Z * 0.65, 0.33, 14, white);
        for dz in [-0.35f32, 0.35] {
            paint.cylinder(c + Vec3::Z * (dz - 0.03), c + Vec3::Z * (dz + 0.03), 0.345, 14, band);
        }
        // Wiege
        for dz in [-0.45f32, 0.45] {
            metal.rod(Vec3::new(x - 0.3, y, z + dz), Vec3::new(x - 0.3, y + 0.35, z + dz), 0.03, cradle);
            metal.rod(Vec3::new(x + 0.3, y, z + dz), Vec3::new(x + 0.3, y + 0.35, z + dz), 0.03, cradle);
        }
        metal.rod(Vec3::new(x - 0.3, y + 0.05, z0 - 0.8), Vec3::new(x - 0.3, y + 0.05, z0 + n as f32 * 1.6 - 0.8), 0.03, cradle);
        metal.rod(Vec3::new(x + 0.3, y + 0.05, z0 - 0.8), Vec3::new(x + 0.3, y + 0.05, z0 + n as f32 * 1.6 - 0.8), 0.03, cradle);
    }
}

/// Doppelpoller.
fn bollard(paint: &mut Builder, p: Vec3, s: f32) {
    let c = Color::srgb(0.16, 0.17, 0.18);
    paint.cuboid(p + Vec3::Y * 0.04 * s, Vec3::new(0.6, 0.08, 1.3) * s, c);
    for dz in [-0.38f32, 0.38] {
        let b = p + Vec3::new(0.0, 0.08 * s, dz * s);
        paint.cylinder(b, b + Vec3::Y * 0.5 * s, 0.17 * s, 12, c);
        paint.cylinder(b + Vec3::Y * 0.5 * s, b + Vec3::Y * 0.56 * s, 0.22 * s, 12, c);
    }
}

/// Pilzluefter (Rohr mit Kappe).
fn vent(paint: &mut Builder, p: Vec3, r: f32, c: Color) {
    paint.cylinder(p, p + Vec3::Y * r * 3.0, r, 12, c);
    paint.frustum(p + Vec3::Y * r * 3.0, r * 1.6, r * 0.4, r * 0.9, 12, c);
}

/// Ankerwinde mit Kettentrommeln, Kettenstopper und Ketten zu den Klusen.
fn windlass(paint: &mut Builder, metal: &mut Builder, z: f32, y: f32, hw: f32, s: f32) {
    let grey = Color::srgb(0.32, 0.36, 0.34);
    let chain = Color::srgb(0.22, 0.2, 0.18);
    paint.cuboid(Vec3::new(0.0, y + 0.35 * s, z), Vec3::new(1.2 * s, 0.7 * s, 1.0 * s), grey);
    for sx in [-1.0f32, 1.0] {
        let c = Vec3::new(sx * 1.1 * s, y + 0.55 * s, z);
        paint.cylinder(c - Vec3::X * 0.35 * s, c + Vec3::X * 0.35 * s, 0.45 * s, 16, grey);
        paint.cylinder(c - Vec3::X * 0.4 * s, c - Vec3::X * 0.32 * s, 0.6 * s, 16, grey);
        // Kette zur Klüse am Bug
        let end = Vec3::new(sx * hw * 0.5, y + 0.05, z - 3.0 * s);
        metal.rod(c + Vec3::new(0.0, 0.3 * s, 0.0), end, 0.035 * s.max(0.6), chain);
        paint.cylinder(end, end + Vec3::Y * 0.12, 0.35 * s, 12, grey);
    }
}

/// Typische Decksausruestung: Poller vorn/achtern, Luefter, Ankerwinde (nur groessere Schiffe).
fn deck_fittings(paint: &mut Builder, metal: &mut Builder, line: &[(f32, f32, f32)], l: f32) {
    let s = (l / 120.0).clamp(0.35, 1.3);
    let n = line.len();
    // Poller paarweise an Bug- und Heckbereich
    for &i in &[1usize, 3, n - 4, n - 7] {
        let (z, h, y) = line[i.min(n - 1)];
        for sx in [-1.0f32, 1.0] {
            bollard(paint, Vec3::new(sx * (h - 0.9 * s).max(0.3), y, z), s);
        }
    }
    if l > 30.0 {
        let (zb, hb, yb) = line[n - 6];
        windlass(paint, metal, zb + 2.0 * s, yb, hb.max(1.5), s);
        let vc = Color::srgb(0.85, 0.85, 0.82);
        for &i in &[n / 5, n / 3] {
            let (z, h, y) = line[i];
            vent(paint, Vec3::new(h * 0.6, y, z), 0.25 * s, vc);
            vent(paint, Vec3::new(-h * 0.6, y, z + 1.5 * s), 0.25 * s, vc);
        }
    }
}

/// Schornstein-Details: Abgasrohre oben, Steigleiter.
fn funnel_details(metal: &mut Builder, base: Vec3, r: f32, h: f32) {
    let soot = Color::srgb(0.12, 0.11, 0.1);
    for (dx, dz, rr) in [(-0.3f32, 0.1f32, 0.22f32), (0.3, 0.1, 0.22), (0.0, -0.35, 0.15)] {
        let p = base + Vec3::new(dx * r, h, dz * r);
        metal.cylinder(p - Vec3::Y * 0.3, p + Vec3::Y * (0.8 + r * 0.3), rr * r, 10, soot);
    }
    let steel = Color::srgb(0.7, 0.7, 0.7);
    let z = base.z + r * 0.95;
    for sx in [-0.2f32, 0.2] {
        metal.rod(Vec3::new(base.x + sx, base.y, z), Vec3::new(base.x + sx, base.y + h * 0.95, z), 0.025, steel);
    }
    let mut y = base.y + 0.3;
    while y < base.y + h * 0.95 {
        metal.rod(Vec3::new(base.x - 0.2, y, z), Vec3::new(base.x + 0.2, y, z), 0.015, steel);
        y += 0.35;
    }
}

/// Mastaufbau mit Radarantenne (Balken auf Sockel), Toplicht, Horn, Antennen.
fn mast_details(metal: &mut Builder, paint: &mut Builder, top: Vec3, s: f32) {
    let dark = Color::srgb(0.12, 0.12, 0.13);
    let white = Color::srgb(0.92, 0.92, 0.9);
    // Topplicht
    paint.cylinder(top, top + Vec3::Y * 0.3 * s, 0.12 * s, 10, white);
    // Horn
    paint.frustum(top + Vec3::new(0.0, -0.8 * s, 0.25 * s), 0.08 * s, 0.18 * s, 0.4 * s, 10, Color::srgb(0.8, 0.8, 0.78));
    // UKW-Peitschen und GPS-Pilze
    for dx in [-0.6f32, 0.6] {
        metal.rod(top + Vec3::new(dx * s, -0.5 * s, 0.0), top + Vec3::new(dx * s, 2.5 * s, 0.0), 0.012, white);
        paint.cylinder(top + Vec3::new(dx * 1.3 * s, -0.5 * s, 0.2), top + Vec3::new(dx * 1.3 * s, -0.4 * s, 0.2), 0.12 * s, 10, white);
    }
    metal.rod(top + Vec3::new(0.0, -0.5 * s, -0.3), top + Vec3::new(0.0, 0.6 * s, -0.3), 0.012, dark);
}

/// Laschbruecken zwischen Containerbays (Stahlgeruest mit Laufgang).
fn lashing_bridge(metal: &mut Builder, paint: &mut Builder, z: f32, y: f32, width: f32, h: f32) {
    let c = Color::srgb(0.85, 0.75, 0.15);
    let n = (width / 2.5) as i32;
    for k in 0..=n {
        let x = -width * 0.5 + k as f32 * width / n as f32;
        metal.rod(Vec3::new(x, y, z), Vec3::new(x, y + h, z), 0.07, c);
    }
    for lev in 1..=((h / 2.6) as i32) {
        let yy = y + lev as f32 * 2.6;
        paint.cuboid(Vec3::new(0.0, yy, z), Vec3::new(width, 0.08, 0.6), Color::srgb(0.4, 0.4, 0.38));
        metal.rod(Vec3::new(-width * 0.5, yy + 1.0, z - 0.3), Vec3::new(width * 0.5, yy + 1.0, z - 0.3), 0.025, c);
    }
}

/// Ein Aufbau aus dem Plan: Name, Laenge x0..x1 ab Heck, Hoehe z0..z1 ueber Basis, Querlage y0..y1.
struct PlanAufbau {
    name: String,
    x0: f32,
    x1: f32,
    z0: f32,
    z1: f32,
    y0: f32,
    y1: f32,
    beidseitig: bool,
}

fn plan_aufbauten_lesen(id: &str) -> Vec<PlanAufbau> {
    let Some(text) = crate::planphysik::plan_text(id) else { return Vec::new() };
    let mut drin = false;
    let mut out = Vec::new();
    for z in text.lines().map(str::trim) {
        if z.starts_with('[') {
            drin = z.starts_with("[aufbauten]");
            continue;
        }
        if !drin || z.is_empty() || z.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = z.split(';').map(str::trim).collect();
        if f.len() < 3 {
            continue;
        }
        let n: Vec<f32> = f[1].split_whitespace().filter_map(|v| v.parse().ok()).collect();
        if n.len() < 4 {
            continue;
        }
        let quer = f[2];
        let beidseitig = quer.contains("beidseitig");
        let zahl = quer.split_whitespace().next().unwrap_or("0");
        let (y0, y1) = match zahl.split_once("..") {
            Some((a, b)) => (a.parse().unwrap_or(0.0), b.parse().unwrap_or(0.0)),
            None => {
                let h: f32 = zahl.parse().unwrap_or(0.0);
                (-h, h)
            }
        };
        out.push(PlanAufbau { name: f[0].to_lowercase(), x0: n[0], x1: n[1], z0: n[2], z1: n[3], y0, y1, beidseitig });
    }
    out
}

/// Aufbauten nach dem Plan (Lage und Masse aus [aufbauten]); Ausruestung nach Art des Aufbaus.
#[allow(clippy::too_many_arguments)]
fn plan_aufbauten(t: &ShipType, id: &str, seed: u32, windows: &mut Builder, paint: &mut Builder, metal: &mut Builder, cargo: &mut Builder) {
    let (l, b, f) = (t.length, t.beam, t.freeboard);
    let white = Color::srgb(0.95, 0.95, 0.94);
    let black = Color::srgb(0.08, 0.08, 0.09);
    let wall = if matches!(t.role, Role::Schlepper | Role::Seenotretter) { t.upper } else { white };
    let aufbauten = plan_aufbauten_lesen(id);
    // Planrahmen -> Modell: z = L/2 - x, y = Hoehe ueber Basis - Tiefgang
    let mz = |x: f32| l * 0.5 - x;
    let my = |zb: f32| zb - t.draft;
    // hoechster bewohnter Aufbau (Bruecke) fuer Mast und Rettungsinseln
    let mut bruecke: Option<(Vec3, Vec3)> = None;
    for a in &aufbauten {
        let n = a.name.as_str();
        let (zc, len) = (mz((a.x0 + a.x1) * 0.5), (a.x1 - a.x0).abs());
        let (yb, h) = (my(a.z0), a.z1 - a.z0);
        let breite = (a.y1 - a.y0).abs();
        let xc = (a.y0 + a.y1) * 0.5;
        if n.contains("fender") || h < 0.1 || len < 0.1 {
            continue;
        }
        if n.contains("container") {
            // Containerstapel 40 Fuss (12,2 x 2,44 x 2,59 m) in Bays, Laschbruecken dazwischen
            let colours = [
                Color::srgb(0.72, 0.18, 0.12),
                Color::srgb(0.12, 0.32, 0.58),
                Color::srgb(0.18, 0.48, 0.24),
                Color::srgb(0.85, 0.6, 0.12),
                Color::srgb(0.55, 0.55, 0.55),
                Color::srgb(0.58, 0.28, 0.48),
                Color::srgb(0.9, 0.9, 0.88),
            ];
            let rows = (breite / 2.5) as i32;
            let bays = (len / 12.8) as i32;
            let lagen_max = ((h / 2.6) as i32).max(1);
            for bay in 0..bays {
                let z = mz(a.x0) - 12.8 * bay as f32 - 6.4;
                lashing_bridge(metal, paint, z + 6.4, yb, breite * 0.98, 5.4);
                let lagen = 1 + ((seed as i32 + bay * 7) % lagen_max);
                for r in 0..rows {
                    let x = (r as f32 - (rows - 1) as f32 * 0.5) * 2.5;
                    for lage in 0..lagen {
                        let k = (seed as i32 * 31 + bay * 17 + r * 7 + lage * 3).unsigned_abs() as usize;
                        cargo.cuboid(Vec3::new(x, yb + 1.3 + lage as f32 * 2.62, z), Vec3::new(2.42, 2.58, 12.1), colours[k % colours.len()]);
                    }
                }
            }
            continue;
        }
        if n.contains("schornstein") || n.contains("kamin") {
            let r = (breite * 0.5).max(0.3).min(len * 0.5);
            funnel(paint, Vec3::new(xc, yb, zc), r, h, t.hull, black);
            funnel_details(metal, Vec3::new(xc, yb, zc), r, h);
            continue;
        }
        if n.contains("laderaum") || n.contains("luke") {
            let k = ((len / 7.0) as i32).max(1);
            for i in 0..k {
                let z = mz(a.x0) - (i as f32 + 0.5) * len / k as f32;
                paint.cuboid(Vec3::new(xc, yb + h * 0.5, z), Vec3::new(breite, h, len / k as f32 - 0.25), Color::srgb(0.3, 0.32, 0.3));
            }
            continue;
        }
        if n.contains("laufsteg") {
            let cw = Color::srgb(0.7, 0.7, 0.66);
            let pipe = Color::srgb(0.55, 0.57, 0.5);
            paint.cuboid(Vec3::new(xc + breite * 1.5, my(a.z1), zc), Vec3::new(1.2, 0.1, len), cw);
            for dx in [-2.5f32, -1.2, 0.0, 1.2] {
                metal.rod(Vec3::new(dx, yb + 0.6, mz(a.x0)), Vec3::new(dx, yb + 0.6, mz(a.x1)), 0.25, pipe);
            }
            let mut z = mz(a.x0);
            while z > mz(a.x1) {
                metal.rod(Vec3::new(xc + breite * 1.5, yb, z), Vec3::new(xc + breite * 1.5, my(a.z1), z), 0.09, cw);
                z -= 6.0;
            }
            continue;
        }
        // bewohnte Raeume zuerst erkennen ("Steuerhaus (Bruecke ueber Radkaesten)" ist kein Radkasten)
        let bewohnt = n.contains("steuer") || n.contains("brück") || n.contains("salon") || n.contains("haus") || n.contains("wohnung") || n.contains("deck");
        let radkasten = n.contains("radk") && !bewohnt;
        let massiv = !bewohnt && (n.contains("winde") || n.contains("back") || n.contains("schnellboot")) || n.contains("fahrzeug");
        let farbe = if n.contains("schnellboot") {
            Color::srgb(0.95, 0.45, 0.05)
        } else if n.contains("fahrzeug") {
            t.hull
        } else if n.contains("back") {
            Color::srgb(0.45, 0.47, 0.46)
        } else {
            wall
        };
        let seiten: Vec<f32> = if a.beidseitig { vec![-1.0, 1.0] } else { vec![0.0] };
        for sd in seiten {
            let (x, w) = if sd == 0.0 { (xc, breite) } else { (sd * (a.y0 + a.y1) * 0.5, breite) };
            if radkasten {
                // Radkasten: halbrundes Gehaeuse ueber dem Schaufelrad (Achse quer), Zierband aussen
                let r = (len * 0.5).min(h);
                let c = Vec3::new(x, my(a.z1) - r, zc);
                let half = Vec3::X * w * 0.5;
                paint.cylinder(c - half, c + half, r, 24, wall);
                paint.cylinder(c + half * sd.signum(), c + half * sd.signum() * 1.04, r * 0.55, 24, Color::srgb(0.75, 0.6, 0.15));
                continue;
            }
            if massiv {
                paint.rounded(Vec3::new(x, yb + h * 0.5, zc), Vec3::new(w * 0.5, h * 0.5, len * 0.5), 0.08, Quat::IDENTITY, farbe);
                continue;
            }
            // bewohnt: Fensterbaender je Deck, Dach, Tueren
            house(windows, paint, Vec3::new(x, yb, zc), Vec3::new(w, h, len), wall, wall);
            if h > 1.8 && len > 3.0 {
                house_doors(paint, metal, Vec3::new(x, yb, zc), Vec3::new(w, h, len), wall);
            }
            if n.contains("brück") || n.contains("steuer") {
                // Sonnenblende ueber der Front (Bug = -z)
                paint.rounded(Vec3::new(x, yb + h + 0.02, zc - len * 0.5 - 0.35), Vec3::new(w * 0.5 + 0.1, 0.07, 0.5), 0.15, Quat::from_rotation_x(-0.12), wall);
                let oben = yb + h;
                if bruecke.is_none_or(|(p, _)| oben > p.y) {
                    bruecke = Some((Vec3::new(x, oben, zc), Vec3::new(w, h, len)));
                }
            }
        }
    }
    if let Some((top, size)) = bruecke {
        let s = (l / 60.0).clamp(0.4, 1.2);
        let mh = (l * 0.05).clamp(2.5, 8.0);
        mast(metal, paint, top + Vec3::Z * size.z * 0.2, mh, true);
        mast_details(metal, paint, top + Vec3::new(0.0, mh, size.z * 0.2), s);
        if l > 25.0 {
            for sd in [-1.0f32, 1.0] {
                liferafts(paint, metal, sd * (size.x * 0.5 + 0.6), top.y - 2.0, top.z + size.z * 0.2, if l > 100.0 { 3 } else { 1 });
            }
        }
    }
    // Schlepper: durchgehender Gummifender knapp unter Deck
    if t.role == Role::Schlepper {
        let rubber = Color::srgb(0.07, 0.07, 0.075);
        let n = 24;
        for i in 0..n {
            let (a0, a1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            let p = |a: f32| {
                let z = l * 0.5 - a * l;
                let bow = ((a - 0.6) / 0.4).max(0.0);
                Vec3::new(b * 0.5 * (1.0 - bow * bow).max(0.0).sqrt() + 0.2, f - 0.45, z)
            };
            for sd in [-1.0f32, 1.0] {
                let (q0, q1) = (p(a0), p(a1));
                paint.cylinder(Vec3::new(sd * q0.x, q0.y, q0.z), Vec3::new(sd * q1.x, q1.y, q1.z), 0.42, 10, rubber);
            }
        }
    }
}

/// Komplettes Modell.
pub fn build(t: &ShipType, seed: u32) -> ShipParts {
    let mut hull = Builder::default();
    let mut paint = Builder::default();
    let mut windows = Builder::default();
    let mut metal = Builder::default();
    let mut cargo = Builder::default();
    let (l, b, f) = (t.length, t.beam, t.freeboard);
    let line = t.plan.and_then(|id| plan_hull(&mut hull, t, id)).unwrap_or_else(|| build_hull(&mut hull, t));
    let deck_c = match t.role {
        Role::Segelboot => Color::srgb(0.72, 0.6, 0.42), // Teak
        Role::Tanker => Color::srgb(0.42, 0.22, 0.17), // typisches rotbraunes Tankdeck
        Role::Containerschiff | Role::Binnenschiff => Color::srgb(0.32, 0.38, 0.34),
        _ => Color::srgb(0.55, 0.57, 0.58),
    };
    build_deck(&mut paint, &mut metal, &line, deck_c, true);
    if l > 12.0 && !matches!(t.role, Role::Segelboot | Role::Motoryacht) {
        deck_fittings(&mut paint, &mut metal, &line, l);
    }
    let wall = t.upper;
    let white = Color::srgb(0.95, 0.95, 0.94);
    let black = Color::srgb(0.08, 0.08, 0.09);
    if let Some(id) = t.plan {
        plan_aufbauten(t, id, seed, &mut windows, &mut paint, &mut metal, &mut cargo);
    } else {
    match t.role {
        Role::Containerschiff => {
            let hz = l * 0.36;
            house(&mut windows, &mut paint, Vec3::new(0.0, f, hz), Vec3::new(b * 0.7, 11.2, 9.0), white, white);
            house_doors(&mut paint, &mut metal, Vec3::new(0.0, f, hz), Vec3::new(b * 0.7, 11.2, 9.0), white);
            bridge(&mut windows, &mut paint, Vec3::new(0.0, f + 11.2, hz - 1.0), b * 0.55, 6.0, b * 0.2, white);
            funnel(&mut paint, Vec3::new(0.0, f + 11.2, hz + 4.0), 1.6, 7.0, t.hull, black);
            funnel_details(&mut metal, Vec3::new(0.0, f + 11.2, hz + 4.0), 1.6, 7.0);
            mast(&mut metal, &mut paint, Vec3::new(0.0, f + 14.0, hz - 1.0), 6.0, true);
            mast_details(&mut metal, &mut paint, Vec3::new(0.0, f + 20.0, hz - 1.0), 1.0);
            for sx in [-1.0f32, 1.0] {
                liferafts(&mut paint, &mut metal, sx * (b * 0.35 + 0.5), f + 5.6, hz - 2.5, 3);
            }
            // Container einzeln: 40-Fuss (12,2 x 2,44 x 2,6), Luecken dazwischen
            let colours = [
                Color::srgb(0.72, 0.18, 0.12),
                Color::srgb(0.12, 0.32, 0.58),
                Color::srgb(0.18, 0.48, 0.24),
                Color::srgb(0.85, 0.6, 0.12),
                Color::srgb(0.55, 0.55, 0.55),
                Color::srgb(0.58, 0.28, 0.48),
                Color::srgb(0.9, 0.9, 0.88),
            ];
            let rows = ((b * 0.9) / 2.5) as i32;
            let bays = ((l * 0.56) / 12.8) as i32;
            for bay in 0..=bays {
                lashing_bridge(&mut metal, &mut paint, hz - 7.5 - 12.8 * bay as f32 + 0.1, f, b * 0.92, 6.3);
            }
            // Lukendeckel (Pontons mit Laengsrippen) unter jeder Bay
            let hatch = Color::srgb(0.36, 0.4, 0.38);
            for bay in 0..bays {
                let z = hz - 7.5 - 12.8 * bay as f32 - 6.4;
                paint.cuboid(Vec3::new(0.0, f + 0.45, z), Vec3::new(b * 0.84, 0.9, 12.2), hatch);
                for k in 0..4 {
                    let x = (k as f32 - 1.5) * b * 0.21;
                    paint.cuboid(Vec3::new(x, f + 0.93, z), Vec3::new(0.12, 0.06, 12.0), hatch);
                }
            }
            // Wellenbrecher vor der ersten Bay (V-Form)
            let zw = hz - 7.5 - 12.8 * bays as f32 - 1.5;
            for sx in [-1.0f32, 1.0] {
                let a = Vec3::new(0.0, f, zw - 3.0);
                let e = Vec3::new(sx * b * 0.46, f, zw);
                let mid = (a + e) * 0.5 + Vec3::Y * 1.6;
                let dir = e - a;
                let rot = Quat::from_rotation_y((-dir.z).atan2(dir.x));
                paint.rounded(mid, Vec3::new(dir.length() * 0.5, 1.6, 0.08), 0.04, rot, hatch);
                for k in 1..5 {
                    let p = a + dir * (k as f32 / 5.0);
                    metal.rod(p + Vec3::Z * 0.6, p + Vec3::new(0.0, 3.0, 0.1), 0.06, hatch);
                }
            }
            for bay in 0..bays {
                let z = hz - 7.5 - 12.8 * bay as f32 - 6.1;
                let tiers = 2 + ((seed as i32 + bay * 7) % 3);
                for r in 0..rows {
                    let x = (r as f32 - (rows - 1) as f32 * 0.5) * 2.5;
                    for tier in 0..tiers {
                        let h = (seed as i32 * 31 + bay * 17 + r * 7 + tier * 3).unsigned_abs() as usize;
                        cargo.cuboid(
                            Vec3::new(x, f + 2.25 + tier as f32 * 2.62, z),
                            Vec3::new(2.42, 2.58, 12.1),
                            colours[h % colours.len()],
                        );
                    }
                }
            }
        }
        Role::Tanker => {
            let hz = l * 0.38;
            house(&mut windows, &mut paint, Vec3::new(0.0, f, hz), Vec3::new(b * 0.65, 11.2, 11.0), white, white);
            house_doors(&mut paint, &mut metal, Vec3::new(0.0, f, hz), Vec3::new(b * 0.65, 11.2, 11.0), white);
            bridge(&mut windows, &mut paint, Vec3::new(0.0, f + 11.2, hz - 1.5), b * 0.5, 7.0, b * 0.22, white);
            funnel(&mut paint, Vec3::new(0.0, f + 11.2, hz + 5.0), 2.0, 8.0, t.hull, black);
            funnel_details(&mut metal, Vec3::new(0.0, f + 11.2, hz + 5.0), 2.0, 8.0);
            mast(&mut metal, &mut paint, Vec3::new(0.0, f + 14.0, hz - 1.5), 7.0, true);
            mast_details(&mut metal, &mut paint, Vec3::new(0.0, f + 21.0, hz - 1.5), 1.0);
            for sx in [-1.0f32, 1.0] {
                liferafts(&mut paint, &mut metal, sx * (b * 0.325 + 0.5), f + 5.6, hz - 3.0, 3);
            }
            // Tankdeck: Domluken und Luefterpfosten in Reihe
            for k in 0..8 {
                let z = l * 0.25 - k as f32 * l * 0.08;
                vent(&mut paint, Vec3::new(-5.0, f, z), 0.3, Color::srgb(0.6, 0.62, 0.56));
                paint.cylinder(Vec3::new(5.5, f, z), Vec3::new(5.5, f + 0.6, z), 0.5, 14, Color::srgb(0.6, 0.62, 0.56));
            }
            // Rohrleitungen laengs, Laufsteg, Manifold mittschiffs
            let pipe = Color::srgb(0.55, 0.57, 0.5);
            for x in [-2.5f32, -1.2, 0.0, 1.2] {
                metal.rod(Vec3::new(x, f + 0.8, l * 0.3), Vec3::new(x, f + 0.8, -l * 0.42), 0.25, pipe);
            }
            // Rohrboecke alle 6 m
            let (z_aft, z_fwd) = (l * 0.3, -l * 0.42);
            let mut z = z_aft;
            while z > z_fwd {
                paint.cuboid(Vec3::new(-0.6, f + 0.25, z), Vec3::new(4.6, 0.5, 0.3), pipe);
                z -= 6.0;
            }
            // Laufsteg (Catwalk) auf Stuetzen mit Gelaender
            let cw = Color::srgb(0.7, 0.7, 0.66);
            paint.cuboid(Vec3::new(3.5, f + 2.2, (z_aft + z_fwd) * 0.5), Vec3::new(1.2, 0.1, z_aft - z_fwd), cw);
            let mut z = z_aft;
            while z > z_fwd {
                metal.rod(Vec3::new(3.5, f, z), Vec3::new(3.5, f + 2.15, z), 0.09, cw);
                for sx in [-0.55f32, 0.55] {
                    metal.rod(Vec3::new(3.5 + sx, f + 2.2, z), Vec3::new(3.5 + sx, f + 3.2, z), 0.02, cw);
                }
                z -= 4.0;
            }
            for sx in [-0.55f32, 0.55] {
                metal.rod(Vec3::new(3.5 + sx, f + 3.2, z_aft), Vec3::new(3.5 + sx, f + 3.2, z_fwd), 0.025, cw);
                metal.rod(Vec3::new(3.5 + sx, f + 2.7, z_aft), Vec3::new(3.5 + sx, f + 2.7, z_fwd), 0.018, cw);
            }
            // Manifold mittschiffs: Querrohre zu beiden Seiten mit Flanschen, Schlauchkran
            for k in 0..4 {
                let zz = -1.5 + k as f32 * 1.0;
                metal.rod(Vec3::new(-b * 0.44, f + 1.2, zz), Vec3::new(b * 0.44, f + 1.2, zz), 0.2, pipe);
                for sx in [-1.0f32, 1.0] {
                    metal.cylinder(Vec3::new(sx * b * 0.44, f + 1.2, zz), Vec3::new(sx * (b * 0.44 + 0.1), f + 1.2, zz), 0.35, 12, pipe);
                }
            }
            for sx in [-1.0f32, 1.0] {
                let base = Vec3::new(sx * b * 0.3, f, 4.0);
                paint.cylinder(base, base + Vec3::Y * 4.0, 0.4, 12, Color::srgb(0.9, 0.8, 0.2));
                metal.rod(base + Vec3::Y * 3.6, base + Vec3::new(sx * 6.0, 6.5, -2.0), 0.15, Color::srgb(0.9, 0.8, 0.2));
            }
        }
        Role::Faehre => {
            let s = (l / 190.0).clamp(0.3, 1.0);
            let decks = if s > 0.6 { 5 } else { 2 };
            let len = l * 0.68;
            for k in 0..decks {
                let shrink = if k + 1 == decks { 0.6 } else { 1.0 - k as f32 * 0.04 };
                house(
                    &mut windows,
                    &mut paint,
                    Vec3::new(0.0, f + k as f32 * 2.8, l * 0.04),
                    Vec3::new(b * 0.92 * shrink.max(0.7), 2.8, len * shrink),
                    white,
                    white,
                );
            }
            let top = f + decks as f32 * 2.8;
            bridge(&mut windows, &mut paint, Vec3::new(0.0, top, -l * 0.22), b * 0.75, 8.0 * s.max(0.5), b * 0.12, white);
            funnel(&mut paint, Vec3::new(0.0, top, l * 0.22), 2.6 * s.max(0.5), 9.0 * s.max(0.5), t.hull, black);
            funnel_details(&mut metal, Vec3::new(0.0, top, l * 0.22), 2.6 * s.max(0.5), 9.0 * s.max(0.5));
            mast(&mut metal, &mut paint, Vec3::new(0.0, top + 2.8, -l * 0.2), 8.0 * s.max(0.5), true);
            mast_details(&mut metal, &mut paint, Vec3::new(0.0, top + 2.8 + 8.0 * s.max(0.5), -l * 0.2), s.max(0.5));
            house_doors(&mut paint, &mut metal, Vec3::new(0.0, f, l * 0.04), Vec3::new(b * 0.92, 2.8, len), white);
            if s <= 0.6 {
                for sx in [-1.0f32, 1.0] {
                    liferafts(&mut paint, &mut metal, sx * (b * 0.3), top, l * 0.05, 2);
                }
            }
            // Rettungsboote orange an beiden Seiten
            let n_boats = if s > 0.6 { 4 } else { 1 };
            for k in 0..n_boats {
                for sd in [-1.0, 1.0] {
                    paint.cuboid(
                        Vec3::new(sd * (b * 0.46), f + 3.4 * s.max(0.6) * 1.5, l * 0.2 - k as f32 * 10.0),
                        Vec3::new(2.2, 2.0, 8.0),
                        Color::srgb(0.95, 0.45, 0.05),
                    );
                }
            }
        }
        Role::Binnenschiff => {
            // Laderaum mit Lukendeckeln (Riffelung durch Einzelteile)
            let n = 10;
            for k in 0..n {
                let z = l * 0.3 - (l * 0.7) * (k as f32 + 0.5) / n as f32;
                paint.cuboid(Vec3::new(0.0, f + 0.75, z), Vec3::new(b * 0.86, 1.5, l * 0.7 / n as f32 - 0.25), Color::srgb(0.3, 0.32, 0.3));
            }
            house(&mut windows, &mut paint, Vec3::new(0.0, f, l * 0.41), Vec3::new(b * 0.75, 2.8, 9.0), white, Color::srgb(0.3, 0.3, 0.3));
            bridge(&mut windows, &mut paint, Vec3::new(0.0, f + 2.8, l * 0.42), 4.2, 3.6, 0.0, white);
            mast(&mut metal, &mut paint, Vec3::new(0.0, f + 5.6, l * 0.42), 2.5, true);
        }
        Role::Raddampfer => {
            // zwei Salondecks mit Fenstern, hoher schlanker Schornstein, Radkaesten beidseits
            house(&mut windows, &mut paint, Vec3::new(0.0, f, l * 0.05), Vec3::new(b * 0.82, 2.6, l * 0.62), white, white);
            house(&mut windows, &mut paint, Vec3::new(0.0, f + 2.6, l * 0.12), Vec3::new(b * 0.7, 2.4, l * 0.36), white, white);
            bridge(&mut windows, &mut paint, Vec3::new(0.0, f + 5.0, -l * 0.05), b * 0.45, 3.0, b * 0.25, white);
            funnel(&mut paint, Vec3::new(0.0, f + 2.6, -l * 0.02), 0.9, 7.0, Color::srgb(0.85, 0.7, 0.2), black);
            let wheel_r = 3.2;
            for sd in [-1.0f32, 1.0] {
                let x = sd * (b * 0.5 + 1.2);
                // Radkasten: gestufte Rundung
                for (k, (h, len)) in [(0.6, 7.0), (1.6, 6.4), (2.5, 5.2), (3.1, 3.6), (3.4, 1.8)].iter().enumerate() {
                    paint.cuboid(Vec3::new(x, f - 1.0 + h * 0.5, 0.0), Vec3::new(2.4, *h + 1.0, *len), if k == 0 { white } else { white });
                }
                paint.cuboid(Vec3::new(x + sd * 1.21, f + 0.6, 0.0), Vec3::new(0.05, 1.2, 4.0), Color::srgb(0.75, 0.6, 0.15));
                // Schaufeln unten sichtbar
                for k in 0..6 {
                    let a = k as f32 / 6.0 * std::f32::consts::PI;
                    let z = a.cos() * wheel_r;
                    paint.cuboid(Vec3::new(x, f - 1.2 - a.sin() * 0.6, z), Vec3::new(2.0, 0.25, 0.3), Color::srgb(0.3, 0.15, 0.1));
                }
            }
            // Flaggenstoecke
            metal.rod(Vec3::new(0.0, f, -l * 0.47), Vec3::new(0.0, f + 4.0, -l * 0.47), 0.05, Color::srgb(0.8, 0.8, 0.8));
            metal.rod(Vec3::new(0.0, f, l * 0.47), Vec3::new(0.0, f + 4.0, l * 0.47), 0.05, Color::srgb(0.8, 0.8, 0.8));
        }
        Role::Kursschiff => {
            house(&mut windows, &mut paint, Vec3::new(0.0, f, l * 0.06), Vec3::new(b * 0.88, 2.7, l * 0.7), white, white);
            house(&mut windows, &mut paint, Vec3::new(0.0, f + 2.7, l * 0.1), Vec3::new(b * 0.8, 2.5, l * 0.45), white, white);
            bridge(&mut windows, &mut paint, Vec3::new(0.0, f + 5.2, -l * 0.12), b * 0.5, 3.2, b * 0.2, white);
            funnel(&mut paint, Vec3::new(0.0, f + 5.2, l * 0.2), 0.8, 2.2, t.hull, black);
            mast(&mut metal, &mut paint, Vec3::new(0.0, f + 8.4, -l * 0.12), 3.0, true);
            mast_details(&mut metal, &mut paint, Vec3::new(0.0, f + 11.4, -l * 0.12), 0.6);
            house_doors(&mut paint, &mut metal, Vec3::new(0.0, f, l * 0.06), Vec3::new(b * 0.88, 2.7, l * 0.7), white);
            for sx in [-1.0f32, 1.0] {
                liferafts(&mut paint, &mut metal, sx * (b * 0.3), f + 5.2, l * 0.2, 2);
            }
        }
        Role::Motoryacht => {
            // flacher Salon mit dunklem Fensterband, Flybridge mit Buegel
            house(&mut windows, &mut paint, Vec3::new(0.0, f, l * 0.02), Vec3::new(b * 0.75, 2.0, l * 0.5), white, white);
            paint.cuboid(Vec3::new(0.0, f + 1.3, -l * 0.08), Vec3::new(b * 0.76, 0.7, l * 0.3), Color::srgb(0.08, 0.1, 0.13));
            paint.cuboid(Vec3::new(0.0, f + 2.15, l * 0.05), Vec3::new(b * 0.6, 0.3, l * 0.32), white);
            metal.rod(Vec3::new(-b * 0.28, f + 2.3, -l * 0.05), Vec3::new(0.0, f + 3.6, -l * 0.0), 0.05, Color::srgb(0.85, 0.85, 0.88));
            metal.rod(Vec3::new(b * 0.28, f + 2.3, -l * 0.05), Vec3::new(0.0, f + 3.6, -l * 0.0), 0.05, Color::srgb(0.85, 0.85, 0.88));
            paint.cuboid(Vec3::new(0.0, f + 3.6, 0.0), Vec3::new(0.8, 0.15, 0.3), Color::srgb(0.15, 0.15, 0.17));
        }
        Role::Fischkutter => {
            // Ruderhaus vorn, Mast mit Ladebaum, Heckgalgen, Netztrommel
            house(&mut windows, &mut paint, Vec3::new(0.0, f, -l * 0.15), Vec3::new(b * 0.55, 2.6, l * 0.2), t.upper, Color::srgb(0.75, 0.2, 0.12));
            let steel = Color::srgb(0.6, 0.62, 0.6);
            metal.rod(Vec3::new(0.0, f + 2.6, -l * 0.05), Vec3::new(0.0, f + 9.0, -l * 0.05), 0.12, steel);
            metal.rod(Vec3::new(0.0, f + 3.0, -l * 0.05), Vec3::new(0.0, f + 5.5, l * 0.3), 0.08, steel);
            for sd in [-1.0f32, 1.0] {
                metal.rod(Vec3::new(sd * b * 0.4, f, l * 0.45), Vec3::new(sd * b * 0.3, f + 5.0, l * 0.45), 0.12, Color::srgb(0.85, 0.55, 0.1));
            }
            metal.rod(Vec3::new(-b * 0.3, f + 5.0, l * 0.45), Vec3::new(b * 0.3, f + 5.0, l * 0.45), 0.12, Color::srgb(0.85, 0.55, 0.1));
            paint.frustum(Vec3::new(0.0, f, l * 0.25), 1.0, 1.0, 1.2, 12, Color::srgb(0.2, 0.45, 0.25));
        }
        Role::Segelboot => {
            // Kajuetaufbau, Cockpit, Mast mit Baum, Gross- und Vorsegel als duenne Dreiecke
            house(&mut windows, &mut paint, Vec3::new(0.0, f, -0.2), Vec3::new(b * 0.55, 0.6, l * 0.32), white, white);
            let steel = Color::srgb(0.82, 0.82, 0.84);
            let mast_base = Vec3::new(0.0, f, -l * 0.12);
            let h = l * 1.35;
            metal.rod(mast_base, mast_base + Vec3::Y * h, 0.09, steel);
            metal.rod(mast_base + Vec3::Y * 1.6, mast_base + Vec3::new(0.0, 1.6, l * 0.42), 0.06, steel);
            // Wanten und Vorstag
            metal.rod(mast_base + Vec3::Y * h * 0.95, Vec3::new(0.0, f, -l * 0.5), 0.01, steel);
            for sd in [-1.0, 1.0] {
                metal.rod(mast_base + Vec3::Y * h * 0.95, Vec3::new(sd * b * 0.45, f, -l * 0.1), 0.01, steel);
            }
            let sail = Color::srgb(0.97, 0.96, 0.93);
            let a = paint.vert(mast_base + Vec3::Y * 1.7, Vec3::X, Vec2::ZERO, sail);
            let bb = paint.vert(mast_base + Vec3::Y * (h * 0.97), Vec3::X, Vec2::ZERO, sail);
            let c = paint.vert(mast_base + Vec3::new(0.0, 1.7, l * 0.41), Vec3::X, Vec2::ZERO, sail);
            paint.tri(a, bb, c);
            paint.tri(a, c, bb);
            let a = paint.vert(mast_base + Vec3::Y * (h * 0.9), Vec3::X, Vec2::ZERO, sail);
            let bb = paint.vert(Vec3::new(0.0, f + 0.6, -l * 0.47), Vec3::X, Vec2::ZERO, sail);
            let c = paint.vert(mast_base + Vec3::new(0.0, 1.0, -0.3), Vec3::X, Vec2::ZERO, sail);
            paint.tri(a, bb, c);
            paint.tri(a, c, bb);
        }
        _ => {
            // Arbeitsboote: Deckshaus, darauf Fahrstand mit Rundumverglasung, Mast mit Radar
            let hz = match t.role {
                Role::Schlepper => -l * 0.12,
                _ => -l * 0.05,
            };
            house(&mut windows, &mut paint, Vec3::new(0.0, f, hz), Vec3::new(b * 0.62, 2.6, l * 0.3), wall, wall);
            bridge(&mut windows, &mut paint, Vec3::new(0.0, f + 2.6, hz - l * 0.03), b * 0.5, l * 0.14, 0.0, wall);
            mast(&mut metal, &mut paint, Vec3::new(0.0, f + 5.4, hz + l * 0.02), 4.0, true);
            mast_details(&mut metal, &mut paint, Vec3::new(0.0, f + 9.4, hz + l * 0.02), 0.5);
            house_doors(&mut paint, &mut metal, Vec3::new(0.0, f, hz), Vec3::new(b * 0.62, 2.6, l * 0.3), wall);
            liferafts(&mut paint, &mut metal, b * 0.2, f + 2.6, hz + l * 0.1, 1);
            match t.role {
                Role::Feuerloeschboot => {
                    paint.frustum(Vec3::new(0.0, f, -l * 0.3), 0.5, 0.4, 3.5, 12, t.hull);
                    metal.rod(Vec3::new(0.0, f + 3.5, -l * 0.3), Vec3::new(0.0, f + 4.0, -l * 0.3 - 2.2), 0.18, black);
                    paint.frustum(Vec3::new(0.0, f + 5.4, hz + 1.5), 0.35, 0.3, 1.8, 10, t.hull);
                }
                Role::Schlepper => {
                    // Fender rundum (Gummi), Schleppwinde, Schlepphaken
                    // durchgehender D-Fender (Gummiwulst) knapp unter Deck, am Bug dicke Zylinderfender
                    let rubber = Color::srgb(0.07, 0.07, 0.075);
                    for w in line.windows(2) {
                        let (z0, h0, y0) = w[0];
                        let (z1, h1, y1) = w[1];
                        for sd in [-1.0f32, 1.0] {
                            paint.cylinder(
                                Vec3::new(sd * (h0 + 0.2), y0 - 0.45, z0),
                                Vec3::new(sd * (h1 + 0.2), y1 - 0.45, z1),
                                0.42,
                                10,
                                rubber,
                            );
                        }
                    }
                    let (zb, hb, yb) = line[line.len() - 1];
                    for k in 0..3 {
                        let y = yb - 0.6 - k as f32 * 0.95;
                        paint.cylinder(Vec3::new(-hb - 1.6, y, zb + 0.6), Vec3::new(hb + 1.6, y, zb + 0.6), 0.48, 14, rubber);
                    }
                    paint.frustum(Vec3::new(0.0, f, l * 0.25), 1.0, 1.0, 1.6, 14, Color::srgb(0.35, 0.36, 0.38));
                    funnel(&mut paint, Vec3::new(b * 0.25, f + 2.6, hz + l * 0.1), 0.6, 2.5, wall, black);
                    funnel(&mut paint, Vec3::new(-b * 0.25, f + 2.6, hz + l * 0.1), 0.6, 2.5, wall, black);
                }
                Role::Seenotretter => {
                    // Heckwanne mit Tochterboot
                    paint.cuboid(Vec3::new(0.0, f + 0.6, l * 0.33), Vec3::new(b * 0.5, 1.0, l * 0.24), Color::srgb(0.95, 0.4, 0.05));
                    paint.cuboid(Vec3::new(0.0, f + 1.3, l * 0.33), Vec3::new(b * 0.35, 0.5, l * 0.2), white);
                }
                Role::Lotse => {
                    paint.cuboid(Vec3::new(0.0, f + 5.2, hz), Vec3::new(b * 0.3, 0.6, 1.0), Color::srgb(0.95, 0.95, 0.95));
                }
                _ => {}
            }
        }
    }
    }
    let top = f * 1.3;
    ShipParts { hull, paint, windows, metal, cargo, hull_bands: hull_bands(t, top, -t.draft) }
}

/// Glatter Gleitboot-Rumpf fuer das eigene Motorboot (6,5 m): Knickspant, Kimmkante, Spritzleisten.
pub fn motorboat_hull() -> Mesh {
    let mut b = Builder::default();
    const STATIONS: usize = 28;
    let mut rings: Vec<Vec<u32>> = Vec::new();
    for s in 0..=STATIONS {
        let t = s as f32 / STATIONS as f32; // 0 = Heck, 1 = Bug
        let z = 3.25 - t * 6.5;
        let bow = ((t - 0.45) / 0.55).max(0.0);
        let hw = 1.2 * (1.0 - bow.powf(1.8)).max(0.0).sqrt().max(0.02);
        let deck = 0.45 + 0.3 * bow * bow;
        let keel = -0.42 + 0.5 * bow.powf(1.6);
        // Aufkimmung: mittschiffs ~18 Grad, am Bug steiler
        let dead = 0.33 + 0.4 * bow;
        let chine_y = keel + hw * 0.9 * dead;
        let pts = [
            Vec3::new(-hw, deck, z),
            Vec3::new(-hw * 0.98, (deck + chine_y) * 0.5, z),
            Vec3::new(-hw * 0.93, chine_y, z),
            Vec3::new(-hw * 0.9, chine_y - 0.02, z),
            Vec3::new(-hw * 0.45, (chine_y + keel) * 0.5, z),
            Vec3::new(0.0, keel, z),
            Vec3::new(hw * 0.45, (chine_y + keel) * 0.5, z),
            Vec3::new(hw * 0.9, chine_y - 0.02, z),
            Vec3::new(hw * 0.93, chine_y, z),
            Vec3::new(hw * 0.98, (deck + chine_y) * 0.5, z),
            Vec3::new(hw, deck, z),
        ];
        let white = Color::srgb(0.95, 0.95, 0.95);
        let bottom = Color::srgb(0.2, 0.25, 0.4);
        let ring: Vec<u32> = pts
            .iter()
            .map(|p| {
                let c = if p.y < -0.02 { bottom } else { white };
                b.vert(*p, Vec3::new(p.x, 0.0, 0.0), Vec2::ZERO, c)
            })
            .collect();
        rings.push(ring);
    }
    for s in 0..STATIONS {
        for k in 0..rings[s].len() - 1 {
            let (a, bb) = (rings[s][k], rings[s][k + 1]);
            let (c, d) = (rings[s + 1][k], rings[s + 1][k + 1]);
            b.tri(a, c, bb);
            b.tri(bb, c, d);
        }
        // Deck (Vorschiff)
        let n = rings[s].len() - 1;
        let (a, bb, c, d) = (rings[s][0], rings[s][n], rings[s + 1][0], rings[s + 1][n]);
        b.tri(a, bb, c);
        b.tri(bb, d, c);
    }
    let r0 = rings[0].clone();
    for k in 1..r0.len() - 1 {
        b.tri(r0[0], r0[k + 1], r0[k]);
    }
    smooth_normals(&mut b);
    b.mesh()
}

/// Ausstattung des eigenen Motorboots: (Lack, Metall, Glas). Konsole bleibt 1,7 x 0,7 x 1,6 m bei
/// (0, 0,8, 0,4) - darauf bauen Plotter und Steuerrad (cockpit.rs) auf.
pub fn motorboat_details() -> (Builder, Builder, Builder) {
    let mut paint = Builder::default();
    let mut metal = Builder::default();
    let mut glass = Builder::default();
    let white = Color::srgb(0.93, 0.94, 0.95);
    let navy = Color::srgb(0.05, 0.16, 0.38);
    let grey = Color::srgb(0.32, 0.34, 0.37);
    let steel = Color::srgb(0.85, 0.86, 0.88);
    // Bordkante wie im Rumpf: neue Physik -> Deckskante aus dem Plan, sonst motorboat_hull
    let plan_kante = crate::planphysik::deckskante("motorboot_65", crate::boat::Boat::new_motorboat_alt_offset());
    let edge = |t: f32| {
        if let Some(k) = &plan_kante {
            // lineare Interpolation zwischen den Spanten (t: 0 = Heck, 1 = Bug)
            let f = t.clamp(0.0, 1.0) * (k.len() - 1) as f32;
            let (i, w) = ((f as usize).min(k.len() - 2), f.fract());
            let (a, b) = (k[i], k[i + 1]);
            return (a.0 + (b.0 - a.0) * w, (a.1 + (b.1 - a.1) * w).max(0.02), a.2 + (b.2 - a.2) * w);
        }
        let z = 3.25 - t * 6.5;
        let bow = ((t - 0.45) / 0.55).max(0.0);
        let hw = 1.2 * (1.0 - bow.powf(1.8)).max(0.0).sqrt().max(0.02);
        (z, hw, 0.45 + 0.3 * bow * bow)
    };
    // Scheuerleiste
    let n = 28;
    for k in 0..n {
        let (z0, h0, y0) = edge(k as f32 / n as f32);
        let (z1, h1, y1) = edge((k + 1) as f32 / n as f32);
        for sd in [-1.0, 1.0] {
            paint.rod(Vec3::new(sd * h0, y0 - 0.04, z0), Vec3::new(sd * h1, y1 - 0.04, z1), 0.045, navy);
        }
    }
    // Konsole: abgerundeter GFK-Koerper, oben dunkles Armaturenbrett
    paint.rounded(Vec3::new(0.0, 0.78, 0.4), Vec3::new(0.85, 0.37, 0.8), 0.22, Quat::IDENTITY, white);
    paint.rounded(Vec3::new(0.0, 1.14, 0.55), Vec3::new(0.75, 0.035, 0.6), 0.3, Quat::IDENTITY, Color::srgb(0.12, 0.12, 0.13));
    // Windschutzscheibe dreiteilig mit Rahmen
    let y0 = 1.15;
    let pts = [
        Vec3::new(-0.92, y0, -0.15),
        Vec3::new(-0.55, y0, -0.38),
        Vec3::new(0.55, y0, -0.38),
        Vec3::new(0.92, y0, -0.15),
    ];
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let up = Vec3::new(0.0, 0.48, 0.26);
        glass.quad([a, b, b + up, a + up], Color::WHITE);
        glass.quad([b, a, a + up, b + up], Color::WHITE);
        metal.rod(a + up, b + up, 0.018, steel);
        metal.rod(a, a + up, 0.015, steel);
    }
    metal.rod(pts[3], pts[3] + Vec3::new(0.0, 0.48, 0.26), 0.015, steel);
    // Zwei Schalensitze: Saeule, Sitzpolster und Lehne gepolstert (abgerundet), Paspel hell
    let cushion = Color::srgb(0.06, 0.15, 0.34);
    let pipe = Color::srgb(0.85, 0.86, 0.88);
    for x in [-0.42f32, 0.42] {
        metal.rod(Vec3::new(x, 0.45, 1.55), Vec3::new(x, 0.85, 1.55), 0.045, steel);
        paint.rounded(Vec3::new(x, 0.9, 1.55), Vec3::new(0.27, 0.05, 0.25), 0.3, Quat::IDENTITY, grey);
        paint.rounded(Vec3::new(x, 0.98, 1.55), Vec3::new(0.27, 0.07, 0.25), 0.45, Quat::IDENTITY, cushion);
        let back = Quat::from_rotation_x(0.22);
        paint.rounded(Vec3::new(x, 1.28, 1.8), Vec3::new(0.27, 0.27, 0.06), 0.45, back, cushion);
        paint.rounded(Vec3::new(x, 1.28, 1.84), Vec3::new(0.28, 0.28, 0.035), 0.3, back, pipe);
    }
    // Heckbank: GFK-Kasten mit Polster
    paint.rounded(Vec3::new(0.0, 0.62, 2.75), Vec3::new(1.0, 0.18, 0.25), 0.2, Quat::IDENTITY, white);
    paint.rounded(Vec3::new(0.0, 0.86, 2.74), Vec3::new(0.95, 0.07, 0.23), 0.45, Quat::IDENTITY, cushion);
    // Klampen (vorn, achtern) und Fender an der Bordwand
    for (t, sd) in [(0.15f32, -1.0f32), (0.15, 1.0), (0.85, -1.0), (0.85, 1.0)] {
        let (z, hw, y) = edge(t);
        let p = Vec3::new(sd * hw * 0.85, y + 0.04, z);
        metal.rounded(p, Vec3::new(0.03, 0.03, 0.11), 0.6, Quat::IDENTITY, steel);
    }
    for t in [0.3f32, 0.5] {
        let (z, hw, y) = edge(t);
        let p = Vec3::new(hw + 0.12, y - 0.32, z);
        paint.rounded(p, Vec3::new(0.1, 0.28, 0.1), 0.9, Quat::IDENTITY, Color::srgb(0.05, 0.1, 0.3));
        metal.rod(p + Vec3::Y * 0.28, Vec3::new(hw * 0.9, y + 0.03, z), 0.008, Color::srgb(0.9, 0.9, 0.85));
    }
    // Bugreling
    let mut last: Option<(Vec3, Vec3)> = None;
    for k in 14..=27 {
        let (z, hw, y) = edge(k as f32 / 28.0);
        let l = Vec3::new(-hw * 0.9, y, z);
        let r = Vec3::new(hw * 0.9, y, z);
        if k % 3 == 2 {
            metal.rod(l, l + Vec3::Y * 0.45, 0.012, steel);
            metal.rod(r, r + Vec3::Y * 0.45, 0.012, steel);
        }
        if let Some((pl, pr)) = last {
            metal.rod(pl + Vec3::Y * 0.45, l + Vec3::Y * 0.45, 0.015, steel);
            metal.rod(pr + Vec3::Y * 0.45, r + Vec3::Y * 0.45, 0.015, steel);
        }
        last = Some((l, r));
    }
    // Aussenborder (~150 PS): Haube abgerundet und nach hinten hoeher, Unterhaube, Schaft mit Profil,
    // Antiventilationsplatte, Getriebe-Torpedo, Dreiblatt-Propeller, Trimmzylinder
    let motor = Color::srgb(0.1, 0.1, 0.11);
    let grey_lo = Color::srgb(0.24, 0.25, 0.27);
    let tilt = Quat::from_rotation_x(-0.12);
    paint.rounded(Vec3::new(0.0, 1.08, 3.55), Vec3::new(0.27, 0.3, 0.38), 0.35, tilt, motor);
    paint.rounded(Vec3::new(0.0, 0.76, 3.52), Vec3::new(0.29, 0.12, 0.4), 0.3, Quat::IDENTITY, grey_lo);
    paint.rounded(Vec3::new(0.0, 1.07, 3.92), Vec3::new(0.12, 0.08, 0.02), 0.3, tilt, Color::srgb(0.75, 0.75, 0.77));
    paint.rounded(Vec3::new(0.0, 0.25, 3.58), Vec3::new(0.07, 0.48, 0.16), 0.35, Quat::IDENTITY, grey_lo);
    paint.rounded(Vec3::new(0.0, -0.12, 3.55), Vec3::new(0.2, 0.018, 0.27), 0.2, Quat::IDENTITY, grey_lo);
    paint.rounded(Vec3::new(0.0, -0.33, 3.55), Vec3::new(0.075, 0.075, 0.26), 0.8, Quat::IDENTITY, grey_lo);
    paint.rounded(Vec3::new(0.0, -0.45, 3.6), Vec3::new(0.02, 0.1, 0.12), 0.4, Quat::IDENTITY, grey_lo);
    let prop = Color::srgb(0.62, 0.63, 0.66);
    for k in 0..3 {
        let a = k as f32 * std::f32::consts::TAU / 3.0;
        let d = Vec3::new(a.cos(), a.sin(), 0.0);
        let rot = Quat::from_rotation_z(a) * Quat::from_rotation_y(0.5);
        paint.rounded(Vec3::new(0.0, -0.33, 3.84) + d * 0.13, Vec3::new(0.11, 0.06, 0.008), 0.7, rot, prop);
    }
    paint.rounded(Vec3::new(0.0, -0.33, 3.84), Vec3::new(0.05, 0.05, 0.07), 0.8, Quat::IDENTITY, prop);
    metal.rod(Vec3::new(0.18, 0.55, 3.22), Vec3::new(0.18, 0.78, 3.36), 0.025, steel);
    metal.rod(Vec3::new(-0.18, 0.55, 3.22), Vec3::new(-0.18, 0.78, 3.36), 0.025, steel);
    // Lichtmast am Heck
    metal.rod(Vec3::new(0.0, 0.5, 2.95), Vec3::new(0.0, 2.05, 2.95), 0.03, steel);
    (paint, metal, glass)
}


/// Ohrenschneiden: einfaches Vieleck (ohne Loecher, beliebiger Umlaufsinn) in Dreiecke zerlegen.
pub fn triangulate(pts: &[Vec2]) -> Vec<[usize; 3]> {
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    if idx.len() > 3 && pts[0].distance(pts[pts.len() - 1]) < 0.01 {
        idx.pop();
    }
    let area: f32 = (0..idx.len()).map(|k| pts[idx[k]].perp_dot(pts[idx[(k + 1) % idx.len()]])).sum();
    if area < 0.0 {
        idx.reverse();
    }
    let mut out = Vec::new();
    let mut guard = 0;
    while idx.len() > 3 && guard < 10_000 {
        guard += 1;
        let n = idx.len();
        let mut cut = None;
        for k in 0..n {
            let (a, b, c) = (pts[idx[(k + n - 1) % n]], pts[idx[k]], pts[idx[(k + 1) % n]]);
            if (b - a).perp_dot(c - b) <= 1e-6 {
                continue;
            }
            let inside = idx.iter().any(|&j| {
                let p = pts[j];
                if p == a || p == b || p == c {
                    return false;
                }
                (b - a).perp_dot(p - a) >= 0.0 && (c - b).perp_dot(p - b) >= 0.0 && (a - c).perp_dot(p - c) >= 0.0
            });
            if !inside {
                cut = Some(k);
                break;
            }
        }
        let k = cut.unwrap_or(0); // entartet: trotzdem weiter
        let n = idx.len();
        out.push([idx[(k + n - 1) % n], idx[k], idx[(k + 1) % n]]);
        idx.remove(k);
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

#[cfg(test)]
mod tests_tri {
    use super::*;
    #[test]
    fn l_form_wird_zerlegt() {
        let p = [Vec2::new(0.0, 0.0), Vec2::new(2.0, 0.0), Vec2::new(2.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(1.0, 2.0), Vec2::new(0.0, 2.0), Vec2::new(0.0, 0.0)];
        let t = triangulate(&p);
        assert_eq!(t.len(), 4);
        let area: f32 = t.iter().map(|t| ((p[t[1]] - p[t[0]]).perp_dot(p[t[2]] - p[t[0]]) * 0.5).abs()).sum();
        assert!((area - 3.0).abs() < 1e-4);
    }
}
