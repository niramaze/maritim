//! Navigation auf der Seekarte:
//!   * Wegpunkte und Route (Rechtsklick in die Vollbild-Karte setzt Wegpunkte,
//!     Ruecktaste loescht den letzten, Entf die ganze Route)
//!   * Peillinie und Messring (EBL/VRM) vom eigenen Schiff zum Mauszeiger (E)
//!   * Flachwasser-Alarm (aktuelle Tiefe und Vorausschau entlang des Kurses),
//!     Grenze mit , und . einstellbar
//! Anzeige rechts oben im Spielfenster (auch bei Vollbild-Karte).

use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::{display, layer, to_chart, ChartMode, ChartView};
use crate::boat::Boat;
use crate::coast::Coast;

const NM: f32 = 1852.0;
/// Wegpunkt gilt als erreicht innerhalb dieses Abstands (m)
const ARRIVAL: f32 = 90.0;
/// Vorausschau fuer den Flachwasser-Alarm (s)
const LOOKAHEAD_S: f32 = 60.0;

const ROUTE_COLOUR: Color = Color::srgb(0.78, 0.08, 0.45);
const EBL_COLOUR: Color = Color::srgb(0.95, 0.45, 0.0);

#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct ChartGizmos;

#[derive(Resource, Default)]
pub struct Route {
    /// Wegpunkte in Kartenkoordinaten (m, x = Ost, y = Nord)
    pub points: Vec<Vec2>,
    /// Index des naechsten anzulaufenden Wegpunkts
    pub active: usize,
    dirty: bool,
}

impl Route {
    /// Route ersetzen (z. B. beim Laden eines Spielstands)
    pub fn set(&mut self, points: Vec<Vec2>, active: usize) {
        self.points = points;
        self.active = active;
        self.dirty = true;
    }
}

#[derive(Resource)]
pub struct NavSettings {
    /// Alarm, wenn die Tiefe darunter faellt (m)
    pub shallow_alarm: f32,
    /// Peillinie + Messring anzeigen
    pub ebl: bool,
}

impl Default for NavSettings {
    fn default() -> Self {
        Self {
            shallow_alarm: 2.0,
            ebl: true,
        }
    }
}

/// Beschriftung in der Karte, bleibt beim Zoomen gleich gross.
#[derive(Component)]
struct WpLabel {
    at: Vec2,
    offset_px: Vec2,
}

#[derive(Component)]
struct EblLabel;

#[derive(Component)]
struct NavPanel;

pub struct NavPlugin;

impl Plugin for NavPlugin {
    fn build(&self, app: &mut App) {
        app.init_gizmo_group::<ChartGizmos>()
            .init_resource::<Route>()
            .init_resource::<NavSettings>()
            .add_systems(Startup, setup_nav)
            .add_systems(
                Update,
                (nav_input, route_progress, rebuild_labels, place_labels, draw_nav, nav_panel)
                    .chain()
                    .after(display),
            );
    }
}

/// Peilung (0..360, rechtweisend) eines Kartenvektors
pub fn bearing(d: Vec2) -> f32 {
    let deg = d.x.atan2(d.y).to_degrees();
    if deg < 0.0 {
        deg + 360.0
    } else {
        deg
    }
}

fn setup_nav(mut commands: Commands, mut store: ResMut<GizmoConfigStore>) {
    let (cfg, _) = store.config_mut::<ChartGizmos>();
    cfg.render_layers = layer();
    cfg.line.width = 2.0;

    commands.spawn((
        Text2d::new(""),
        TextFont {
            font_size: 13.0,
            ..default()
        },
        TextColor(Color::srgb(0.55, 0.25, 0.0)),
        Anchor::BottomLeft,
        Transform::from_xyz(0.0, 0.0, 60.0),
        Visibility::Hidden,
        layer(),
        EblLabel,
    ));

    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: 16.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            // unter der Modus-Zeile der Vollbild-Karte
            top: Val::Px(52.0),
            right: Val::Px(12.0),
            padding: UiRect::all(Val::Px(8.0)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.05, 0.1, 0.65)),
        GlobalZIndex(8),
        NavPanel,
    ));
}

fn nav_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    view: Res<ChartView>,
    mut route: ResMut<Route>,
    mut nav: ResMut<NavSettings>,
    plotter: Res<crate::plotter_menu::PlotterPointer>,
) {
    // I: Peillinie/Messring (E ist das Bugstrahlruder)
    if keys.just_pressed(KeyCode::KeyI) {
        nav.ebl = !nav.ebl;
    }
    // Rechtsklick in die Vollbild-Karte oder auf den Plotter im Steuerstand
    let on_plotter = plotter.uv.is_some();
    if (view.mode == ChartMode::Full || on_plotter) && mouse.just_pressed(MouseButton::Right) {
        if let Some(c) = view.cursor {
            route.points.push(c);
            route.dirty = true;
        }
    }
    if keys.just_pressed(KeyCode::Backspace) && route.points.pop().is_some() {
        route.active = route.active.min(route.points.len());
        route.dirty = true;
    }
    if keys.just_pressed(KeyCode::Delete) && !route.points.is_empty() {
        route.points.clear();
        route.active = 0;
        route.dirty = true;
    }
    if keys.just_pressed(KeyCode::Period) {
        nav.shallow_alarm = (nav.shallow_alarm + 0.5).min(20.0);
    }
    if keys.just_pressed(KeyCode::Comma) {
        nav.shallow_alarm = (nav.shallow_alarm - 0.5).max(0.5);
    }
}

