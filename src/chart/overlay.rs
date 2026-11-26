//! Dynamische Elemente der Seekarte: eigenes Schiff, Vorausrichtung,
//! Kursvektor ueber Grund (6 Minuten, mit Minutenstrichen), gefahrene Spur,
//! Gradnetz mit Beschriftung, Infobox, Massstabsleiste.

use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::features::{spawn_line_layer, Assets2d};
use super::lines::LineLayer;
use super::{layer, to_chart, ChartView, OwnRotation, ScreenSized, DETAIL_LIMIT};
use crate::boat::Boat;
use crate::coast::Coast;
use crate::geo;

const Z_TRACK: f32 = 30.0;
const Z_GRID: f32 = 8.0;
const Z_SHIP: f32 = 40.0;
const VECTOR_MINUTES: f32 = 6.0;
const TRACK_INTERVAL: f32 = 2.0;
const TRACK_MAX: usize = 3000;
const GRID_POOL: usize = 24;
const COG_COLOUR: Color = Color::srgb(0.85, 0.35, 0.0);

#[derive(Component)]
pub struct ShipMarker;
#[derive(Component)]
pub struct CogVector;
#[derive(Component)]
pub struct CogTick(u32);
#[derive(Component)]
pub struct TrackLine;
#[derive(Component)]
pub struct GridLine(usize);
#[derive(Component)]
pub struct GridLabel(usize);
#[derive(Component)]
pub struct InfoText;
#[derive(Component)]
pub struct ScaleBar;
#[derive(Component)]
pub struct ScaleText;
#[derive(Component)]
pub struct ModeText;

#[derive(Resource, Default)]
pub struct TrackHistory {
    points: Vec<Vec2>,
    timer: f32,
}

pub fn spawn_overlay(commands: &mut Commands, a: &mut Assets2d, chart_cam: Entity) {
    // Eigenes Schiff + Vorausrichtung (Heading-Linie)
    commands
        .spawn((
            Sprite {
                image: a.images.add(super::symbols::ship_image()),
                custom_size: Some(Vec2::splat(30.0)),
                ..default()
            },
            Transform::from_xyz(0.0, 0.0, Z_SHIP),
            layer(),
            ScreenSized,
            OwnRotation,
            ShipMarker,
        ))
        .with_child((
            Sprite {
                color: Color::srgb(0.05, 0.05, 0.05),
                custom_size: Some(Vec2::new(1.5, 4000.0)),
                anchor: Anchor::BottomCenter,
                ..default()
            },
            Transform::from_xyz(0.0, 0.0, -0.1),
            layer(),
        ));

    // Kursvektor ueber Grund mit Minutenstrichen
    commands
        .spawn((
            Sprite {
                color: COG_COLOUR,
                custom_size: Some(Vec2::new(3.0, 1.0)),
                anchor: Anchor::BottomCenter,
                ..default()
            },
            Transform::from_xyz(0.0, 0.0, Z_SHIP - 1.0),
            layer(),
            ScreenSized,
            OwnRotation,
            CogVector,
        ))
        .with_children(|v| {
            for i in 1..=VECTOR_MINUTES as u32 {
                v.spawn((
                    Sprite {
                        color: COG_COLOUR,
                        custom_size: Some(Vec2::new(if i == VECTOR_MINUTES as u32 { 14.0 } else { 9.0 }, 2.0)),
                        ..default()
                    },
                    Transform::default(),
                    layer(),
                    CogTick(i),
                ));
            }
        });

    // Gefahrene Spur
    let track = spawn_line_layer(commands, a, Vec::new(), 1.6, Some((6.0, 4.0)), Color::srgb(0.85, 0.45, 0.05), Z_TRACK);
    commands.entity(track).insert(TrackLine);

    // Gradnetz (Pool aus Linien + Beschriftungen, wird jedes Bild neu verteilt)
    for i in 0..GRID_POOL {
        commands.spawn((
            Sprite {
                color: Color::srgba(0.35, 0.35, 0.4, 0.55),
                custom_size: Some(Vec2::ONE),
                ..default()
            },
            Transform::from_xyz(0.0, 0.0, Z_GRID),
            Visibility::Hidden,
            layer(),
            GridLine(i),
        ));
        commands.spawn((
            Text2d::new(""),
            TextFont {
                font_size: 11.0,
                ..default()
            },
            TextColor(Color::srgb(0.25, 0.25, 0.3)),
            Anchor::BottomLeft,
            Transform::from_xyz(0.0, 0.0, Z_GRID + 0.5),
            Visibility::Hidden,
            layer(),
            ScreenSized,
            GridLabel(i),
        ));
    }

    // UI im Kartenbild (wird mit in die Textur gerendert)
    let panel = BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.85));
    let font = |s: f32| TextFont {
        font_size: s,
        ..default()
    };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            UiTargetCamera(chart_cam),
        ))
        .with_children(|root| {
            // Infobox oben links
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(10.0),
                    left: Val::Px(10.0),
                    padding: UiRect::all(Val::Px(8.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                panel,
                BorderColor(Color::srgb(0.3, 0.3, 0.3)),
            ))
            .with_child((Text::new(""), font(17.0), TextColor(Color::srgb(0.05, 0.05, 0.1)), InfoText));

            // Modus oben rechts
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(10.0),
                    right: Val::Px(10.0),
                    padding: UiRect::all(Val::Px(6.0)),
                    ..default()
                },
                panel,
            ))
            .with_child((Text::new(""), font(14.0), TextColor(Color::srgb(0.1, 0.1, 0.15)), ModeText));

            // Massstabsleiste unten links
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(12.0),
                    left: Val::Px(12.0),
                    padding: UiRect::all(Val::Px(6.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0),
                    ..default()
                },
                panel,
            ))
            .with_children(|s| {
                s.spawn((Text::new(""), font(14.0), TextColor(Color::srgb(0.05, 0.05, 0.1)), ScaleText));
                s.spawn((
                    Node {
                        width: Val::Px(100.0),
                        height: Val::Px(7.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.1, 0.1, 0.1)),
                    BorderColor(Color::BLACK),
                    ScaleBar,
                ));
            });

            // Hinweis + Quellen unten rechts
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(8.0),
                    right: Val::Px(10.0),
                    padding: UiRect::all(Val::Px(4.0)),
                    ..default()
                },
                panel,
            ))
            .with_child((
                Text::new("NICHT ZUR NAVIGATION  |  (c) OpenStreetMap / OpenSeaMap (ODbL), EMODnet Bathymetry (CC BY 4.0)"),
                font(11.0),
                TextColor(Color::srgb(0.3, 0.1, 0.1)),
            ));
        });
}

