//! Fassaden-, Dach- und Hallentexturen fuer die OSM-Gebaeude (prozedural, keine fremden Bilder).
//!
//! Fassadenkachel = 12 m breit x 6 m hoch: 4 Fensterachsen a 3 m, 2 Geschosse a 3 m.
//! UV: u = Meter / 12, v = Meter unter der Traufe / 6 (v = 0 an der Traufe).
//! Zwei Wandarten: Klinker (norddeutsch, Fugen, Grenadierschicht ueber dem Fenster, Rollschicht als
//! Fensterbank) und Putz (Rauputz, Faschen um die Fenster). Gemeinsame Fenster: Laibung mit Schatten,
//! Rahmen, Sprosse, Glas mit Gardinen/Innenraum, Glas glatt (spiegelt den Himmel, envmap.rs).

use bevy::prelude::*;

use crate::textures::{color_image_wh, fbm, hash2, linear_image_wh, normal_image_wh, TexSet};

pub const FACADE_W: f32 = 12.0;
pub const FACADE_H: f32 = 6.0;
/// Pixel je Meter der Fassadentextur (Ziegelschicht 6,25 cm -> ~8 px)
const PPM: u32 = 128;

/// Lage im Fensterraster (Meter innerhalb der 3x3-m-Zelle) und Zellnummer.
fn cell(u: f32, v: f32) -> (f32, f32, i32, i32) {
    let x = u * FACADE_W;
    let y = v * FACADE_H;
    let (cx, cy) = ((x / 3.0).floor(), (y / 3.0).floor());
    (x - cx * 3.0, y - cy * 3.0, cx as i32, cy as i32)
}

/// Fensteroeffnung in der Zelle: x 0,85..2,15 m, y (von oben) 0,6..2,1 m
const WX0: f32 = 0.85;
const WX1: f32 = 2.15;
const WY0: f32 = 0.6;
const WY1: f32 = 2.1;
/// Laibungstiefe sichtbar als Schattenband (m)
const REVEAL: f32 = 0.1;
const FRAME: f32 = 0.07;

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Wall,
    Reveal,
    Frame,
    Glass,
    Sill,
    Lintel,
}

fn part(fx: f32, fy: f32, brick: bool) -> Part {
    let inside = (WX0..WX1).contains(&fx) && (WY0..WY1).contains(&fy);
    if inside {
        let (ix, iy) = (fx - WX0, fy - WY0);
        let (w, h) = (WX1 - WX0, WY1 - WY0);
        // Laibung: oben und links im Schatten sichtbar (Sonne von oben), rechts/unten schmal
        if iy < REVEAL || ix < REVEAL * 0.7 || ix > w - REVEAL * 0.4 || iy > h - REVEAL * 0.3 {
            return Part::Reveal;
        }
        let (gx, gy) = (ix - REVEAL * 0.7, iy - REVEAL);
        let (gw, gh) = (w - REVEAL * 1.1, h - REVEAL * 1.3);
        // Rahmen aussen + Mittelpfosten + Kaempfer (Oberlicht)
        if gx < FRAME || gx > gw - FRAME || gy < FRAME || gy > gh - FRAME || (gx - gw * 0.5).abs() < FRAME * 0.5 || (gy - gh * 0.3).abs() < FRAME * 0.45 {
            return Part::Frame;
        }
        return Part::Glass;
    }
    // Fensterbank (ragt seitlich etwas ueber)
    if fy >= WY1 && fy < WY1 + if brick { 0.12 } else { 0.06 } && fx > WX0 - 0.06 && fx < WX1 + 0.06 {
        return Part::Sill;
    }
    // Sturz: Klinker Grenadierschicht, Putz Fasche (Rahmenband) rundum
    if brick {
        if fy >= WY0 - 0.24 && fy < WY0 && fx > WX0 - 0.05 && fx < WX1 + 0.05 {
            return Part::Lintel;
        }
    } else {
        let band = 0.12;
        if fx > WX0 - band && fx < WX1 + band && fy > WY0 - band && fy < WY1 + 0.02 {
            return Part::Lintel;
        }
    }
    Part::Wall
}

