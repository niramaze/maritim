//! Seekarten-Symbole, selbst gezeichnet (angelehnt an INT 1 / IHO S-52).
//!
//! Jedes Symbol wird in eine kleine Textur (64 x 64) gemalt, mit 4x4-Supersampling
//! fuer glatte Kanten. Koordinaten im Symbol: 0..1, y nach oben.

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::seamarks::{colour_rgb, Data};

const N: u32 = 64;
const SS: u32 = 4;
type Rgba = [f32; 4];
const BLACK: Rgba = [0.05, 0.05, 0.05, 1.0];
pub const MAGENTA: Vec3 = Vec3::new(0.78, 0.0, 0.56);

// ---------------------------------------------------------------------------
// Mini-Zeichenbibliothek
// ---------------------------------------------------------------------------

struct Canvas {
    px: Vec<Rgba>, // vormultipliziertes Alpha
}

impl Canvas {
    fn new() -> Self {
        Self {
            px: vec![[0.0; 4]; (N * N) as usize],
        }
    }

    /// Malt ueberall dort, wo `f` eine Farbe liefert (mit Kantenglaettung).
    fn paint(&mut self, f: impl Fn(Vec2) -> Option<Rgba>) {
        let k = 1.0 / (SS * SS) as f32;
        for y in 0..N {
            for x in 0..N {
                let mut acc = [0.0f32; 4];
                for sy in 0..SS {
                    for sx in 0..SS {
                        let p = Vec2::new(
                            (x as f32 + (sx as f32 + 0.5) / SS as f32) / N as f32,
                            1.0 - (y as f32 + (sy as f32 + 0.5) / SS as f32) / N as f32,
                        );
                        if let Some(c) = f(p) {
                            acc[0] += c[0] * c[3];
                            acc[1] += c[1] * c[3];
                            acc[2] += c[2] * c[3];
                            acc[3] += c[3];
                        }
                    }
                }
                let d = &mut self.px[(y * N + x) as usize];
                let a = acc[3] * k;
                for i in 0..4 {
                    d[i] = acc[i] * k + d[i] * (1.0 - a);
                }
            }
        }
    }

    fn image(&self) -> Image {
        let mut data = Vec::with_capacity((N * N * 4) as usize);
        for p in &self.px {
            let a = p[3];
            let s = |v: f32| if a > 1e-4 { ((v / a).clamp(0.0, 1.0) * 255.0) as u8 } else { 0 };
            data.extend_from_slice(&[s(p[0]), s(p[1]), s(p[2]), (a.clamp(0.0, 1.0) * 255.0) as u8]);
        }
        Image::new(
            Extent3d {
                width: N,
                height: N,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        )
    }
}

#[derive(Clone)]
enum Shape {
    Rect(Vec2, Vec2),
    Circle(Vec2, f32),
    Ellipse(Vec2, Vec2),
    Poly(Vec<Vec2>),
}

impl Shape {
    fn contains(&self, p: Vec2) -> bool {
        match self {
            Shape::Rect(a, b) => p.x >= a.x && p.x <= b.x && p.y >= a.y && p.y <= b.y,
            Shape::Circle(c, r) => p.distance_squared(*c) <= r * r,
            Shape::Ellipse(c, r) => {
                let q = (p - *c) / *r;
                q.length_squared() <= 1.0
            }
            Shape::Poly(pts) => {
                let mut inside = false;
                let n = pts.len();
                for i in 0..n {
                    let (a, b) = (pts[i], pts[(i + 1) % n]);
                    if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                        inside = !inside;
                    }
                }
                inside
            }
        }
    }

    fn bbox(&self) -> (Vec2, Vec2) {
        match self {
            Shape::Rect(a, b) => (*a, *b),
            Shape::Circle(c, r) => (*c - Vec2::splat(*r), *c + Vec2::splat(*r)),
            Shape::Ellipse(c, r) => (*c - *r, *c + *r),
            Shape::Poly(pts) => (
                pts.iter().copied().reduce(Vec2::min).unwrap_or_default(),
                pts.iter().copied().reduce(Vec2::max).unwrap_or_default(),
            ),
        }
    }