fn compass(east: f32, north: f32) -> f32 {
    let d = east.atan2(north).to_degrees();
    if d < 0.0 {
        d + 360.0
    } else {
        d
    }
}

#[allow(clippy::type_complexity)]
pub fn update_ship(
    time: Res<Time>,
    view: Res<ChartView>,
    boat: Query<(&Transform, &Boat), (Without<ShipMarker>, Without<CogVector>, Without<CogTick>)>,
    mut ship: Query<&mut Transform, (With<ShipMarker>, Without<CogVector>, Without<CogTick>)>,
    mut vector: Query<(&mut Transform, &mut Sprite), (With<CogVector>, Without<ShipMarker>, Without<CogTick>)>,
    mut ticks: Query<(&mut Transform, &CogTick), (Without<CogVector>, Without<ShipMarker>)>,
    mut track: ResMut<TrackHistory>,
    mut track_line: Query<&mut LineLayer, With<TrackLine>>,
) {
    let Ok((tf, b)) = boat.single() else {
        return;
    };
    let pos = to_chart(tf.translation.x, tf.translation.z);
    let f = tf.forward();
    let heading = compass(f.x, -f.z);

    if let Ok(mut s) = ship.single_mut() {
        s.translation = pos.extend(Z_SHIP);
        s.rotation = Quat::from_rotation_z(-heading.to_radians());
    }

    // Vektor: Laenge = Weg in 6 Minuten, in Pixeln (Elternobjekt ist pixelskaliert)
    let v = Vec2::new(b.velocity.x, -b.velocity.z);
    let sog = v.length();
    let len_px = (sog * VECTOR_MINUTES * 60.0 / view.scale).max(0.0);
    if let Ok((mut vt, mut sprite)) = vector.single_mut() {
        vt.translation = pos.extend(Z_SHIP - 1.0);
        vt.rotation = Quat::from_rotation_z(-compass(v.x, v.y).to_radians());
        sprite.custom_size = Some(Vec2::new(3.0, len_px.max(0.01)));
    }
    for (mut t, tick) in &mut ticks {
        t.translation = Vec3::new(0.0, len_px * tick.0 as f32 / VECTOR_MINUTES, 0.1);
        t.scale = if sog > 0.3 { Vec3::ONE } else { Vec3::ZERO };
    }

    // Spur alle 2 s erweitern
    track.timer += time.delta_secs();
    if track.timer >= TRACK_INTERVAL {
        track.timer = 0.0;
        let moved = track.points.last().is_none_or(|p| p.distance(pos) > 3.0);
        if moved {
            track.points.push(pos);
            if track.points.len() > TRACK_MAX {
                track.points.remove(0);
            }
            if let Ok(mut line) = track_line.single_mut() {
                line.polylines = vec![track.points.clone()];
                line.dirty = true;
            }
        }
    }
}