/// Glas: dunkler Innenraum, je Fenster andere Gardine/Helligkeit, oben heller Himmelsreflex.
fn glass(fx: f32, fy: f32, cx: i32, cy: i32) -> [f32; 3] {
    let id = hash2(cx, cy, 401);
    let gy = (fy - WY0) / (WY1 - WY0);
    let gx = (fx - WX0) / (WX1 - WX0);
    let mut c = [0.035 + id * 0.03, 0.04 + id * 0.03, 0.05 + id * 0.035];
    // Gardinen: Seitenschals oder Store mit Falten
    let kind = (id * 5.0) as i32;
    let fold = ((gx * 60.0).sin() * 0.5 + 0.5) * 0.15;
    let curtain = match kind {
        0 => gx < 0.22 || gx > 0.78,
        1 => gy > 0.35,
        2 => gy < 0.55,
        _ => false,
    };
    if curtain {
        let tone = 0.32 + hash2(cx, cy, 402) * 0.3;
        c = [tone * (0.85 + fold), tone * (0.82 + fold), tone * (0.75 + fold)];
    }
    // Reflex des Himmels oben (wird von der Umgebungskarte noch verstaerkt)
    let refl = (1.0 - gy * 1.6).max(0.0) * 0.12;
    [c[0] + refl * 0.8, c[1] + refl * 0.9, c[2] + refl]
}

/// Klinker-Verband (Laeufer, halb versetzt): (Fuge?, Stein-ID, Lage im Stein)
fn brick_at(x: f32, y: f32) -> (bool, i32, i32) {
    let course = 0.0625; // 52 mm Stein + 10 mm Fuge
    let len = 0.25; // 240 mm Stein + 10 mm Fuge
    let r = (y / course).floor();
    let off = if r as i32 % 2 == 0 { 0.0 } else { len * 0.5 };
    let c = ((x + off) / len).floor();
    let (fx, fy) = ((x + off) / len - c, y / course - r);
    let joint = fy < 0.16 || fx < 0.04;
    (joint, c as i32, r as i32)
}

pub struct FacadeSet {
    pub brick: TexSet,
    pub plaster: TexSet,
    /// Nachtlicht-Maske (gemeinsam), Rauheit/Metall (gemeinsam)
    pub glow: Handle<Image>,
    pub mr: Handle<Image>,
}

fn lit(cx: i32, cy: i32) -> bool {
    hash2(cx, cy, 77) < 0.4
}