    /// Randbereich (innen, nahe der Kante) fuer schwarze Umrisse.
    fn on_edge(&self, p: Vec2, w: f32) -> bool {
        if !self.contains(p) {
            return false;
        }
        const DIRS: [Vec2; 8] = [
            Vec2::new(1.0, 0.0),
            Vec2::new(-1.0, 0.0),
            Vec2::new(0.0, 1.0),
            Vec2::new(0.0, -1.0),
            Vec2::new(0.7, 0.7),
            Vec2::new(-0.7, 0.7),
            Vec2::new(0.7, -0.7),
            Vec2::new(-0.7, -0.7),
        ];
        DIRS.iter().any(|d| !self.contains(p + *d * w))
    }
}

fn rgba(c: Vec3) -> Rgba {
    [c.x, c.y, c.z, 1.0]
}

fn paint_shape(cv: &mut Canvas, shape: &Shape, colours: &[Vec3], vertical: bool, outline: f32) {
    let (lo, hi) = shape.bbox();
    let n = colours.len().max(1);
    cv.paint(|p| {
        if !shape.contains(p) {
            return None;
        }
        let t = if vertical {
            (p.x - lo.x) / (hi.x - lo.x).max(1e-4)
        } else {
            (hi.y - p.y) / (hi.y - lo.y).max(1e-4)
        };
        let i = ((t * n as f32).floor() as usize).min(n - 1);
        Some(rgba(colours.get(i).copied().unwrap_or(Vec3::splat(0.6))))
    });
    if outline > 0.0 {
        cv.paint(|p| shape.on_edge(p, outline).then_some(BLACK));
    }
}

fn ring(cv: &mut Canvas, c: Vec2, r: f32, w: f32) {
    cv.paint(|p| ((p.distance(c) - r).abs() < w).then_some(BLACK));
}

