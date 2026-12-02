//! Wellenmodell und Meeresoberflaeche.
//!
//! Wellen: FFT-Ozean nach Tessendorf mit JONSWAP-Spektrum (ocean_fft.rs) - dasselbe Verfahren
//! wie in aktuellen AAA-Spielen (Sea of Thieves, laut Fan-Wiki auch GTA 6). Kein zeitlicher Loop,
//! spitze Kaemme ("choppy"), Schaumkronen aus der Jacobi-Determinante.
//! Darstellung: eigenes Wassermaterial (ocean.wgsl) auf Basis des PBR-Materials von Bevy:
//! - Vertex-Shader verschiebt ein festes, zur Kamera hin dichter werdendes Gitter mit den
//!   FFT-Texturen (drei Kaskaden), Wellen im Flachwasser gedaempft (Tiefenraster der Region)
//! - Fragment-Shader: Normale pro Pixel aus den Steigungstexturen, Schaumkronen, Uferschaum,
//!   Kielwasser, Lichtstreuung in den Wellenkaemmen (Subsurface), Himmelsspiegelung (Envmap)
//! - Wasser im Rumpf des eigenen Bootes wird ausgeblendet (keine Wellen im Cockpit)
//! Physik und Grafik lesen dieselben FFT-Felder - das Boot liegt exakt auf der sichtbaren Welle.

use bevy::asset::{load_internal_asset, weak_handle, RenderAssetUsages};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderRef, ShaderType, TextureDimension, TextureFormat};
use bevy::render::view::NoFrustumCulling;

use crate::boat::Boat;
use crate::coast::Coast;
use crate::ocean_fft::{OceanFft, CASCADES, N, SIZES};

pub const G: f32 = 9.81;

#[derive(Resource)]
pub struct Ocean {
    fft: OceanFft,
    /// Bug-/Heckwellen und Schaumspur (wake.rs)
    pub wake: crate::wake::WakeSim,
    /// Seegang nach Douglas-Skala (0..=6)
    pub sea_state: u8,
    /// Windrichtung in Grad (woher der Wind kommt)
    pub wind_from_deg: f32,
    pub time: f32,
}

/// Signifikante Wellenhoehe Hs in Metern je Seegang (Douglas-Skala, Mittelwerte).
pub fn significant_wave_height(sea_state: u8) -> f32 {
    match sea_state {
        0 => 0.05,
        1 => 0.1,
        2 => 0.3,
        3 => 0.9,
        4 => 1.9,
        5 => 3.2,
        _ => 5.0,
    }
}

impl Ocean {
    pub fn new(sea_state: u8, wind_from_deg: f32) -> Self {
        let mut ocean = Self { fft: OceanFft::new(), wake: Default::default(), sea_state, wind_from_deg, time: 0.0 };
        ocean.rebuild();
        ocean
    }

    pub fn significant_height(&self) -> f32 {
        significant_wave_height(self.sea_state)
    }

    /// Spektrum passend zu Seegang und Windrichtung neu aufsetzen.
    pub fn rebuild(&mut self) {
        // Wellen laufen in die Richtung, in die der Wind weht
        let to_dir = (self.wind_from_deg + 180.0).to_radians();
        self.fft.setup(self.significant_height(), to_dir);
        self.fft.compute(self.time, 0.0);
    }

