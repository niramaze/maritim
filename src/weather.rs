//! Wetter (Taste Y): klar -> Dunst -> Nebel -> Regen.
//! - Sichtweite ueber den Entfernungsnebel (Radar sieht weiter durch!)
//! - bedeckter Himmel: graue Wolkenkuppel verdeckt den blauen Atmosphaerenhimmel, Sonne schwaecher
//! - Regen: fallende Streifen um die Kamera (zwei uebereinander liegende Kopien, nahtlos)

use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::camera::ChaseCam;
use crate::daynight::{DayTime, Sun};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    Klar,
    Dunst,
    Nebel,
    Regen,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Klar => "klar",
            Kind::Dunst => "Dunst (Sicht 8 km)",
            Kind::Nebel => "Nebel (Sicht 400 m)",
            Kind::Regen => "Regen (Sicht 3 km)",
        }
    }
    /// (Nebel-Beginn, Sichtweite) in Metern
    fn fog(self) -> (f32, f32) {
        match self {
            Kind::Klar => (3_000.0, 40_000.0),
            Kind::Dunst => (600.0, 8_000.0),
            Kind::Nebel => (15.0, 400.0),
            Kind::Regen => (150.0, 3_000.0),
        }
    }
    fn overcast(self) -> f32 {
        match self {
            Kind::Klar => 0.0,
            Kind::Dunst => 0.35,
            Kind::Nebel => 1.0,
            Kind::Regen => 0.9,
        }
    }
}

#[derive(Resource, Default)]
pub struct Weather {
    pub kind: Kind,
    /// sanfter Uebergang 0..1 je Groesse
    fog_start: f32,
    fog_end: f32,
    pub overcast: f32,
}

#[derive(Component)]
pub struct CloudDome(Handle<StandardMaterial>);
#[derive(Component)]
pub struct Rain;

const RAIN_BOX: f32 = 40.0;
const RAIN_H: f32 = 30.0;
const RAIN_SPEED: f32 = 9.0;

pub struct WeatherPlugin;

impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Weather>()
            .add_systems(Startup, spawn_weather)
            .add_systems(Update, (weather_input, apply_weather).chain().after(crate::daynight::update_lighting));
    }
}

fn spawn_weather(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    // Wolkenkuppel: Kugel, innen sichtbar
    let dome_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.6, 0.62, 0.65, 0.0),
        unlit: true,
        fog_enabled: false,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Sphere::new(50_000.0).mesh().uv(32, 16))),
        MeshMaterial3d(dome_mat.clone()),
        Transform::default(),
        Visibility::Hidden,
        CloudDome(dome_mat),
    ));
    // Regenstreifen
    let mut pos = Vec::new();
    let mut idx = Vec::new();
    let mut seed: u32 = 777;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    for _ in 0..2500 {
        let p = Vec3::new((rnd() - 0.5) * RAIN_BOX, rnd() * RAIN_H, (rnd() - 0.5) * RAIN_BOX);
        let len = 0.6 + rnd() * 0.5;
        let w = 0.008;
        let b = pos.len() as u32;
        for v in [p + Vec3::new(-w, 0.0, 0.0), p + Vec3::new(w, 0.0, 0.0), p + Vec3::new(w, len, 0.0), p + Vec3::new(-w, len, 0.0)] {
            pos.push(v.to_array());
        }
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        let b = pos.len() as u32;
        for v in [p + Vec3::new(0.0, 0.0, -w), p + Vec3::new(0.0, 0.0, w), p + Vec3::new(0.0, len, w), p + Vec3::new(0.0, len, -w)] {
            pos.push(v.to_array());
        }
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    let n = pos.len();
    let mesh = meshes.add(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
            .with_inserted_indices(Indices::U32(idx)),
    );
    let rain_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.75, 0.8, 0.85, 0.35),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    for k in 0..2 {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(rain_mat.clone()),
            Transform::from_xyz(0.0, k as f32 * RAIN_H, 0.0),
            Visibility::Hidden,
            Rain,
        ));
    }
}

