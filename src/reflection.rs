//! Spiegelungen im Wasser (planare Reflexion, wie in vielen AAA-Spielen fuer grosse Wasserflaechen).
//!
//! Eine zweite Kamera steht gespiegelt unter der Wasseroberflaeche (y' = 2 * Wasserspiegel - y) und
//! blickt gespiegelt nach oben. Was sie an einem Punkt der Wasserflaeche sieht, ist genau das, was
//! sich dort spiegelt. Sie rendert in eine Textur (halbe Aufloesung, HDR, ohne Tonemapping); der
//! Wasser-Shader projiziert jeden Wasserpunkt mit ihrer Matrix in diese Textur, verschiebt ihn
//! etwas mit der Wellen-Normalen (verzerrte Spiegelung) und mischt nach Fresnel.
//! Himmel bleibt durchsichtig (Alpha 0) - dort spiegelt die Umgebungskarte wie bisher.
//! Das Wasser selbst blendet sich fuer diese Kamera aus (sie steht immer unter dem Wasserspiegel).

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::pbr::DistanceFog;
use bevy::prelude::*;
use bevy::math::Vec3A;
use bevy::render::camera::{CameraProjection, RenderTarget, SubCameraView};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::render_asset::RenderAssetUsages;

use crate::camera::ChaseCam;
use crate::coast::Coast;

#[derive(Component)]
pub struct ReflectionCam;

#[derive(Resource)]
pub struct Reflection {
    pub image: Handle<Image>,
    /// Welt -> Clip der Spiegelkamera (fuer den Wasser-Shader)
    pub view_proj: Mat4,
    pub ready: bool,
}

/// Sichtfeld etwas groesser als die Hauptkamera: die Wellen lenken den Blick auch seitlich ab
const FOV_SCALE: f32 = 1.25;

/// Perspektive mit schraeger Nahebene (Lengyel 2005): die Nahebene liegt genau auf der
/// Wasseroberflaeche. Alles darunter (Rumpfunterseiten, Grund) wird nicht gezeichnet und taucht
/// daher auch nicht in der Spiegelung auf. Angepasst an Bevys umgekehrte, unendliche Tiefe:
/// Zeile z = Zeile w - k * Ebene  ->  sichtbar, wenn Ebene . v >= 0.
#[derive(Debug, Clone)]
pub struct ObliqueProjection {
    pub fov: f32,
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
    /// Ebene im Kameraraum (n.x, n.y, n.z, d), positiv auf der sichtbaren Seite
    pub plane: Vec4,
}

impl ObliqueProjection {
    /// Faktor k: kleine Werte = mehr Hoehe sichtbar, grosse = genauere Tiefe (Hoehe <= Abstand / k)
    const K: f32 = 0.15;
}

impl CameraProjection for ObliqueProjection {
    fn get_clip_from_view(&self) -> Mat4 {
        let mut m = Mat4::perspective_infinite_reverse_rh(self.fov, self.aspect, self.near);
        if self.plane.truncate().length_squared() < 0.5 {
            return m;
        }
        let row_w = m.row(3);
        let row_z = row_w - self.plane * Self::K;
        m.x_axis.z = row_z.x;
        m.y_axis.z = row_z.y;
        m.z_axis.z = row_z.z;
        m.w_axis.z = row_z.w;
        m
    }
    fn get_clip_from_view_for_sub(&self, _sub_view: &SubCameraView) -> Mat4 {
        self.get_clip_from_view()
    }
    fn update(&mut self, width: f32, height: f32) {
        if width > 0.0 && height > 0.0 {
            self.aspect = width / height;
        }
    }
    fn far(&self) -> f32 {
        self.far
    }
    fn get_frustum_corners(&self, z_near: f32, z_far: f32) -> [Vec3A; 8] {
        let t = (self.fov / 2.0).tan();
        let a = z_near.abs() * t;
        let b = z_far.abs() * t;
        let r = self.aspect;
        [
            Vec3A::new(a * r, -a, z_near),
            Vec3A::new(a * r, a, z_near),
            Vec3A::new(-a * r, a, z_near),
            Vec3A::new(-a * r, -a, z_near),
            Vec3A::new(b * r, -b, z_far),
            Vec3A::new(b * r, b, z_far),
            Vec3A::new(-b * r, b, z_far),
            Vec3A::new(-b * r, -b, z_far),
        ]
    }
}