pub fn facades(images: &mut Assets<Image>) -> FacadeSet {
    let started = std::time::Instant::now();
    let (w, h) = ((FACADE_W * PPM as f32) as u32, (FACADE_H * PPM as f32) as u32);
    // --- Klinker ---
    let brick_color = color_image_wh(w, h, |u, v| {
        let (fx, fy, cx, cy) = cell(u, v);
        let (x, y) = (u * FACADE_W, v * FACADE_H);
        match part(fx, fy, true) {
            Part::Glass => glass(fx, fy, cx, cy),
            Part::Frame => [0.92, 0.92, 0.9],
            Part::Reveal => {
                // Laibung im Klinker (Stein quer): dunkler
                let (j, _, _) = brick_at(y, x);
                if j { [0.35, 0.34, 0.32] } else { [0.3, 0.14, 0.1] }
            }
            Part::Sill | Part::Lintel => {
                // Rollschicht/Grenadier: hochkant gestellte Steine (schmal)
                let k = ((x / 0.0625).floor()) as i32;
                let joint = (x / 0.0625).fract() < 0.16;
                let t = hash2(k, cy, 33);
                if joint { [0.62, 0.6, 0.56] } else { [0.4 + t * 0.12, 0.17 + t * 0.06, 0.12 + t * 0.04] }
            }
            Part::Wall => {
                let (joint, bc, br) = brick_at(x, y);
                if joint {
                    let n = 0.6 + fbm(u, v, 64, 2, 7) * 0.1;
                    [n, n * 0.98, n * 0.93]
                } else {
                    // Klinker: rotbraun bis dunkel (Kohlebrand), einzelne glasierte/dunkle Steine
                    let t = hash2(bc, br, 31);
                    let dark = if hash2(bc, br, 32) > 0.9 { 0.6 } else { 1.0 };
                    let n = 0.92 + fbm(u * 3.0, v * 3.0, 48, 2, 8) * 0.16;
                    [(0.46 + t * 0.14) * dark * n, (0.2 + t * 0.07) * dark * n, (0.13 + t * 0.05) * dark * n]
                }
            }
        }
    });
    let brick_normal = normal_image_wh(w, h, 0.9, |u, v| {
        let (fx, fy, _, _) = cell(u, v);
        let (x, y) = (u * FACADE_W, v * FACADE_H);
        match part(fx, fy, true) {
            Part::Glass => -6.0,
            Part::Frame => -4.5,
            Part::Reveal => -3.0,
            Part::Sill => 1.0,
            Part::Lintel | Part::Wall => {
                let (joint, bc, br) = brick_at(x, y);
                if joint { -1.0 } else { 0.4 + hash2(bc, br, 34) * 0.4 }
            }
        }
    });
    // --- Putz ---
    let plaster_color = color_image_wh(w, h, |u, v| {
        let (fx, fy, cx, cy) = cell(u, v);
        let grain = hash2((u * w as f32) as i32, (v * h as f32) as i32, 51) * 0.05;
        let cloud = (fbm(u, v, 12, 4, 52) - 0.5) * 0.08;
        // Schmutzfahnen unter den Fensterbaenken
        let below_sill = fy > WY1 && fx > WX0 && fx < WX1;
        let streak = if below_sill { (1.0 - (fy - WY1) / 0.9).max(0.0) * 0.1 * fbm(u * 8.0, 0.0, 16, 2, 53) } else { 0.0 };
        match part(fx, fy, false) {
            Part::Glass => glass(fx, fy, cx, cy),
            Part::Frame => [0.93, 0.93, 0.91],
            Part::Reveal => [0.55, 0.54, 0.52],
            Part::Sill => [0.72, 0.72, 0.7],
            Part::Lintel => {
                let g = 0.97 + grain - streak;
                [g, g, g]
            }
            Part::Wall => {
                let g = 0.92 + grain + cloud - streak;
                [g, g, g * 0.99]
            }
        }
    });
    let plaster_normal = normal_image_wh(w, h, 0.7, |u, v| {
        let (fx, fy, _, _) = cell(u, v);
        let rough = hash2((u * w as f32) as i32, (v * h as f32) as i32, 54) * 0.5 + fbm(u, v, 96, 2, 55) * 0.6;
        match part(fx, fy, false) {
            Part::Glass => -6.0,
            Part::Frame => -4.5,
            Part::Reveal => -3.0,
            Part::Sill => 1.2,
            Part::Lintel => 0.6 + rough * 0.3,
            Part::Wall => rough,
        }
    });
    // --- gemeinsam: Nachtlicht und Rauheit (gr. Aufloesung reicht) ---
    let (gw, gh) = (w / 4, h / 4);
    let glow = color_image_wh(gw, gh, |u, v| {
        let (fx, fy, cx, cy) = cell(u, v);
        if part(fx, fy, false) == Part::Glass && lit(cx, cy) {
            let t = hash2(cx, cy, 78);
            [1.0, 0.72 + 0.18 * t, 0.42 + 0.25 * t]
        } else {
            [0.0, 0.0, 0.0]
        }
    });
    // R = (unbenutzt), G = Rauheit, B = Metall
    let mr = linear_image_wh(gw, gh, |u, v| {
        let (fx, fy, _, _) = cell(u, v);
        match part(fx, fy, false) {
            Part::Glass => [1.0, 0.22, 0.0],
            Part::Frame => [1.0, 0.45, 0.0],
            Part::Sill => [1.0, 0.6, 0.0],
            _ => [1.0, 0.9, 0.0],
        }
    });
    let set = FacadeSet {
        brick: TexSet { color: images.add(brick_color), normal: images.add(brick_normal), meters: 1.0 },
        plaster: TexSet { color: images.add(plaster_color), normal: images.add(plaster_normal), meters: 1.0 },
        glow: images.add(glow),
        mr: images.add(mr),
    };
    println!("Fassadentexturen in {:.2} s", started.elapsed().as_secs_f32());
    set
}