fn star(c: Vec2, r_out: f32, r_in: f32) -> Shape {
    Shape::Poly(
        (0..10)
            .map(|i| {
                let a = std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { r_out } else { r_in };
                c + Vec2::new(a.cos(), a.sin()) * r
            })
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// Seezeichen
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Buoy,
    Beacon,
    Light,
    Lighthouse,
    Pile,
}

impl SymbolKind {
    pub fn classify(d: &Data) -> Option<Self> {
        Some(match d.kind.as_str() {
            k if k.starts_with("buoy_") => Self::Buoy,
            k if k.starts_with("beacon_") => Self::Beacon,
            "light_major" => Self::Lighthouse,
            "landmark" if !d.light_colour.is_empty() => Self::Lighthouse,
            "light_minor" | "landmark" => Self::Light,
            "mooring" => Self::Pile,
            _ => return None,
        })
    }

    /// Ankerpunkt des Symbols (= Position des Seezeichens), Bevy-Anchor-Koordinaten
    pub fn anchor(self) -> Vec2 {
        match self {
            Self::Buoy | Self::Beacon => Vec2::new(0.0, -0.4),
            _ => Vec2::ZERO,
        }
    }

    /// Anzeigegroesse in Pixeln
    pub fn size_px(self) -> f32 {
        match self {
            Self::Buoy | Self::Beacon => 30.0,
            Self::Lighthouse => 28.0,
            Self::Light => 18.0,
            Self::Pile => 7.0,
        }
    }

    /// Ab welchem Massstab (Meter pro Pixel) das Symbol sichtbar ist
    pub fn max_scale(self, d: &Data) -> f32 {
        match self {
            Self::Lighthouse => 200.0,
            Self::Buoy if d.kind == "buoy_special_purpose" && d.light_colour.is_empty() => 6.0,
            Self::Buoy | Self::Light => 30.0,
            Self::Beacon => 12.0,
            Self::Pile => 2.5,
        }
    }
}

fn topmark_colour(d: &Data, body: &[Vec3]) -> Vec3 {
    match d.kind.as_str() {
        k if k.ends_with("cardinal") || k.ends_with("isolated_danger") => colour_rgb("black"),
        "buoy_safe_water" => colour_rgb("red"),
        _ => body.first().copied().unwrap_or(colour_rgb("black")),
    }
}

fn topmark(cv: &mut Canvas, kind: &str, y: f32, colour: Vec3) {
    let up = |y0: f32| Shape::Poly(vec![Vec2::new(0.41, y0), Vec2::new(0.59, y0), Vec2::new(0.5, y0 + 0.13)]);
    let down = |y0: f32| Shape::Poly(vec![Vec2::new(0.41, y0 + 0.13), Vec2::new(0.59, y0 + 0.13), Vec2::new(0.5, y0)]);
    let shapes: Vec<Shape> = match kind.to_ascii_lowercase().as_str() {
        "cylinder" => vec![Shape::Rect(Vec2::new(0.43, y), Vec2::new(0.57, y + 0.13))],
        "cone, point up" => vec![up(y)],
        "cone, point down" => vec![down(y)],
        "2 cones up" => vec![up(y), up(y + 0.15)],
        "2 cones down" => vec![down(y), down(y + 0.15)],
        "2 cones point together" => vec![up(y), down(y + 0.15)],
        "2 cones base together" => vec![down(y), up(y + 0.15)],
        "sphere" => vec![Shape::Circle(Vec2::new(0.5, y + 0.065), 0.065)],
        "2 spheres" => vec![
            Shape::Circle(Vec2::new(0.5, y + 0.06), 0.06),
            Shape::Circle(Vec2::new(0.5, y + 0.19), 0.06),
        ],
        k if k.contains("x-shape") || k.contains("cross") => vec![
            Shape::Poly(vec![
                Vec2::new(0.41, y),
                Vec2::new(0.45, y),
                Vec2::new(0.59, y + 0.15),
                Vec2::new(0.55, y + 0.15),
            ]),
            Shape::Poly(vec![
                Vec2::new(0.55, y),
                Vec2::new(0.59, y),
                Vec2::new(0.45, y + 0.15),
                Vec2::new(0.41, y + 0.15),
            ]),
        ],
        _ => return,
    };
    // kurzer Steg vom Koerper zum Topzeichen
    cv.paint(|p| Shape::Rect(Vec2::new(0.49, y - 0.03), Vec2::new(0.51, y)).contains(p).then_some(BLACK));
    for s in &shapes {
        paint_shape(cv, s, &[colour], false, 0.018);
    }
}

pub fn symbol_key(d: &Data, kind: SymbolKind) -> String {
    format!("{:?}|{}|{}|{}|{}|{}", kind as u8, d.kind, d.shape, d.colours.join(";"), d.pattern, d.topmark)
}

pub fn symbol_image(d: &Data, kind: SymbolKind) -> Image {
    let mut cv = Canvas::new();
    let mut colours: Vec<Vec3> = d.colours.iter().map(|c| colour_rgb(c)).collect();
    if colours.is_empty() {
        colours = match d.category.as_str() {
            "port" => vec![colour_rgb("red")],
            "starboard" => vec![colour_rgb("green")],
            _ => vec![colour_rgb("black")],
        };
    }
    let vertical = d.pattern == "vertical";
    match kind {
        SymbolKind::Buoy => {
            let body = match d.shape.as_str() {
                "can" | "cylinder" => Shape::Rect(Vec2::new(0.38, 0.14), Vec2::new(0.62, 0.46)),
                "conical" => Shape::Poly(vec![Vec2::new(0.36, 0.14), Vec2::new(0.64, 0.14), Vec2::new(0.5, 0.5)]),
                "spherical" => Shape::Circle(Vec2::new(0.5, 0.3), 0.15),
                "spar" => Shape::Rect(Vec2::new(0.46, 0.14), Vec2::new(0.54, 0.6)),
                "barrel" => Shape::Ellipse(Vec2::new(0.5, 0.27), Vec2::new(0.17, 0.12)),
                _ => Shape::Poly(vec![
                    Vec2::new(0.38, 0.14),
                    Vec2::new(0.62, 0.14),
                    Vec2::new(0.56, 0.56),
                    Vec2::new(0.44, 0.56),
                ]),
            };
            let top = body.bbox().1.y;
            paint_shape(&mut cv, &body, &colours, vertical, 0.025);
            ring(&mut cv, Vec2::new(0.5, 0.1), 0.04, 0.014);
            topmark(&mut cv, &d.topmark, top + 0.04, topmark_colour(d, &colours));
        }
        SymbolKind::Beacon => {
            let stake = Shape::Rect(Vec2::new(0.465, 0.1), Vec2::new(0.535, 0.56));
            paint_shape(&mut cv, &stake, &colours, vertical, 0.015);
            ring(&mut cv, Vec2::new(0.5, 0.1), 0.035, 0.014);
            topmark(&mut cv, &d.topmark, 0.6, topmark_colour(d, &colours));
        }
        SymbolKind::Lighthouse => {
            let s = star(Vec2::splat(0.5), 0.34, 0.14);
            paint_shape(&mut cv, &s, &[MAGENTA], false, 0.02);
            ring(&mut cv, Vec2::splat(0.5), 0.07, 0.02);
        }
        SymbolKind::Light => {
            cv.paint(|p| (p.distance(Vec2::splat(0.5)) < 0.11).then_some(BLACK));
        }
        SymbolKind::Pile => {
            cv.paint(|p| (p.distance(Vec2::splat(0.5)) < 0.32).then_some(BLACK));
        }
    }
    cv.image()
}

/// Lichtschein ("Flare") eines Leuchtfeuers, Spitze im Bildmittelpunkt.
pub fn flare_image(light_colour: &str) -> Image {
    let c = match light_colour.split(';').next().unwrap_or("") {
        "red" => Vec3::new(0.88, 0.1, 0.1),
        "green" => Vec3::new(0.1, 0.68, 0.22),
        "white" | "yellow" => Vec3::new(0.98, 0.74, 0.08),
        _ => MAGENTA,
    };
    let mut cv = Canvas::new();
    let drop = |p: Vec2| {
        Shape::Circle(Vec2::new(0.70, 0.70), 0.15).contains(p)
            || Shape::Poly(vec![Vec2::new(0.5, 0.5), Vec2::new(0.58, 0.83), Vec2::new(0.83, 0.58)]).contains(p)
    };
    cv.paint(|p| drop(p).then_some(rgba(c)));
    // feiner dunkler Rand
    cv.paint(|p| {
        let edge = drop(p) && [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y].iter().any(|d| !drop(p + *d * 0.015));
        edge.then_some([0.2, 0.1, 0.1, 0.8])
    });
    cv.image()
}

fn near_segment(p: Vec2, a: Vec2, b: Vec2, w: f32) -> bool {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t) < w
}