pub fn spawn_reflection(mut commands: Commands, mut images: ResMut<Assets<Image>>, windows: Query<&Window>) {
    let (w, h) = windows
        .iter()
        .next()
        .map(|w| (w.physical_width().max(640) / 2, w.physical_height().max(360) / 2))
        .unwrap_or((960, 540));
    let mut img = Image::new_fill(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        &[0u8; 8],
        TextureFormat::Rgba16Float,
        // auch im Hauptspeicher halten: Bevy liest dort jedes Mal die Zielgroesse, sonst bleibt die
        // Kamera nach dem ersten Bild stehen (FEHLER.md Nr. 51)
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    let image = images.add(img);
    commands.spawn((
        Camera3d::default(),
        Camera {
            hdr: true,
            order: -1,
            is_active: !crate::profil::off("spiegel"),
            target: RenderTarget::Image(image.clone().into()),
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
        Tonemapping::None,
        Msaa::Off,
        Projection::custom(ObliqueProjection {
            fov: std::f32::consts::FRAC_PI_4 * FOV_SCALE,
            aspect: w as f32 / h as f32,
            near: 0.3,
            far: 60_000.0,
            plane: Vec4::ZERO,
        }),
        DistanceFog {
            color: crate::SKY,
            falloff: bevy::pbr::FogFalloff::Linear { start: 3_000.0, end: 40_000.0 },
            ..default()
        },
        Transform::from_xyz(0.0, -5.0, 15.0),
        ReflectionCam,
    ));
    commands.insert_resource(Reflection { image, view_proj: Mat4::IDENTITY, ready: false });
}

/// Spiegelkamera an die Hauptkamera haengen (nach der Kamerafuehrung, vor dem Wasser).
#[allow(clippy::type_complexity)]
pub fn follow_reflection(
    coast: Res<Coast>,
    main: Query<(&Transform, &Projection, Option<&EnvironmentMapLight>, Option<&DistanceFog>), (With<ChaseCam>, Without<ReflectionCam>)>,
    mut refl: Query<(Entity, &mut Transform, &Camera, &mut Projection, Option<&EnvironmentMapLight>, &mut DistanceFog), With<ReflectionCam>>,
    mut res: ResMut<Reflection>,
    mut commands: Commands,
    mut materials: ResMut<Assets<crate::ocean::OceanMaterial>>,
) {
    let (Ok((mtf, mproj, menv, mfog)), Ok((e, mut tf, cam, mut proj, renv, mut fog))) = (main.single(), refl.single_mut()) else {
        return;
    };
    let level = coast.water_level(mtf.translation.x, mtf.translation.z);
    let p = mtf.translation;
    let mirrored = Vec3::new(p.x, 2.0 * level - p.y, p.z);
    let f = mtf.forward();
    let fm = Vec3::new(f.x, -f.y, f.z);
    let up = if fm.y.abs() > 0.98 { Vec3::Z } else { Vec3::Y };
    *tf = Transform::from_translation(mirrored).looking_to(fm, up);
    // Wasserebene (etwas tiefer, damit nichts an der Wasserlinie fehlt) in den Kameraraum
    let world_from_view = tf.compute_matrix();
    let plane_world = Vec4::new(0.0, 1.0, 0.0, -(level - 0.05));
    let plane_view = world_from_view.transpose() * plane_world;
    let mut clip_from_view = Mat4::IDENTITY;
    if let (Projection::Perspective(m), Projection::Custom(c)) = (mproj, proj.as_mut()) {
        if let Some(o) = c.get_mut::<ObliqueProjection>() {
            o.fov = (m.fov * FOV_SCALE).min(2.6);
            o.plane = plane_view;
            clip_from_view = o.get_clip_from_view();
        }
    }
    // gleiche Umgebungsbeleuchtung und gleicher Dunst wie die Hauptkamera
    if let Some(env) = menv {
        if renv.is_none_or(|r| (r.intensity - env.intensity).abs() > 1.0 || r.specular_map != env.specular_map) {
            commands.entity(e).insert(env.clone());
        }
    }
    if let Some(mf) = mfog {
        fog.color = mf.color;
        fog.falloff = mf.falloff.clone();
    }
    if clip_from_view == Mat4::IDENTITY || !cam.is_active {
        return;
    }
    res.view_proj = clip_from_view * world_from_view.inverse();
    res.ready = true;
    // direkt ins Wassermaterial: Matrix passt so genau zum Bild der Spiegelkamera in diesem Frame
    for (_, m) in materials.iter_mut() {
        m.extension.params.refl_vp = res.view_proj;
        m.extension.params.refl_info = Vec4::new(1.0, 0.0, 0.0, 0.0);
    }
}
