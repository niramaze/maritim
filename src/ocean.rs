//! Wellenmodell und Meeresoberflaeche.
//!
//! Die Wellen sind eine Summe von Sinuswellen mit echter Tiefwasser-Dispersion
//! (omega^2 = g * k). Physik und Grafik verwenden exakt dieselbe Hoehenfunktion,
//! damit das Boot genau auf der sichtbaren Welle liegt.
//! Naechster Ausbauschritt: FFT-Ozean (Tessendorf) mit JONSWAP-Spektrum aus
//! echten Wetterdaten.

use std::f32::consts::TAU;

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::view::NoFrustumCulling;

use crate::boat::Boat;
use crate::coast::{water_color, Coast};

pub const G: f32 = 9.81;

#[derive(Clone, Copy)]
struct Wave {
    dir: Vec2, // Laufrichtung in (x, z)
    k: f32,    // Wellenzahl 2*pi/Lambda
    omega: f32,
    amp: f32,
    phase: f32,
}

#[derive(Resource)]
pub struct Ocean {
    waves: Vec<Wave>,
    /// Seegang nach Douglas-Skala (0..=6)
    pub sea_state: u8,
    /// Windrichtung in Grad (woher der Wind kommt)
    pub wind_from_deg: f32,
    pub time: f32,
}

/// Signifikante Wellenhoehe Hs in Metern je Seegang (Douglas-Skala, Mittelwerte).
pub fn significant_wave_height(sea_state: u8) -> f32 {
    match sea_state {
        0 => 0.0,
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
        let mut ocean = Self {
            waves: Vec::new(),
            sea_state,
            wind_from_deg,
            time: 0.0,
        };
        ocean.rebuild();
        ocean
    }

    pub fn significant_height(&self) -> f32 {
        significant_wave_height(self.sea_state)
    }

    /// Erzeugt die Wellenkomponenten passend zu Seegang und Windrichtung.
    pub fn rebuild(&mut self) {
        self.waves.clear();
        let hs = self.significant_height();
        if hs <= 0.0 {
            return;
        }
        // Wellenlaenge der Hauptwelle waechst mit dem Seegang
        let peak_len = 8.0 + hs * 22.0;
        const FACT: [f32; 8] = [1.0, 0.72, 0.53, 0.39, 0.28, 0.2, 0.14, 0.1];
        const ANG: [f32; 8] = [0.0, 22.0, -28.0, 47.0, -51.0, 12.0, -70.0, 75.0];

        let weights: Vec<f32> = FACT.iter().map(|f| f.powf(1.5)).collect();
        let sum_sq: f32 = weights.iter().map(|w| w * w).sum();
        // Hs = 4 * sigma, sigma^2 = Summe(a^2) / 2
        let sigma = hs / 4.0;
        let scale = (2.0 * sigma * sigma / sum_sq).sqrt();

        // Wellen laufen in die Richtung, in die der Wind weht
        let to_dir = (self.wind_from_deg + 180.0).to_radians();
        for i in 0..FACT.len() {
            let len = peak_len * FACT[i];
            let k = TAU / len;
            let omega = (G * k).sqrt();
            let amp = (weights[i] * scale).min(0.12 / k); // Steilheit begrenzen
            let ang = to_dir + ANG[i].to_radians();
            self.waves.push(Wave {
                dir: Vec2::new(ang.sin(), -ang.cos()),
                k,
                omega,
                amp,
                phase: i as f32 * 2.399,
            });
        }
    }

    #[inline]
    fn theta(&self, w: &Wave, x: f32, z: f32) -> f32 {
        w.k * (w.dir.x * x + w.dir.y * z) - w.omega * self.time + w.phase
    }

    /// Wasserhoehe an (x, z).
    pub fn height(&self, x: f32, z: f32) -> f32 {
        self.waves
            .iter()
            .map(|w| w.amp * self.theta(w, x, z).sin())
            .sum()
    }

    /// Wasserhoehe und Steigung (dh/dx, dh/dz).
    pub fn height_and_gradient(&self, x: f32, z: f32) -> (f32, f32, f32) {
        let (mut h, mut gx, mut gz) = (0.0, 0.0, 0.0);
        for w in &self.waves {
            let (s, c) = self.theta(w, x, z).sin_cos();
            h += w.amp * s;
            let d = w.amp * w.k * c;
            gx += d * w.dir.x;
            gz += d * w.dir.y;
        }
        (h, gx, gz)
    }

    /// Vertikale Geschwindigkeit der Wasseroberflaeche (fuer Daempfung).
    pub fn vertical_velocity(&self, x: f32, z: f32) -> f32 {
        self.waves
            .iter()
            .map(|w| -w.amp * w.omega * self.theta(w, x, z).cos())
            .sum()
    }
}

// ---------------------------------------------------------------------------
// Darstellung
// ---------------------------------------------------------------------------