/// Gepunkteter Kreis (Gefahrenlinie nach INT 1 K1)
fn dotted_ring(cv: &mut Canvas, c: Vec2, r: f32, dots: u32, dot_r: f32) {
    let centres: Vec<Vec2> = (0..dots)
        .map(|i| {
            let a = i as f32 / dots as f32 * std::f32::consts::TAU;
            c + Vec2::new(a.cos(), a.sin()) * r
        })
        .collect();
    cv.paint(|p| centres.iter().any(|q| p.distance(*q) < dot_r).then_some(BLACK));
}

/// Gefahrenstellen nach INT 1: Stein (K13), Wrack (K28/K29), Hindernis (K40).
pub fn hazard_image(kind: &str, category: &str) -> Image {
    let mut cv = Canvas::new();
    let c = Vec2::splat(0.5);
    match kind {
        "rock" => {
            // Kreuz mit vier Punkten: Unterwasserstein, gefaehrlich
            cv.paint(|p| {
                (near_segment(p, Vec2::new(0.22, 0.5), Vec2::new(0.78, 0.5), 0.035)
                    || near_segment(p, Vec2::new(0.5, 0.22), Vec2::new(0.5, 0.78), 0.035))
                .then_some(BLACK)
            });
            for q in [Vec2::new(0.35, 0.35), Vec2::new(0.65, 0.35), Vec2::new(0.35, 0.65), Vec2::new(0.65, 0.65)] {
                cv.paint(|p| (p.distance(q) < 0.045).then_some(BLACK));
            }
        }
        "wreck" => {
            let dangerous = category.contains("dangerous") || category.contains("mast");
            // Rumpflinie mit drei Masten
            cv.paint(|p| {
                let hull = near_segment(p, Vec2::new(0.18, 0.5), Vec2::new(0.82, 0.5), 0.03);
                let masts = [0.35, 0.5, 0.65]
                    .iter()
                    .any(|&x| near_segment(p, Vec2::new(x, 0.38), Vec2::new(x, 0.62), 0.025));
                (hull || masts).then_some(BLACK)
            });
            if dangerous {
                // gefaehrliches Wrack: blaue Flachwasser-Flaeche + gepunkteter Rand
                cv.paint(|p| (p.distance(c) < 0.42).then_some([0.55, 0.75, 0.95, 0.55]));
                dotted_ring(&mut cv, c, 0.42, 16, 0.03);
            }
        }
        _ => {
            // Hindernis: gepunkteter Kreis, innen hellblau
            cv.paint(|p| (p.distance(c) < 0.36).then_some([0.55, 0.75, 0.95, 0.5]));
            dotted_ring(&mut cv, c, 0.36, 14, 0.03);
        }
    }
    cv.image()
}

