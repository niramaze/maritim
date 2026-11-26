//! Prozedurale Materialtexturen (kachelbar, in Metern gemappt): Farbe + Normalenkarte.
//! Ziel: keine glatten Einheitsfarben mehr - jede Flaeche hat Fugen, Flecken, Koernung, Relief.
//!
//! Alles wird beim Start berechnet (keine fremden Bilddateien, keine Lizenzfragen).

use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Ganzzahl-Hash -> 0..1
pub fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 16_777_215.0
}

/// Kachelbares Wertrauschen mit Periode `per` Zellen.
pub fn value_noise(x: f32, y: f32, per: i32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sy) = (s(fx), s(fy));
    let h = |i: i32, j: i32| hash2(i.rem_euclid(per), j.rem_euclid(per), seed);
    let a = h(xi, yi) * (1.0 - sx) + h(xi + 1, yi) * sx;
    let b = h(xi, yi + 1) * (1.0 - sx) + h(xi + 1, yi + 1) * sx;
    a * (1.0 - sy) + b * sy
}

/// Kachelbares fBm-Rauschen (u, v in 0..1), Grundfrequenz `f` Zellen pro Kachel, 0..1.
pub fn fbm(u: f32, v: f32, f: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm, mut freq) = (0.0, 0.5, 0.0, f);
    for o in 0..octaves {
        sum += value_noise(u * freq as f32, v * freq as f32, freq, seed + o * 101) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2;
    }
    sum / norm
}

fn sampler() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    })
}

/// Pixel parallel berechnen (alle Kerne): Zeilenbloecke je Thread.
pub fn par_rows<T: Send + Clone + Default>(w: u32, h: u32, f: &(dyn Fn(u32, u32) -> T + Sync)) -> Vec<T> {
    let mut out = vec![T::default(); (w * h) as usize];
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let rows_per = (h as usize).div_ceil(threads);
    std::thread::scope(|sc| {
        for (k, chunk) in out.chunks_mut(rows_per * w as usize).enumerate() {
            sc.spawn(move || {
                for (i, px) in chunk.iter_mut().enumerate() {
                    let idx = k * rows_per * w as usize + i;
                    *px = f(idx as u32 % w, idx as u32 / w);
                }
            });
        }
    });
    out
}

/// Bild aus Farbfunktion (u, v in 0..1) -> RGB 0..1 (sRGB), mit Mipmaps.
pub fn color_image(n: u32, f: impl Fn(f32, f32) -> [f32; 3] + Sync) -> Image {
    color_image_wh(n, n, f)
}