pub fn clear_track_on_reset(keys: Res<ButtonInput<KeyCode>>, mut track: ResMut<TrackHistory>, mut line: Query<&mut LineLayer, With<TrackLine>>) {
    if keys.just_pressed(KeyCode::KeyR) {
        track.points.clear();
        if let Ok(mut l) = line.single_mut() {
            l.polylines.clear();
            l.dirty = true;
        }
    }
}

/// Gradnetz: Abstand passend zum Massstab, Beschriftung am linken/unteren Rand.
#[allow(clippy::type_complexity)]
pub fn update_grid(
    view: Res<ChartView>,
    mut lines: Query<(&mut Transform, &mut Sprite, &mut Visibility, &GridLine), Without<GridLabel>>,
    mut labels: Query<(&mut Transform, &mut Text2d, &mut Visibility, &GridLabel), Without<GridLine>>,
) {
    let rotated = view.rotation.abs() > 1e-3;
    // gedrehte Karte: Bereich gross genug fuer jede Drehung (Kreis um die Bildmitte)
    let half = if rotated {
        Vec2::splat((view.size * 0.5 * view.scale).length())
    } else {
        view.size * 0.5 * view.scale
    };
    let (min, max) = (view.center - half, view.center + half);
    let (lat_lo, lon_lo) = geo::local_to_latlon(min.x, -min.y);
    let (lat_hi, lon_hi) = geo::local_to_latlon(max.x, -max.y);

    // Abstand in Bogenminuten: ca. 3-7 Linien im Bild
    const STEPS: [f64; 14] = [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1200.0];
    let span_min = (lat_hi - lat_lo) * 60.0;
    let step = STEPS.iter().copied().find(|s| span_min / s <= 6.0).unwrap_or(1200.0);
    let step_deg = step / 60.0;

    let mut items: Vec<(bool, f32, String)> = Vec::new(); // (waagerecht?, Position, Text)
    let mut lat = (lat_lo / step_deg).ceil() * step_deg;
    while lat <= lat_hi && items.len() < GRID_POOL / 2 {
        let (_, z) = geo::latlon_to_local(lat, geo::origin().1);
        items.push((true, -z, fmt_angle(lat, 'N', 'S', 2)));
        lat += step_deg;
    }
    let mut lon = (lon_lo / step_deg).ceil() * step_deg;
    while lon <= lon_hi && items.len() < GRID_POOL {
        let (x, _) = geo::latlon_to_local(geo::origin().0, lon);
        items.push((false, x, fmt_angle(lon, 'E', 'W', 3)));
        lon += step_deg;
    }

    let px = view.scale;
    for (mut t, mut sprite, mut vis, GridLine(i)) in &mut lines {
        if let Some((horizontal, p, _)) = items.get(*i) {
            if *horizontal {
                t.translation = Vec3::new(view.center.x, *p, t.translation.z);
                sprite.custom_size = Some(Vec2::new(half.x * 2.0, 0.8 * px));
            } else {
                t.translation = Vec3::new(*p, view.center.y, t.translation.z);
                sprite.custom_size = Some(Vec2::new(0.8 * px, half.y * 2.0));
            }
            vis.set_if_neq(Visibility::Inherited);
        } else {
            vis.set_if_neq(Visibility::Hidden);
        }
    }
    for (mut t, mut text, mut vis, GridLabel(i)) in &mut labels {
        // Randbeschriftung passt nur bei Norden oben
        if let Some((horizontal, p, s)) = items.get(*i).filter(|_| !rotated) {
            t.translation = if *horizontal {
                Vec3::new(min.x + 6.0 * px, *p + 2.0 * px, t.translation.z)
            } else {
                Vec3::new(*p + 3.0 * px, min.y + 60.0 * px, t.translation.z)
            };
            if text.0 != *s {
                text.0 = s.clone();
            }
            vis.set_if_neq(Visibility::Inherited);
        } else {
            vis.set_if_neq(Visibility::Hidden);
        }
    }
}