/// Ortspunkt fuer Staedte (schwarzer Ring mit weisser Fuellung).
pub fn dot_image() -> Image {
    let mut cv = Canvas::new();
    cv.paint(|p| (p.distance(Vec2::splat(0.5)) < 0.42).then_some(BLACK));
    cv.paint(|p| (p.distance(Vec2::splat(0.5)) < 0.22).then_some([1.0, 1.0, 1.0, 1.0]));
    cv.image()
}

/// Gefuellter Punkt mit dunklem Rand; die Fuellung (weiss) wird per Sprite-Farbe eingefaerbt.
pub fn fill_dot_image() -> Image {
    let mut cv = Canvas::new();
    cv.paint(|p| (p.distance(Vec2::splat(0.5)) < 0.46).then_some([0.15, 0.15, 0.15, 1.0]));
    cv.paint(|p| (p.distance(Vec2::splat(0.5)) < 0.34).then_some([1.0, 1.0, 1.0, 1.0]));
    cv.image()
}

/// Eigenes Schiff: Umriss mit Bug nach oben.
pub fn ship_image() -> Image {
    let hull = Shape::Poly(vec![
        Vec2::new(0.5, 0.97),
        Vec2::new(0.66, 0.66),
        Vec2::new(0.64, 0.06),
        Vec2::new(0.36, 0.06),
        Vec2::new(0.34, 0.66),
    ]);
    let mut cv = Canvas::new();
    cv.paint(|p| hull.contains(p).then_some([1.0, 1.0, 1.0, 0.55]));
    cv.paint(|p| hull.on_edge(p, 0.035).then_some(BLACK));
    cv.paint(|p| (p.distance(Vec2::new(0.5, 0.45)) < 0.05).then_some(BLACK));
    cv.image()
}