fn weather_input(keys: Res<ButtonInput<KeyCode>>, mut w: ResMut<Weather>, mut toast: Query<(&mut Text, &mut Node, &mut crate::savegame::Toast)>, time: Res<Time>) {
    if keys.just_pressed(KeyCode::KeyY) {
        w.kind = match w.kind {
            Kind::Klar => Kind::Dunst,
            Kind::Dunst => Kind::Nebel,
            Kind::Nebel => Kind::Regen,
            Kind::Regen => Kind::Klar,
        };
        crate::savegame::show_toast(&mut toast, time.elapsed_secs(), format!("Wetter: {}", w.kind.name()));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn apply_weather(
    time: Res<Time>,
    dt: Res<DayTime>,
    mut w: ResMut<Weather>,
    cam: Query<&Transform, (With<ChaseCam>, Without<Rain>, Without<CloudDome>)>,
    mut fog: Query<&mut DistanceFog>,
    mut sun: Query<&mut DirectionalLight, With<Sun>>,
    mut ambient: ResMut<AmbientLight>,
    mut dome: Query<(&CloudDome, &mut Transform, &mut Visibility), (Without<Rain>, Without<ChaseCam>)>,
    mut rain: Query<(&mut Transform, &mut Visibility), (With<Rain>, Without<CloudDome>, Without<ChaseCam>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (start, end) = w.kind.fog();
    let k = (time.delta_secs() * 0.8).min(1.0);
    if w.fog_end == 0.0 {
        (w.fog_start, w.fog_end) = (start, end);
    }
    w.fog_start += (start - w.fog_start) * k;
    w.fog_end += (end - w.fog_end) * k;
    w.overcast += (w.kind.overcast() - w.overcast) * k;
    let day = crate::ocean::smoothstep(-8.0, 12.0, dt.sun_elevation_deg());
    let grey = Vec3::new(0.62, 0.64, 0.67) * (0.06 + 0.9 * day);
    for mut f in &mut fog {
        f.falloff = FogFalloff::Linear { start: w.fog_start, end: w.fog_end };
        if w.overcast > 0.01 {
            // Nebelfarbe zum Grau der Wolken hin (update_lighting setzt vorher die Himmelsfarbe)
            let c = f.color.to_linear();
            let g = Color::srgb(grey.x, grey.y, grey.z).to_linear();
            f.color = Color::LinearRgba(c.mix(&g, w.overcast));
        }
    }
    // Sonne hinter Wolken: schwaecher, dafuer mehr Streulicht
    if let Ok(mut s) = sun.single_mut() {
        s.illuminance *= 1.0 - 0.75 * w.overcast;
    }
    ambient.brightness *= 1.0 + 0.6 * w.overcast;
    let Ok(cam) = cam.single() else {
        return;
    };
    if let Ok((d, mut tf, mut vis)) = dome.single_mut() {
        tf.translation = cam.translation;
        vis.set_if_neq(if w.overcast > 0.01 { Visibility::Inherited } else { Visibility::Hidden });
        let want = Color::srgba(grey.x, grey.y, grey.z, w.overcast.min(1.0));
        if materials.get(&d.0).is_some_and(|m| m.base_color != want) {
            if let Some(m) = materials.get_mut(&d.0) {
                m.base_color = want;
            }
        }
    }
    let raining = w.kind == Kind::Regen;
    let fall = (time.elapsed_secs() * RAIN_SPEED) % RAIN_H;
    for (k, (mut tf, mut vis)) in rain.iter_mut().enumerate() {
        vis.set_if_neq(if raining { Visibility::Inherited } else { Visibility::Hidden });
        // Gitter mit der Kamera mitfuehren (in Kastengroesse springen ist unsichtbar, da zufaellig verteilt)
        tf.translation = Vec3::new(cam.translation.x, cam.translation.y - RAIN_H + k as f32 * RAIN_H - fall + RAIN_H * 0.5, cam.translation.z);
    }
}