fn ship_pos(boat: &Query<(&Transform, &Boat)>) -> Option<(Vec2, Vec2, Vec3)> {
    let (tf, b) = boat.single().ok()?;
    let p = to_chart(tf.translation.x, tf.translation.z);
    let v = Vec2::new(b.velocity.x, -b.velocity.z);
    Some((p, v, tf.translation))
}

fn route_progress(boat: Query<(&Transform, &Boat)>, mut route: ResMut<Route>) {
    let Some((p, _, _)) = ship_pos(&boat) else {
        return;
    };
    if let Some(wp) = route.points.get(route.active) {
        if wp.distance(p) < ARRIVAL {
            route.active += 1;
            route.dirty = true;
        }
    }
}

fn label(text: String, size: f32, colour: Color, at: Vec2, offset_px: Vec2) -> impl Bundle {
    (
        Text2d::new(text),
        TextFont {
            font_size: size,
            ..default()
        },
        TextColor(colour),
        Anchor::Center,
        Transform::from_translation(at.extend(55.0)),
        layer(),
        WpLabel { at, offset_px },
    )
}

/// Beschriftungen der Route neu anlegen, wenn sich die Route aendert.
fn rebuild_labels(mut commands: Commands, mut route: ResMut<Route>, old: Query<Entity, With<WpLabel>>) {
    if !route.dirty {
        return;
    }
    route.dirty = false;
    for e in &old {
        commands.entity(e).despawn();
    }
    for (i, &p) in route.points.iter().enumerate() {
        let colour = if i < route.active {
            Color::srgb(0.5, 0.45, 0.5)
        } else {
            ROUTE_COLOUR
        };
        commands.spawn(label(format!("WP{}", i + 1), 13.0, colour, p, Vec2::new(0.0, 16.0)));
    }
    // Kurs und Distanz je Etappe an der Mitte der Linie
    for w in route.points.windows(2) {
        let d = w[1] - w[0];
        if d.length() < 1.0 {
            continue;
        }
        let mid = (w[0] + w[1]) * 0.5;
        // Text etwas neben die Linie setzen (rechtwinklig)
        // (Versatz ist in Bildschirmpixeln; bei gedrehter Karte leicht ungenau, reicht)
        let side = Vec2::new(-d.y, d.x).normalize() * 12.0;
        commands.spawn(label(
            format!("{:03.0}  {:.2} sm", bearing(d), d.length() / NM),
            11.0,
            ROUTE_COLOUR,
            mid,
            side,
        ));
    }
}

fn place_labels(view: Res<ChartView>, mut labels: Query<(&WpLabel, &mut Transform)>) {
    let r = Quat::from_rotation_z(view.rotation);
    for (l, mut t) in &mut labels {
        let pos = (l.at + view.screen_to_world(l.offset_px * view.scale)).extend(55.0);
        if t.translation != pos {
            t.translation = pos;
        }
        let s = Vec3::splat(view.scale);
        if t.scale != s {
            t.scale = s;
        }
        if t.rotation != r {
            t.rotation = r;
        }
    }
}