pub fn color_image_wh(w: u32, h: u32, f: impl Fn(f32, f32) -> [f32; 3] + Sync) -> Image {
    let px = par_rows(w, h, &|x, y| {
        let c = f((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
        [(c[0].clamp(0.0, 1.0) * 255.0) as u8, (c[1].clamp(0.0, 1.0) * 255.0) as u8, (c[2].clamp(0.0, 1.0) * 255.0) as u8, 255u8]
    });
    image_from(w, h, px.concat(), TextureFormat::Rgba8UnormSrgb)
}

/// Lineares Bild (Rauheit/Metall, Masken): Werte 0..1 je Kanal (R, G, B).
pub fn linear_image_wh(w: u32, h: u32, f: impl Fn(f32, f32) -> [f32; 3] + Sync) -> Image {
    let px = par_rows(w, h, &|x, y| {
        let c = f((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
        [(c[0].clamp(0.0, 1.0) * 255.0) as u8, (c[1].clamp(0.0, 1.0) * 255.0) as u8, (c[2].clamp(0.0, 1.0) * 255.0) as u8, 255u8]
    });
    image_from(w, h, px.concat(), TextureFormat::Rgba8Unorm)
}

fn image_from(w: u32, h: u32, data: Vec<u8>, format: TextureFormat) -> Image {
    let mut img = Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = sampler();
    crate::coast::add_mipmaps(&mut img);
    img
}

/// Normalenkarte aus Hoehenfunktion (u, v in 0..1, Hoehe in "Pixeln"), kachelbar.
pub fn normal_image(n: u32, strength: f32, h: impl Fn(f32, f32) -> f32 + Sync) -> Image {
    normal_image_wh(n, n, strength, h)
}

pub fn normal_image_wh(w: u32, hgt: u32, strength: f32, h: impl Fn(f32, f32) -> f32 + Sync) -> Image {
    let height = par_rows(w, hgt, &|x, y| h((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / hgt as f32));
    let at = |x: i32, y: i32| height[(y.rem_euclid(hgt as i32) * w as i32 + x.rem_euclid(w as i32)) as usize];
    let px = par_rows(w, hgt, &|x, y| {
        let (x, y) = (x as i32, y as i32);
        let dx = (at(x + 1, y) - at(x - 1, y)) * strength;
        let dy = (at(x, y + 1) - at(x, y - 1)) * strength;
        let nv = Vec3::new(-dx, -dy, 1.0).normalize();
        [((nv.x * 0.5 + 0.5) * 255.0) as u8, ((nv.y * 0.5 + 0.5) * 255.0) as u8, ((nv.z * 0.5 + 0.5) * 255.0) as u8, 255u8]
    });
    image_from(w, hgt, px.concat(), TextureFormat::Rgba8Unorm)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// Material aus Farbe + Normalenkarte. Kachel = `meters` Meter (UV der Meshes sind in Metern).
pub struct TexSet {
    pub color: Handle<Image>,
    pub normal: Handle<Image>,
    pub meters: f32,
}

impl TexSet {
    pub fn material(&self, roughness: f32) -> StandardMaterial {
        StandardMaterial {
            base_color_texture: Some(self.color.clone()),
            normal_map_texture: Some(self.normal.clone()),
            perceptual_roughness: roughness,
            uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(1.0 / self.meters)),
            cull_mode: None,
            ..default()
        }
    }
}

/// Betonplatten 2 x 2 m pro Kachel 4 x 4 m: Fugen, Flecken, Rost-/Algenspuren, feine Koernung.
pub fn concrete(images: &mut Assets<Image>) -> TexSet {
    const N: u32 = 512;
    let slab = |u: f32, v: f32| {
        let (su, sv) = ((u * 2.0).fract(), (v * 2.0).fract());
        let e = su.min(1.0 - su).min(sv.min(1.0 - sv));
        (e < 0.006, ((u * 2.0).floor() as i32, (v * 2.0).floor() as i32))
    };
    let color = color_image(N, |u, v| {
        let (joint, (i, j)) = slab(u, v);
        let base = 0.52 + hash2(i, j, 7) * 0.08;
        let blot = fbm(u, v, 6, 5, 11);
        let grain = hash2((u * N as f32) as i32, (v * N as f32) as i32, 3) * 0.06;
        let mut c = [base, base * 0.985, base * 0.95];
        c = scale(c, 0.82 + blot * 0.32 + grain);
        // dunkle Feuchte-/Algenflecken
        let wet = (fbm(u + 0.3, v, 3, 4, 21) - 0.55).max(0.0) * 2.5;
        c = mix(c, [0.25, 0.27, 0.22], wet.min(0.6));
        if joint {
            c = scale(c, 0.45);
        }
        c
    });
    let normal = normal_image(N, 1.6, |u, v| {
        let (joint, _) = slab(u, v);
        let rough = hash2((u * N as f32) as i32, (v * N as f32) as i32, 5) * 0.4 + fbm(u, v, 16, 3, 9) * 2.0;
        if joint { -3.0 } else { rough }
    });
    TexSet { color: images.add(color), normal: images.add(normal), meters: 4.0 }
}

/// Kaimauer/Spundwand: grob behauene Steinquader 1,2 x 0,6 m, Kachel 4,8 x 2,4 m -> quadratisch 4,8 m.
pub fn quay_wall(images: &mut Assets<Image>) -> TexSet {
    const N: u32 = 512;
    let block = |u: f32, v: f32| {
        let rows = 8.0;
        let r = (v * rows).floor();
        let off = if r as i32 % 2 == 0 { 0.0 } else { 0.5 };
        let cols = 4.0;
        let c = (u * cols + off).floor();
        let (fu, fv) = ((u * cols + off).fract(), (v * rows).fract());
        let e = (fu.min(1.0 - fu) / cols).min(fv.min(1.0 - fv) / rows);
        (e, c as i32, r as i32)
    };
    let color = color_image(N, |u, v| {
        let (e, c, r) = block(u, v);
        let b = 0.38 + hash2(c, r, 13) * 0.14;
        let mut col = [b, b * 0.97, b * 0.92];
        col = scale(col, 0.85 + fbm(u, v, 8, 4, 2) * 0.3);
        // unten Algen/Feuchte (v nahe 1 = unten, Wasserlinie)
        let wet = ((v - 0.55) * 2.5).clamp(0.0, 1.0);
        col = mix(col, [0.12, 0.15, 0.1], wet * 0.75);
        if e < 0.004 {
            col = scale(col, 0.5);
        }
        col
    });
    let normal = normal_image(N, 2.0, |u, v| {
        let (e, _, _) = block(u, v);
        (e * 300.0).min(2.0) + fbm(u, v, 16, 3, 4) * 1.5
    });
    TexSet { color: images.add(color), normal: images.add(normal), meters: 4.8 }
}

/// Holzbohlen eines Stegs: 6 Bohlen pro Meter quer, Maserung, Nagelreihen, verwittert grau-braun.
pub fn planks(images: &mut Assets<Image>) -> TexSet {
    const N: u32 = 512;
    // Kachel 2 x 2 m: 12 Bohlen (v), Stoesse versetzt (u)
    let plank = |u: f32, v: f32| {
        let fy = v * 12.0;
        let p = fy.floor() as i32;
        let off = hash2(p, 0, 31);
        let fu = (u + off).fract();
        let seg = (fu * 2.0).floor() as i32;
        let gap = fy.fract() < 0.07 || fy.fract() > 0.97;
        let butt = (fu * 2.0).fract() < 0.004;
        (p, seg, gap || butt, fy.fract(), fu)
    };
    let color = color_image(N, |u, v| {
        let (p, seg, gap, fv, fu) = plank(u, v);
        let id = hash2(p, seg, 41);
        let grain = (fu * 160.0 + (fv * 7.0 + id * 20.0).sin() * 2.0 + fbm(u, v * 6.0, 4, 2, p as u32) * 6.0).sin();
        let weather = fbm(u, v, 5, 4, 77);
        let warm = [0.46, 0.36, 0.26];
        let grey = [0.52, 0.5, 0.46];
        let mut c = mix(warm, grey, (0.35 + id * 0.4 + weather * 0.3).min(1.0));
        c = scale(c, 0.85 + grain * 0.06 + id * 0.12);
        // Naegel
        let nail = ((fu * 2.0).fract() - 0.05).abs() < 0.006 && ((fv - 0.3).abs() < 0.04 || (fv - 0.7).abs() < 0.04);
        if nail {
            c = [0.2, 0.18, 0.17];
        }
        if gap {
            c = [0.08, 0.07, 0.06];
        }
        c
    });
    let normal = normal_image(N, 1.4, |u, v| {
        let (p, _, gap, fv, fu) = plank(u, v);
        if gap {
            return -4.0;
        }
        let round = (fv * std::f32::consts::PI).sin() * 1.2;
        round + (fu * 160.0 + p as f32).sin() * 0.25 + fbm(u, v, 24, 2, 3) * 0.6
    });
    TexSet { color: images.add(color), normal: images.add(normal), meters: 2.0 }
}

/// Wasserbausteine (Mole/Buhne): unregelmaessige Granitbrocken, Kachel 4 m.
pub fn riprap(images: &mut Assets<Image>) -> TexSet {
    const N: u32 = 512;
    // Voronoi-Zellen
    let cells = 7;
    let vor = |u: f32, v: f32| {
        let (x, y) = (u * cells as f32, v * cells as f32);
        let (xi, yi) = (x.floor() as i32, y.floor() as i32);
        let (mut d1, mut d2, mut id) = (9.0f32, 9.0f32, 0);
        for j in -1..=1 {
            for i in -1..=1 {
                let (ci, cj) = (xi + i, yi + j);
                let (wi, wj) = (ci.rem_euclid(cells), cj.rem_euclid(cells));
                let px = ci as f32 + 0.15 + hash2(wi, wj, 1) * 0.7;
                let py = cj as f32 + 0.15 + hash2(wi, wj, 2) * 0.7;
                let d = ((px - x).powi(2) + (py - y).powi(2)).sqrt();
                if d < d1 {
                    d2 = d1;
                    d1 = d;
                    id = wj * cells + wi;
                } else if d < d2 {
                    d2 = d;
                }
            }
        }
        (d1, d2 - d1, id)
    };
    let color = color_image(N, |u, v| {
        let (_, edge, id) = vor(u, v);
        let b = 0.36 + hash2(id, 0, 5) * 0.22;
        let tint = hash2(id, 1, 6);
        let mut c = mix([b, b * 0.96, b * 0.93], [b * 1.05, b * 0.92, b * 0.85], tint);
        c = scale(c, 0.8 + fbm(u, v, 12, 4, 8) * 0.4);
        let shade = (edge * 6.0).min(1.0);
        scale(c, 0.35 + 0.65 * shade)
    });
    let normal = normal_image(N, 3.0, |u, v| {
        let (d1, edge, _) = vor(u, v);
        (edge * 4.0).min(1.5) * 2.0 - d1 * 0.5 + fbm(u, v, 20, 3, 9) * 0.8
    });
    TexSet { color: images.add(color), normal: images.add(normal), meters: 4.0 }
}

/// Wiese/Boeschung mit Kies (fuer neu gewonnene schmale Landstreifen), Kachel 6 m.
pub fn grass(images: &mut Assets<Image>) -> TexSet {
    const N: u32 = 512;
    let color = color_image(N, |u, v| {
        let large = fbm(u, v, 4, 4, 50);
        let blade = hash2((u * N as f32) as i32, (v * N as f32) as i32, 51);
        let dry = (fbm(u, v, 8, 3, 52) - 0.5).max(0.0) * 2.0;
        let green = [0.2, 0.3, 0.12];
        let yellow = [0.4, 0.38, 0.2];
        let mut c = mix(green, yellow, dry * 0.8 + large * 0.2);
        c = scale(c, 0.75 + blade * 0.45);
        let soil = (fbm(u, v, 6, 4, 53) - 0.68).max(0.0) * 4.0;
        mix(c, [0.32, 0.27, 0.2], soil.min(0.8))
    });
    let normal = normal_image(N, 1.0, |u, v| hash2((u * N as f32) as i32, (v * N as f32) as i32, 54) * 1.5 + fbm(u, v, 10, 3, 55));
    TexSet { color: images.add(color), normal: images.add(normal), meters: 6.0 }
}

/// Schnelle Tangenten (Dreiecks-UV-Ableitungen, je Eckpunkt gemittelt) statt mikktspace,
/// das bei grossen zusammengefassten Meshes (Containerschiff, Uferstreifen) sehr langsam ist.
pub fn fast_tangents(mesh: &mut Mesh) {
    use bevy::render::mesh::{Indices, VertexAttributeValues};
    let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
    let Some(VertexAttributeValues::Float32x3(nrm)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else { return };
    let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else { return };
    let idx: Vec<u32> = match mesh.indices() {
        Some(Indices::U32(i)) => i.clone(),
        Some(Indices::U16(i)) => i.iter().map(|&v| v as u32).collect(),
        None => (0..pos.len() as u32).collect(),
    };
    let mut tan = vec![Vec3::ZERO; pos.len()];
    let mut bit = vec![Vec3::ZERO; pos.len()];
    for t in idx.chunks_exact(3) {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let (p0, p1, p2) = (Vec3::from(pos[a]), Vec3::from(pos[b]), Vec3::from(pos[c]));
        let (w0, w1, w2) = (Vec2::from(uv[a]), Vec2::from(uv[b]), Vec2::from(uv[c]));
        let (e1, e2) = (p1 - p0, p2 - p0);
        let (d1, d2) = (w1 - w0, w2 - w0);
        let r = d1.x * d2.y - d2.x * d1.y;
        if r.abs() < 1e-12 {
            continue;
        }
        let f = 1.0 / r;
        let t = (e1 * d2.y - e2 * d1.y) * f;
        let bt = (e2 * d1.x - e1 * d2.x) * f;
        for &i in &[a, b, c] {
            tan[i] += t;
            bit[i] += bt;
        }
    }
    let out: Vec<[f32; 4]> = (0..pos.len())
        .map(|i| {
            let n = Vec3::from(nrm[i]);
            let mut t = tan[i] - n * n.dot(tan[i]);
            if t.length_squared() < 1e-12 {
                t = n.any_orthonormal_vector();
            }
            let t = t.normalize();
            let w = if n.cross(t).dot(bit[i]) < 0.0 { -1.0 } else { 1.0 };
            [t.x, t.y, t.z, w]
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, out);
}