fn fmt_angle(v: f64, pos: char, neg: char, w: usize) -> String {
    let hemi = if v >= 0.0 { pos } else { neg };
    let v = v.abs();
    let deg = v.floor();
    let min = (v - deg) * 60.0;
    format!("{:0w$} {:04.1}'{}", deg as u32, min, hemi, w = w)
}

#[allow(clippy::type_complexity)]
pub fn update_info(
    view: Res<ChartView>,
    coast: Res<Coast>,
    boat: Query<(&Transform, &Boat)>,
    mut info: Query<&mut Text, (With<InfoText>, Without<ScaleText>, Without<ModeText>)>,
    mut scale_text: Query<&mut Text, (With<ScaleText>, Without<InfoText>, Without<ModeText>)>,
    mut mode_text: Query<&mut Text, (With<ModeText>, Without<InfoText>, Without<ScaleText>)>,
    mut bar: Query<&mut Node, With<ScaleBar>>,
) {
    let Ok((tf, b)) = boat.single() else {
        return;
    };
    let f = tf.forward();
    let heading = compass(f.x, -f.z);
    let v = Vec2::new(b.velocity.x, -b.velocity.z);
    let sog = v.length() * 1.943_844;
    let cog = if v.length() > 0.3 { compass(v.x, v.y) } else { heading };
    let (lat, lon) = geo::local_to_latlon(tf.translation.x, tf.translation.z);
    let depth = coast.depth(tf.translation.x, tf.translation.z);
    // Massstab 1:N bei 0.28 mm pro Pixel (OGC-Standardpixel)
    let ratio = view.scale / 0.000_28;

    let mut s = format!(
        "HDG {heading:03.0}   COG {cog:03.0}   SOG {sog:4.1} kn\n\
         Tiefe {}\n\
         {}\n\
         Maßstab 1:{}",
        if depth > 0.0 { format!("{depth:.1} m") } else { "--".into() },
        geo::format_position(lat, lon),
        round_ratio(ratio),
    );
    if view.scale > DETAIL_LIMIT {
        s += &format!(
            "\nÜbersicht Europa (EMODnet, ~2 km)\nDetailkarte: {}",
            crate::region::region().name
        );
    }
    if let Some(c) = view.cursor {
        let (clat, clon) = geo::local_to_latlon(c.x, -c.y);
        let ship = to_chart(tf.translation.x, tf.translation.z);
        let d = c - ship;
        s += &format!(
            "\n\nCursor {}\n       {:.2} sm  /  {:03.0}",
            geo::format_position(clat, clon),
            d.length() / 1852.0,
            compass(d.x, d.y)
        );
    }
    if let Ok(mut t) = info.single_mut() {
        if t.0 != s {
            t.0 = s;
        }
    }

    // Maßstabsleiste: runde Strecke mit 80-200 px Laenge
    const DISTS: [f32; 18] = [
        10.0, 20.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1e3, 2e3, 5e3, 1e4, 2e4, 5e4, 1e5, 2e5, 5e5, 1e6, 2e6,
    ];
    let dist = DISTS.iter().copied().find(|d| d / view.scale >= 80.0).unwrap_or(2e6);
    if let Ok(mut node) = bar.single_mut() {
        node.width = Val::Px(dist / view.scale);
    }
    if let Ok(mut t) = scale_text.single_mut() {
        let label = if dist >= 1000.0 { format!("{} km", dist / 1000.0) } else { format!("{dist} m") };
        let s = format!("{label}  ({:.2} sm)", dist / 1852.0);
        if t.0 != s {
            t.0 = s;
        }
    }
    if let Ok(mut t) = mode_text.single_mut() {
        let s = format!(
            "{} (U)  |  Folgen: {}  |  Zoom: Mausrad  |  Verschieben: linke Maustaste  |  F folgen  |  Rechtsklick Wegpunkt  |  K/M schließen",
            if view.head_up { "Kurs oben" } else { "Norden oben" },
            if view.follow { "an" } else { "aus" }
        );
        if t.0 != s {
            t.0 = s;
        }
    }
}

fn round_ratio(r: f32) -> String {
    let mag = 10f32.powf(r.log10().floor() - 1.0);
    let v = ((r / mag).round() * mag) as u64;
    // Tausendertrennung mit Leerzeichen
    let s = v.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}