fn draw_nav(
    mut gizmos: Gizmos<ChartGizmos>,
    view: Res<ChartView>,
    route: Res<Route>,
    nav: Res<NavSettings>,
    boat: Query<(&Transform, &Boat)>,
    mut ebl_label: Query<
        (&mut Text2d, &mut Transform, &mut Visibility),
        (With<EblLabel>, Without<WpLabel>, Without<Boat>),
    >,
) {
    let Some((ship, _, _)) = ship_pos(&boat) else {
        return;
    };
    let s = view.scale;

    // --- Route ---------------------------------------------------------------
    for (i, w) in route.points.windows(2).enumerate() {
        let colour = if i + 1 < route.active {
            Color::srgb(0.55, 0.5, 0.55)
        } else {
            ROUTE_COLOUR
        };
        gizmos.line_2d(w[0], w[1], colour);
    }
    for (i, &p) in route.points.iter().enumerate() {
        let iso = Isometry2d::from_translation(p);
        gizmos.circle_2d(iso, 7.0 * s, ROUTE_COLOUR);
        if i == route.active {
            // naechster Wegpunkt: Doppelring + Ankunftskreis
            gizmos.circle_2d(iso, 11.0 * s, ROUTE_COLOUR);
            gizmos.circle_2d(iso, ARRIVAL, ROUTE_COLOUR.with_alpha(0.35)).resolution(64);
        }
    }
    // Verbindung Schiff -> naechster Wegpunkt
    if let Some(&wp) = route.points.get(route.active) {
        gizmos.line_2d(ship, wp, ROUTE_COLOUR.with_alpha(0.5));
    }

    // --- Peillinie + Messring ---------------------------------------------------
    let Ok((mut text, mut tf, mut vis)) = ebl_label.single_mut() else {
        return;
    };
    let cursor = view.cursor.filter(|_| view.mode == ChartMode::Full && nav.ebl);
    match cursor {
        Some(c) if c.distance(ship) > 2.0 * s => {
            let d = c - ship;
            let dist = d.length();
            gizmos.line_2d(ship, c, EBL_COLOUR);
            gizmos
                .circle_2d(Isometry2d::from_translation(ship), dist, EBL_COLOUR.with_alpha(0.8))
                .resolution(128);
            let s_text = format!(
                "Peilung {:03.0}\nAbstand {:.2} sm ({:.0} m)",
                bearing(d),
                dist / NM,
                dist
            );
            if text.0 != s_text {
                text.0 = s_text;
            }
            tf.translation = (c + view.screen_to_world(Vec2::new(14.0, 10.0) * s)).extend(60.0);
            tf.scale = Vec3::splat(s);
            tf.rotation = Quat::from_rotation_z(view.rotation);
            vis.set_if_neq(Visibility::Inherited);
        }
        _ => {
            vis.set_if_neq(Visibility::Hidden);
        }
    }
}

fn nav_panel(
    time: Res<Time>,
    coast: Res<Coast>,
    route: Res<Route>,
    nav: Res<NavSettings>,
    boat: Query<(&Transform, &Boat)>,
    mut panel: Query<(&mut Text, &mut TextColor, &mut Node), With<NavPanel>>,
) {
    let Ok((mut text, mut colour, mut node)) = panel.single_mut() else {
        return;
    };
    let Some((p, v, world)) = ship_pos(&boat) else {
        return;
    };
    let sog = v.length();
    let mut lines: Vec<String> = Vec::new();

    // --- Flachwasser ---------------------------------------------------------------
    let depth_here = coast.hard_depth(world.x, world.z);
    let mut alarm = false;
    if depth_here < nav.shallow_alarm {
        alarm = true;
        lines.push(format!(
            "!! FLACHWASSER: Tiefe {:.1} m (Alarm unter {:.1} m)",
            depth_here.max(0.0),
            nav.shallow_alarm
        ));
    } else if sog > 0.5 {
        let mut t = 2.0;
        while t <= LOOKAHEAD_S {
            let q = world + Vec3::new(v.x, 0.0, -v.y) * t;
            let d = coast.hard_depth(q.x, q.z);
            if d < nav.shallow_alarm {
                alarm = true;
                lines.push(format!("!! Flachwasser voraus in {t:.0} s ({:.1} m)", d.max(0.0)));
                break;
            }
            t += 2.0;
        }
    }

    // --- Route ---------------------------------------------------------------------
    if let Some(&wp) = route.points.get(route.active) {
        let d = wp - p;
        let dist = d.length();
        let eta = if sog > 0.3 {
            let secs = dist / sog;
            format!("noch {:.0}:{:02.0} min", (secs / 60.0).floor(), secs % 60.0)
        } else {
            "ohne Fahrt".to_string()
        };
        lines.push(format!(
            "Ziel WP{}/{}   Peilung {:03.0}   {:.2} sm   {eta}",
            route.active + 1,
            route.points.len(),
            bearing(d),
            dist / NM
        ));
        // Querablage von der Sollroute (XTE)
        if route.active > 0 {
            let a = route.points[route.active - 1];
            let leg = wp - a;
            if leg.length() > 1.0 {
                let xte = leg.perp_dot(p - a) / leg.length();
                // positiv = links der Kurslinie = Backbord
                let side = if xte > 0.0 { "Bb" } else { "Stb" };
                lines.push(format!("Querablage {:.0} m {side}", xte.abs()));
            }
        }
    } else if !route.points.is_empty() {
        lines.push("Route beendet  (Entf loescht)".to_string());
    }

    if lines.is_empty() {
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    }
    if node.display != Display::Flex {
        node.display = Display::Flex;
    }
    let s = lines.join("\n");
    if text.0 != s {
        text.0 = s;
    }
    let c = if alarm {
        // blinkt rot/gelb
        if (time.elapsed_secs() * 2.0).fract() < 0.5 {
            Color::srgb(1.0, 0.25, 0.2)
        } else {
            Color::srgb(1.0, 0.85, 0.2)
        }
    } else {
        Color::WHITE
    };
    if colour.0 != c {
        colour.0 = c;
    }
}