/// Dachziegel (Hohlpfanne), Kachel 2 x 2 m: u entlang First, v die Dachschraege hinab.
/// Graustufen mit Farbunterschieden je Ziegel; die Dachfarbe kommt als Vertex-Farbe dazu.
pub fn roof_tiles(images: &mut Assets<Image>) -> TexSet {
    const N: u32 = 512;
    let tile = |u: f32, v: f32| {
        let rows = 6.0; // Lattung 33 cm
        let cols = 9.0; // Deckbreite 22 cm
        let r = (v * rows).floor();
        let off = if r as i32 % 2 == 0 { 0.0 } else { 0.0 }; // Pfannen fluchten in der Reihe
        let c = (u * cols + off).floor();
        let (fu, fv) = ((u * cols + off).fract(), (v * rows).fract());
        (fu, fv, c as i32, r as i32)
    };
    let color = color_image_wh(N, N, |u, v| {
        let (fu, fv, c, r) = tile(u, v);
        let t = hash2(c, r, 61);
        let wave = (fu * std::f32::consts::TAU).cos() * 0.5 + 0.5; // Mulde dunkler
        let mut g = 0.78 + t * 0.2 - wave * 0.12;
        // Unterkante der Reihe darueber wirft Schatten
        if fv < 0.12 {
            g *= 0.55 + fv / 0.12 * 0.45;
        }
        // Moos/Flechten, Schmutz in den Mulden
        let moss = (fbm(u, v, 6, 4, 62) - 0.62).max(0.0) * 2.5 * wave;
        let base = [g, g, g];
        [base[0] * (1.0 - moss * 0.5), base[1] * (1.0 - moss * 0.2), base[2] * (1.0 - moss * 0.6)]
    });
    let normal = normal_image_wh(N, N, 2.0, |u, v| {
        let (fu, fv, c, r) = tile(u, v);
        let wave = (fu * std::f32::consts::TAU).cos() * 2.0;
        let step = fv * 2.5; // jede Reihe steigt zur Unterkante an (Ueberlappung)
        wave + step + hash2(c, r, 63) * 0.5
    });
    TexSet { color: images.add(color), normal: images.add(normal), meters: 2.0 }
}

/// Flachdach: Bitumenbahn mit Naehten und Kiesflecken, Kachel 8 m.
pub fn flat_roof(images: &mut Assets<Image>) -> TexSet {
    const N: u32 = 512;
    let color = color_image_wh(N, N, |u, v| {
        let seam = (u * 8.0).fract() < 0.012; // Bahnen 1 m breit
        let gravel = hash2((u * N as f32) as i32, (v * N as f32) as i32, 71);
        let patch = fbm(u, v, 5, 4, 72);
        let mut g = 0.55 + (patch - 0.5) * 0.25 + gravel * 0.12;
        if seam {
            g *= 0.7;
        }
        let wet = (fbm(u, v, 3, 3, 73) - 0.6).max(0.0) * 1.5;
        g *= 1.0 - wet * 0.35;
        [g, g, g * 0.97]
    });
    let normal = normal_image_wh(N, N, 1.0, |u, v| {
        let seam = (u * 8.0).fract() < 0.012;
        hash2((u * N as f32) as i32, (v * N as f32) as i32, 74) * 1.2 + if seam { 1.5 } else { 0.0 }
    });
    TexSet { color: images.add(color), normal: images.add(normal), meters: 8.0 }
}

/// Hallenwand: Trapezblech (Rippen alle 25 cm), Kachel 4 m, leichter Schmutz nach unten.
pub fn cladding(images: &mut Assets<Image>) -> TexSet {
    const N: u32 = 512;
    let rib = |u: f32| {
        let f = (u * 16.0).fract();
        // Trapez: Obergurt 0..0.3, Steg, Untergurt 0.5..0.8, Steg
        if f < 0.3 {
            1.0
        } else if f < 0.5 {
            1.0 - (f - 0.3) / 0.2
        } else if f < 0.8 {
            0.0
        } else {
            (f - 0.8) / 0.2
        }
    };
    let color = color_image_wh(N, N, |u, v| {
        let r = rib(u);
        let dirt = v * 0.12 * fbm(u * 4.0, v, 8, 3, 81);
        let g = 0.85 + r * 0.06 - dirt + (fbm(u, v, 6, 3, 82) - 0.5) * 0.06;
        [g, g, g]
    });
    let normal = normal_image_wh(N, N, 6.0, |u, _v| rib(u));
    TexSet { color: images.add(color), normal: images.add(normal), meters: 4.0 }
}