const GRID: usize = 200;
/// Gitterabstand in der Mitte ~ INNER / (GRID/2) Meter
const INNER: f32 = 150.0;
/// Radius der Wasserflaeche in Metern
const RADIUS: f32 = 8_000.0;
/// Gitter springt in diesen Schritten mit dem Boot mit (verhindert "Schwimmen")
const SNAP: f32 = 10.0;
/// Ab dieser Entfernung werden Wellen ausgeblendet (gegen Flimmern)
const FADE_START: f32 = 300.0;
const FADE_END: f32 = 1_500.0;

#[derive(Component)]
pub struct OceanSurface {
    mesh: Handle<Mesh>,
    local_xz: Vec<Vec2>,
}

/// Gitter wird zur Mitte hin dichter: viel Detail beim Boot, wenig am Horizont.
fn grid_coord(i: usize) -> f32 {
    let s = i as f32 / GRID as f32 * 2.0 - 1.0;
    s * (INNER + (RADIUS - INNER) * s.powi(4))
}

pub fn spawn_ocean(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let n = GRID + 1;
    let mut local_xz = Vec::with_capacity(n * n);
    for iz in 0..n {
        for ix in 0..n {
            local_xz.push(Vec2::new(grid_coord(ix), grid_coord(iz)));
        }
    }
    let positions: Vec<[f32; 3]> = local_xz.iter().map(|p| [p.x, 0.0, p.y]).collect();
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    let colors = vec![water_color(20.0); positions.len()];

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

    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices));
    let handle = meshes.add(mesh);

    // Farbe kommt aus den Vertex-Farben (abhaengig von der Wassertiefe)
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.12,
        metallic: 0.0,
        reflectance: 0.4,
        ..default()
    });

    commands.spawn((
        Mesh3d(handle.clone()),
        MeshMaterial3d(material),
        Transform::default(),
        NoFrustumCulling,
        OceanSurface {
            mesh: handle,
            local_xz,
        },
    ));
}

pub fn advance_time(time: Res<Time>, mut ocean: ResMut<Ocean>) {
    ocean.time += time.delta_secs();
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

pub fn update_ocean_mesh(
    ocean: Res<Ocean>,
    coast: Res<Coast>,
    boat: Query<&Transform, (With<Boat>, Without<OceanSurface>)>,
    mut surface: Query<(&OceanSurface, &mut Transform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    wake: Option<Res<crate::wake::Wake>>,
) {
    let wake_bounds = wake.as_ref().map(|w| w.bounds());
    let Ok((surf, mut tf)) = surface.single_mut() else {
        return;
    };
    let center = boat
        .single()
        .map(|b| b.translation)
        .unwrap_or(Vec3::ZERO);
    let cx = (center.x / SNAP).round() * SNAP;
    let cz = (center.z / SNAP).round() * SNAP;
    tf.translation = Vec3::new(cx, 0.0, cz);

    let mut positions = Vec::with_capacity(surf.local_xz.len());
    let mut normals = Vec::with_capacity(surf.local_xz.len());
    let mut colors = Vec::with_capacity(surf.local_xz.len());
    for p in &surf.local_xz {
        let (wx, wz) = (cx + p.x, cz + p.y);
        let depth = coast.depth(wx, wz);
        // Bug-/Heckwelle und Schaum (wake.rs), nur im Bereich der Spur
        let (wake_h, foam) = match (&wake, wake_bounds) {
            (Some(w), Some((c, r))) if (Vec2::new(wx, wz) - c).length_squared() < r * r => w.sample(wx, wz, ocean.time),
            _ => (0.0, 0.0),
        };
        let mut col = water_color(depth);
        if foam > 0.01 {
            for k in 0..3 {
                col[k] += (0.85 - col[k]) * foam * 0.85;
            }
        }
        colors.push(col);
        // Gleiche Daempfung wie in der Physik (coast::water_height)
        let fade = (1.0 - smoothstep(FADE_START, FADE_END, p.length())) * coast.wave_factor(wx, wz);
        if fade <= 0.0 && wake_h == 0.0 {
            positions.push([p.x, coast.water_level(wx, wz), p.y]);
            normals.push([0.0, 1.0, 0.0]);
            continue;
        }
        let (h, gx, gz) = ocean.height_and_gradient(wx, wz);
        // Steigung der Spurwellen numerisch (nur wo sie wirken)
        let (wgx, wgz) = match (&wake, wake_h != 0.0) {
            (Some(w), true) => {
                let e = 0.5;
                let hx = w.sample(wx + e, wz, ocean.time).0;
                let hz = w.sample(wx, wz + e, ocean.time).0;
                ((hx - wake_h) / e, (hz - wake_h) / e)
            }
            _ => (0.0, 0.0),
        };
        positions.push([p.x, coast.water_level(wx, wz) + h * fade + wake_h, p.y]);
        let n = Vec3::new(-gx * fade - wgx, 1.0, -gz * fade - wgz).normalize();
        normals.push(n.to_array());
    }

    if let Some(mesh) = meshes.get_mut(&surf.mesh) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    }
}