    /// Wasserhoehe an (x, z): Seegang plus Wellen fremder Schiffe.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        self.fft.height(x, z) + self.wake.others_height(x, z)
    }

    /// Wie `height`, mit Druckabnahme in der Tiefe (Physik grosser Ruempfe: kurze Wellen wirken kaum).
    pub fn height_deep(&self, x: f32, z: f32, depth: f32) -> f32 {
        self.fft.height_deep(x, z, depth) + self.wake.others_height(x, z)
    }

    /// Nur Seegang (ohne Schiffswellen).
    pub fn base_height(&self, x: f32, z: f32) -> f32 {
        self.fft.height(x, z)
    }

    /// Wasserhoehe und Steigung (dh/dx, dh/dz).
    pub fn height_and_gradient(&self, x: f32, z: f32) -> (f32, f32, f32) {
        let (h, gx, gz) = self.fft.height_and_gradient(x, z);
        let w = self.wake.others_height(x, z);
        if w == 0.0 {
            return (h, gx, gz);
        }
        let e = 0.5;
        let wx = (self.wake.others_height(x + e, z) - w) / e;
        let wz = (self.wake.others_height(x, z + e) - w) / e;
        (h + w, gx + wx, gz + wz)
    }

    /// Vertikale Geschwindigkeit der Wasseroberflaeche (fuer Daempfung).
    pub fn vertical_velocity(&self, x: f32, z: f32) -> f32 {
        self.fft.vertical_velocity(x, z)
    }
}

// ---------------------------------------------------------------------------
// Darstellung
// ---------------------------------------------------------------------------

const OCEAN_SHADER: Handle<Shader> = weak_handle!("6f0b8f9e-3c8e-4a8e-9d0b-6c1f2a7e5d11");

/// Gitterpunkte je Seite
const GRID: usize = 400;
/// Bereich mit fast gleichmaessigem, feinem Gitter (Abstand ~ 2 * INNER / GRID)
const INNER: f32 = 120.0;
/// Radius der Wasserflaeche in Metern
const RADIUS: f32 = 12_000.0;
/// Kielwasser-Textur: Aufloesung = Gitter der Wellensimulation
const WAKE_N: usize = crate::wake::WN;

#[derive(Clone, Copy, Debug, Default, Reflect, ShaderType)]
pub struct OceanParams {
    /// Kachelgroessen der Kaskaden, w = Zeit
    pub sizes: Vec4,
    /// Tiefenraster: Ursprung x/z, Zellgroesse, vorhanden (1/0)
    pub grid: Vec4,
    /// Rasterbreite, -hoehe, Hs, Schaumstaerke
    pub grid_dims: Vec4,
    /// Kielwasser-Textur: Ursprung x/z, Kantenlaenge, aktiv
    pub wake_rect: Vec4,
    /// eigenes Boot: Position
    pub hull: Vec4,
    /// halbe Laenge, halbe Breite, aktiv, Boden im Boot (Bootskoordinaten)
    pub hull_size: Vec4,
    pub deep: Vec4,
    pub shallow: Vec4,
    pub sss: Vec4,
    /// Windrichtung (wohin, x/z) fuer Schaumstreifen
    pub wind: Vec4,
    /// Spiegelkamera: Welt -> Clip (reflection.rs)
    pub refl_vp: Mat4,
    /// x = Spiegelung aktiv
    pub refl_info: Vec4,
    /// Bootsachsen: voraus; oben (w = Oberkante Bordwand ueber dem Bootsursprung)
    pub hull_fwd: Vec4,
    pub hull_up: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct OceanExt {
    #[uniform(100)]
    pub params: OceanParams,
    #[texture(101)]
    #[sampler(102)]
    pub disp0: Handle<Image>,
    #[texture(103)]
    pub disp1: Handle<Image>,
    #[texture(104)]
    pub disp2: Handle<Image>,
    #[texture(105)]
    pub der0: Handle<Image>,
    #[texture(106)]
    pub der1: Handle<Image>,
    #[texture(107)]
    pub der2: Handle<Image>,
    #[texture(108)]
    #[sampler(109)]
    pub wake: Handle<Image>,
    #[texture(110, sample_type = "float", filterable = false)]
    pub depth: Handle<Image>,
    #[texture(111)]
    #[sampler(112)]
    pub refl: Handle<Image>,
}

impl MaterialExtension for OceanExt {
    fn vertex_shader() -> ShaderRef {
        OCEAN_SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        OCEAN_SHADER.into()
    }
}

pub type OceanMaterial = ExtendedMaterial<StandardMaterial, OceanExt>;

pub struct OceanPlugin;

impl Plugin for OceanPlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, OCEAN_SHADER, "ocean.wgsl", Shader::from_wgsl);
        // Kein Prepass: das Wasser verschiebt seine Punkte selbst (der Standard-Prepass kennt das nicht)
        app.add_plugins(MaterialPlugin::<OceanMaterial> { prepass_enabled: false, shadows_enabled: false, ..default() });
    }
}

#[derive(Component)]
pub struct OceanSurface {
    material: Handle<OceanMaterial>,
    disp: [Handle<Image>; CASCADES],
    der: [Handle<Image>; CASCADES],
    wake: Handle<Image>,
}

/// Gitter wird zur Mitte hin dichter: viel Detail bei der Kamera, wenig am Horizont.
fn grid_coord(i: usize) -> f32 {
    let s = i as f32 / GRID as f32 * 2.0 - 1.0;
    s * (INNER + (RADIUS - INNER) * s.powi(4))
}

/// Gitter springt in Vielfachen des feinsten Abstands mit (verhindert "Schwimmen" der Wellen).
fn snap_step() -> f32 {
    INNER * 2.0 / GRID as f32 * 4.0
}

/// f32 -> f16 (Halbgenau) fuer Rgba16Float-Texturen.
fn f16(v: f32) -> u16 {
    let b = v.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    let mant = b & 0x7f_ffff;
    if exp <= 0 {
        return sign;
    }
    if exp >= 31 {
        return sign | 0x7bff;
    }
    let bits = ((exp as u32) << 10) + ((mant + 0x1000) >> 13);
    sign | (bits.min(0x7bff) as u16)
}

fn repeat_sampler(aniso: bool) -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: if aniso { 8 } else { 1 },
        ..default()
    })
}

/// N x N RGBA-Feld mit Mip-Kette (2x2-Mittel, kachelbar) als Rgba16Float-Bytes.
fn field_bytes(field: &[[f32; 4]]) -> (Vec<u8>, u32) {
    let mut out = Vec::with_capacity(N * N * 8 * 4 / 3 + 64);
    let mut level: Vec<[f32; 4]> = field.to_vec();
    let mut n = N;
    let mut levels = 0;
    loop {
        for px in &level {
            for c in px {
                out.extend_from_slice(&f16(*c).to_le_bytes());
            }
        }
        levels += 1;
        if n == 1 {
            break;
        }
        let m = n / 2;
        let mut next = vec![[0.0f32; 4]; m * m];
        for y in 0..m {
            for x in 0..m {
                let a = level[(2 * y) * n + 2 * x];
                let b = level[(2 * y) * n + 2 * x + 1];
                let c = level[(2 * y + 1) * n + 2 * x];
                let d = level[(2 * y + 1) * n + 2 * x + 1];
                next[y * m + x] = std::array::from_fn(|k| (a[k] + b[k] + c[k] + d[k]) * 0.25);
            }
        }
        level = next;
        n = m;
    }
    (out, levels)
}

fn field_image(field: &[[f32; 4]]) -> Image {
    let (bytes, levels) = field_bytes(field);
    let level0 = bytes[..N * N * 8].to_vec();
    let mut img = Image::new(
        Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        level0,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    img.data = Some(bytes);
    img.texture_descriptor.mip_level_count = levels;
    img.sampler = repeat_sampler(true);
    img
}

fn wake_image() -> Image {
    let mut img = Image::new(
        Extent3d { width: WAKE_N as u32, height: WAKE_N as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        vec![0u8; WAKE_N * WAKE_N * 8],
        TextureFormat::Rgba16Float,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    img
}

/// Tiefenraster der Region (Tiefe, Wasserspiegel) fuer Flachwasser-Daempfung, Farbe und Uferschaum.
fn depth_image(coast: &Coast) -> (Image, Vec4, Vec4) {
    let (min, w, h, cell) = coast.grid_info();
    let px = crate::textures::par_rows(w as u32, h as u32, &|x, y| {
        let (wx, wz) = (min.x + x as f32 * cell, min.y + y as f32 * cell);
        [coast.depth(wx, wz), coast.water_level(wx, wz), 0.0f32, 0.0f32]
    });
    let mut bytes = Vec::with_capacity(w * h * 16);
    for p in &px {
        for c in p {
            bytes.extend_from_slice(&c.to_le_bytes());
        }
    }
    let img = Image::new(
        Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba32Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    (img, Vec4::new(min.x, min.y, cell, 1.0), Vec4::new(w as f32, h as f32, 0.0, 0.0))
}

pub fn spawn_ocean(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<OceanMaterial>>,
    mut images: ResMut<Assets<Image>>,
    ocean: Res<Ocean>,
    coast: Res<Coast>,
    reflection: Res<crate::reflection::Reflection>,
) {
    let t0 = std::time::Instant::now();
    let n = GRID + 1;
    let mut positions = Vec::with_capacity(n * n);
    for iz in 0..n {
        for ix in 0..n {
            positions.push([grid_coord(ix), 0.0, grid_coord(iz)]);
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    let uvs = vec![[0.0f32, 0.0]; positions.len()];
    let mut indices = Vec::with_capacity(GRID * GRID * 6);
    for iz in 0..GRID {
        for ix in 0..GRID {
            let a = (iz * n + ix) as u32;
            let b = a + 1;
            let c = a + n as u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices));

    let disp: [Handle<Image>; CASCADES] = std::array::from_fn(|c| images.add(field_image(&ocean.fft.cascades[c].disp)));
    let der: [Handle<Image>; CASCADES] = std::array::from_fn(|c| images.add(field_image(&ocean.fft.cascades[c].deriv)));
    let wake = images.add(wake_image());
    let (dimg, grid, dims) = depth_image(&coast);
    let depth = images.add(dimg);

    let params = OceanParams {
        sizes: Vec4::new(SIZES[0], SIZES[1], SIZES[2], 0.0),
        grid,
        grid_dims: dims,
        // Ostsee: dunkel blaugruen; Flachwasser heller, gruenlich; Streulicht tuerkis (linear)
        deep: Vec4::new(0.006, 0.026, 0.034, 1.0),
        shallow: Vec4::new(0.013, 0.048, 0.040, 1.0),
        sss: Vec4::new(0.012, 0.06, 0.05, 1.0),
        ..default()
    };
    let material = materials.add(OceanMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.05,
            metallic: 0.0,
            // F0 = 0.16 * r^2 = 0.02 (Wasser)
            reflectance: 0.35,
            // Durchsicht im Flachwasser (Wert je Pixel im Shader); hier nur einschalten
            specular_transmission: 0.5,
            thickness: 1.0,
            ior: 1.33,
            // Ostseewasser: Rot wird schnell geschluckt, gruenlich-blau bleibt
            attenuation_distance: 1.8,
            attenuation_color: Color::srgb(0.45, 0.78, 0.66),
            ..default()
        },
        extension: OceanExt {
            params,
            disp0: disp[0].clone(),
            disp1: disp[1].clone(),
            disp2: disp[2].clone(),
            der0: der[0].clone(),
            der1: der[1].clone(),
            der2: der[2].clone(),
            wake: wake.clone(),
            depth,
            refl: reflection.image.clone(),
        },
    });
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(material.clone()),
        Transform::default(),
        NoFrustumCulling,
        OceanSurface { material, disp, der, wake },
    ));
    println!("Wasser (FFT-Ozean) aufgebaut in {:.2} s", t0.elapsed().as_secs_f32());
}

/// Zeit weiterzaehlen und FFT-Felder fuer dieses Bild rechnen (vor der Bootsphysik).
pub fn advance_time(time: Res<Time>, mut ocean: ResMut<Ocean>) {
    let _t = crate::profil::span("fft");
    let dt = time.delta_secs();
    ocean.time += dt;
    let t = ocean.time;
    ocean.fft.compute(t, dt);
}

/// Tasten 0-6: Seegang einstellen.
pub fn sea_state_input(keys: Res<ButtonInput<KeyCode>>, mut ocean: ResMut<Ocean>) {
    const KEYS: [KeyCode; 7] = [
        KeyCode::Digit0,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
    ];
    for (state, key) in KEYS.iter().enumerate() {
        if keys.just_pressed(*key) && ocean.sea_state != state as u8 {
            ocean.sea_state = state as u8;
            ocean.rebuild();
        }
    }
}

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Texturen, Materialwerte und Gitterlage fuer dieses Bild setzen.
pub fn update_ocean_mesh(
    ocean: Res<Ocean>,
    boat: Query<(&Transform, &Boat), Without<OceanSurface>>,
    camera: Query<&GlobalTransform, With<crate::camera::ChaseCam>>,
    mut surface: Query<(&OceanSurface, &mut Transform)>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<OceanMaterial>>,
) {
    let _t = crate::profil::span("wassertexturen");
    let Ok((surf, mut tf)) = surface.single_mut() else {
        return;
    };
    let cam = camera.iter().next().map(|g| g.translation()).unwrap_or(Vec3::ZERO);
    let s = snap_step();
    tf.translation = Vec3::new((cam.x / s).round() * s, 0.0, (cam.z / s).round() * s);

    for c in 0..CASCADES {
        let cas = &ocean.fft.cascades[c];
        if let Some(img) = images.get_mut(&surf.disp[c]) {
            img.data = Some(field_bytes(&cas.disp).0);
        }
        if let Some(img) = images.get_mut(&surf.der[c]) {
            img.data = Some(field_bytes(&cas.deriv).0);
        }
    }

    // Bug-/Heckwellen und Schaum aus der Simulation (wake.rs) als Textur
    let mut wake_rect = Vec4::ZERO;
    let w = &ocean.wake;
    if w.active {
        let mut bytes = vec![0u8; WAKE_N * WAKE_N * 8];
        for (k, px) in bytes.chunks_exact_mut(8).enumerate() {
            let (h, foam, bub) = w.texel(k);
            px[0..2].copy_from_slice(&f16(h).to_le_bytes());
            px[2..4].copy_from_slice(&f16(foam).to_le_bytes());
            px[4..6].copy_from_slice(&f16(bub).to_le_bytes());
        }
        if let Some(img) = images.get_mut(&surf.wake) {
            img.data = Some(bytes);
        }
        // Texelmitte i liegt bei (origin + i) * dx
        wake_rect = Vec4::new((w.origin.x as f32 - 0.5) * w.dx, (w.origin.y as f32 - 0.5) * w.dx, w.size(), 1.0);
    }

    let (hull, hull_size, hull_fwd, hull_up) = match boat.single() {
        Ok((btf, b)) => {
            let fwd = btf.rotation * Vec3::NEG_Z;
            (
                btf.translation.extend(0.0),
                // Boden im Boot ~ 0,1 m ueber der Wasserlinie in Ruhelage
                Vec4::new(b.size.x * 0.5 - 0.05, b.size.y * 0.5 - 0.05, 1.0, 0.1),
                fwd.extend(0.0),
                (btf.rotation * Vec3::Y).extend(b.size.y * 0.5),
            )
        }
        Err(_) => (Vec4::ZERO, Vec4::ZERO, Vec4::ZERO, Vec4::ZERO),
    };

    if let Some(m) = materials.get_mut(&surf.material) {
        let p = &mut m.extension.params;
        p.sizes.w = ocean.time;
        p.grid_dims.z = ocean.significant_height();
        p.grid_dims.w = 1.0;
        p.wake_rect = wake_rect;
        p.hull = hull;
        p.hull_fwd = hull_fwd;
        p.hull_up = hull_up;
        p.hull_size = hull_size;
        let to = (ocean.wind_from_deg + 180.0).to_radians();
        p.wind = Vec4::new(to.sin(), -to.cos(), 0.0, 0.0);

    }
}
