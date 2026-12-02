//! Automatischer Testlauf mit Bildschirmfotos (fuer die Entwicklung).
//!
//! Umgebungsvariable MARITIM_SCRIPT, Schritte durch ";" getrennt, jeweils "Zeit:Befehl":
//!   2:M          Taste M kurz druecken
//!   1:W+4        Taste W 4 Sekunden halten
//!   6:shot:name  Bildschirmfoto -> <MARITIM_SHOT_DIR>/name.png (+ name_karte.png)
//!   4:cursor:0.5,0.5          Mauszeiger setzen (Anteil der Fensterbreite/-hoehe)
//!   4:wheel:-3                Mausrad drehen (positiv = hinein)
//!   4:drag:0.5,0.5,0.3,0.5,1  mit linker Maustaste von A nach B ziehen (Dauer in s)
//!   4:cam:90,0.2,40           Verfolgerkamera: Winkel um das Schiff (Grad), Neigung, Abstand
//!   4:look:0,0.6              Blick am Steuerstand (nach V): Drehung Grad, Neigung rad
//!   4:click:0.5,0.9           Linksklick (z. B. Plotter-Tasten), rclick:x,y = Rechtsklick
//!   9:quit       Spiel beenden
//! Beispiel: MARITIM_SCRIPT="1:W+5;3:M;3.3:M;7:shot:karte;8:quit"

use std::path::PathBuf;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::window::PrimaryWindow;

use crate::chart::ChartView;

enum Action {
    Tap(KeyCode),
    Hold(KeyCode, f32),
    Shot(String),
    Cursor(Vec2),
    Wheel(f32),
    Drag(Vec2, Vec2, f32),
    /// Rechtsklick an einer Stelle (Anteil der Fenstergroesse)
    RightClick(Vec2),
    /// Linksklick an einer Stelle (Anteil der Fenstergroesse)
    LeftClick(Vec2),
    /// Boot versetzen: Breite, Laenge, Kurs
    Goto(f64, f64, f32),
    /// Verfolgerkamera: Drehung um das Schiff (Grad), Neigung (rad), Abstand (m)
    Cam(f32, f32, f32),
    /// Blick am Steuerstand: Drehung (Grad), Neigung (rad, positiv = nach oben)
    Look(f32, f32),
    /// Boot 80 m suedlich vor das aktuelle Auftragsziel setzen (Blick nach Norden)
    GotoTarget,
    Quit,
}

/// Laufendes Ziehen: von, nach, Startzeit, Dauer
struct DragState {
    from: Vec2,
    to: Vec2,
    start: f32,
    dur: f32,
    pressed: bool,
}

#[derive(Resource)]
struct Script {
    steps: Vec<(f32, Action)>,
    next: usize,
    holds: Vec<(KeyCode, f32)>,
    taps: Vec<KeyCode>,
    /// Klick: erst Zeiger setzen, im naechsten Bild druecken, dann loslassen
    rclick: Option<(Vec2, u8, MouseButton)>,
    drag: Option<DragState>,
    dir: PathBuf,
}

fn floats(s: &str) -> Vec<f32> {
    s.split(',').filter_map(|v| v.trim().parse().ok()).collect()
}

fn key(name: &str) -> Option<KeyCode> {
    Some(match name.to_ascii_uppercase().as_str() {
        "W" => KeyCode::KeyW,
        "A" => KeyCode::KeyA,
        "S" => KeyCode::KeyS,
        "D" => KeyCode::KeyD,
        "M" => KeyCode::KeyM,
        "V" => KeyCode::KeyV,
        "P" => KeyCode::KeyP,
        "N" => KeyCode::KeyN,
        "T" => KeyCode::KeyT,
        "F" => KeyCode::KeyF,
        "C" => KeyCode::KeyC,
        "R" => KeyCode::KeyR,
        "K" => KeyCode::KeyK,
        "U" => KeyCode::KeyU,
        "E" => KeyCode::KeyE,
        "H" => KeyCode::KeyH,
        "F1" => KeyCode::F1,
        "F2" => KeyCode::F2,
        "F3" => KeyCode::F3,
        "F4" => KeyCode::F4,
        "F6" => KeyCode::F6,
        "F7" => KeyCode::F7,
        "J" => KeyCode::KeyJ,
        "B" => KeyCode::KeyB,
        "O" => KeyCode::KeyO,
        "X" => KeyCode::KeyX,
        "F5" => KeyCode::F5,
        "F9" => KeyCode::F9,
        "BACKSPACE" => KeyCode::Backspace,
        "DELETE" => KeyCode::Delete,
        "ESC" => KeyCode::Escape,
        "PGUP" => KeyCode::PageUp,
        "PGDN" => KeyCode::PageDown,
        "SPACE" => KeyCode::Space,
        "ENTER" => KeyCode::Enter,
        "G" => KeyCode::KeyG,
        "Z" => KeyCode::KeyZ,
        "Y" => KeyCode::KeyY,
        "SHIFT" => KeyCode::ShiftLeft,
        "0" => KeyCode::Digit0,
        "1" => KeyCode::Digit1,
        "2" => KeyCode::Digit2,
        "3" => KeyCode::Digit3,
        "4" => KeyCode::Digit4,
        "5" => KeyCode::Digit5,
        "6" => KeyCode::Digit6,
        _ => return None,
    })
}

pub struct AutoTestPlugin;

impl Plugin for AutoTestPlugin {
    fn build(&self, app: &mut App) {
        let Ok(script) = std::env::var("MARITIM_SCRIPT") else {
            return;
        };
        let dir = std::env::var("MARITIM_SHOT_DIR").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
        let mut steps = Vec::new();
        for part in script.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let mut it = part.splitn(2, ':');
            let (Some(t), Some(cmd)) = (it.next(), it.next()) else { continue };
            let Ok(t) = t.parse::<f32>() else { continue };
            let action = if cmd == "quit" {
                Action::Quit
            } else if cmd == "goto_target" {
                Action::GotoTarget
            } else if let Some(name) = cmd.strip_prefix("shot:") {
                Action::Shot(name.to_string())
            } else if let Some(v) = cmd.strip_prefix("cursor:") {
                match floats(v)[..] {
                    [x, y] => Action::Cursor(Vec2::new(x, y)),
                    _ => continue,
                }
            } else if let Some(v) = cmd.strip_prefix("wheel:") {
                match v.parse::<f32>() {
                    Ok(n) => Action::Wheel(n),
                    _ => continue,
                }
            } else if let Some(v) = cmd.strip_prefix("goto:") {
                let n: Vec<f64> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                match n[..] {
                    [lat, lon, hdg] => Action::Goto(lat, lon, hdg as f32),
                    _ => continue,
                }
            } else if let Some(v) = cmd.strip_prefix("rclick:") {
                match floats(v)[..] {
                    [x, y] => Action::RightClick(Vec2::new(x, y)),
                    _ => continue,
                }
            } else if let Some(v) = cmd.strip_prefix("look:") {
                match floats(v)[..] {
                    [y, p] => Action::Look(y, p),
                    _ => continue,
                }
            } else if let Some(v) = cmd.strip_prefix("cam:") {
                match floats(v)[..] {
                    [y, p, d] => Action::Cam(y, p, d),
                    _ => continue,
                }
            } else if let Some(v) = cmd.strip_prefix("click:") {
                match floats(v)[..] {
                    [x, y] => Action::LeftClick(Vec2::new(x, y)),
                    _ => continue,
                }
            } else if let Some(v) = cmd.strip_prefix("drag:") {
                match floats(v)[..] {
                    [x0, y0, x1, y1, d] => Action::Drag(Vec2::new(x0, y0), Vec2::new(x1, y1), d),
                    _ => continue,
                }
            } else if let Some((k, d)) = cmd.split_once('+') {
                match (key(k), d.parse::<f32>()) {
                    (Some(k), Ok(d)) => Action::Hold(k, d),
                    _ => continue,
                }
            } else if let Some(k) = key(cmd) {
                Action::Tap(k)
            } else {
                eprintln!("autotest: unbekannter Befehl {cmd}");
                continue;
            };
            steps.push((t, action));
        }
        steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("autotest: {} Schritte", steps.len());
        app.insert_resource(Script {
            steps,
            next: 0,
            holds: Vec::new(),
            taps: Vec::new(),
            rclick: None,
            drag: None,
            dir,
        })
        // nach der Eingabeverarbeitung, damit just_pressed im Update sichtbar ist
        .add_systems(PreUpdate, drop_real_input.before(bevy::input::InputSystem))
        .add_systems(PreUpdate, run_script.after(bevy::input::InputSystem));
    }
}

#[allow(clippy::too_many_arguments)]
fn run_script(
    mut commands: Commands,
    time: Res<Time>,
    mut script: ResMut<Script>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut window: Query<(Entity, &mut Window), With<PrimaryWindow>>,
    mut wheel: EventWriter<MouseWheel>,
    view: Option<Res<ChartView>>,
    mut exit: EventWriter<AppExit>,
    mut boat: Query<(&mut crate::boat::Boat, &mut Transform)>,
    missions: Option<Res<crate::missions::Missions>>,
    mut cams: Query<&mut crate::camera::ChaseCam>,
    coast: Option<Res<crate::coast::Coast>>,
) {
    let now = time.elapsed_secs();
    let Ok((win_entity, mut win)) = window.single_mut() else {
        return;
    };
    let win_size = Vec2::new(win.width(), win.height());

    // Laufendes Ziehen mit der linken Maustaste
    if let Some(d) = &mut script.drag {
        let t = ((now - d.start) / d.dur.max(0.01)).clamp(0.0, 1.0);
        win.bypass_change_detection().set_cursor_position(Some(d.from.lerp(d.to, t) * win_size));
        if !d.pressed {
            mouse.press(MouseButton::Left);
            d.pressed = true;
        }
        if t >= 1.0 {
            mouse.release(MouseButton::Left);
            script.drag = None;
        }
    }
    // Rechtsklick in Schritten: Zeiger steht (Bild 0) -> druecken (Bild 1) -> loslassen (Bild 2)
    if let Some((p, stage, button)) = script.rclick {
        win.bypass_change_detection().set_cursor_position(Some(p * win_size));
        match stage {
            0 => script.rclick = Some((p, 1, button)),
            1 => {
                mouse.press(button);
                script.rclick = Some((p, 2, button));
            }
            _ => {
                mouse.release(button);
                script.rclick = None;
            }
        }
    }
    // Kurz gedrueckte Tasten vom letzten Bild wieder loslassen
    let taps = std::mem::take(&mut script.taps);
    for k in taps {
        keys.release(k);
    }
    // Gehaltene Tasten
    let holds = std::mem::take(&mut script.holds);
    for (k, until) in holds {
        if now < until {
            keys.press(k);
            script.holds.push((k, until));
        } else {
            keys.release(k);
        }
    }
    while script.next < script.steps.len() && script.steps[script.next].0 <= now {
        let idx = script.next;
        script.next += 1;
        match &script.steps[idx].1 {
            Action::Tap(k) => {
                let k = *k;
                keys.press(k);
                script.taps.push(k);
            }
            Action::Hold(k, d) => {
                let (k, d) = (*k, *d);
                keys.press(k);
                script.holds.push((k, now + d));
            }
            Action::Shot(name) => {
                let path = script.dir.join(format!("{name}.png"));
                println!("autotest: Foto {}", path.display());
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
                if let Some(v) = &view {
                    let chart = script.dir.join(format!("{name}_karte.png"));
                    commands.spawn(Screenshot::image(v.image.clone())).observe(save_to_disk(chart));
                }
            }
            Action::Cursor(p) => {
                let p = *p;
                win.bypass_change_detection().set_cursor_position(Some(p * win_size));
            }
            Action::Wheel(n) => {
                let n = *n;
                wheel.write(MouseWheel {
                    unit: MouseScrollUnit::Line,
                    x: 0.0,
                    y: n,
                    window: win_entity,
                });
            }
            Action::Drag(from, to, dur) => {
                let (from, to, dur) = (*from, *to, *dur);
                win.bypass_change_detection().set_cursor_position(Some(from * win_size));
                script.drag = Some(DragState {
                    from,
                    to,
                    start: now,
                    dur,
                    pressed: false,
                });
            }
            Action::Goto(lat, lon, hdg) => {
                let (lat, lon, hdg) = (*lat, *lon, *hdg);
                if let Ok((mut b, mut tf)) = boat.single_mut() {
                    b.reset(&mut tf);
                    let (x, z) = crate::geo::latlon_to_local(lat, lon);
                    let y = coast.as_ref().map_or(0.0, |c| c.water_level(x, z)) + 0.3;
                    *tf = Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(-hdg.to_radians()));
                }
            }
            Action::GotoTarget => {
                let target = missions
                    .as_ref()
                    .and_then(|m| m.active.as_ref())
                    .map(|a| a.mission.steps[a.step].pos);
                if let (Some(t), Ok((mut b, mut tf))) = (target, boat.single_mut()) {
                    b.reset(&mut tf);
                    tf.translation.x = t.x;
                    tf.translation.z = t.y + 80.0;
                }
            }
            Action::RightClick(p) => {
                let p = *p;
                win.bypass_change_detection().set_cursor_position(Some(p * win_size));
                script.rclick = Some((p, 0, MouseButton::Right));
            }
            Action::LeftClick(p) => {
                let p = *p;
                win.bypass_change_detection().set_cursor_position(Some(p * win_size));
                script.rclick = Some((p, 0, MouseButton::Left));
            }
            Action::Cam(yaw, pitch, dist) => {
                let (yaw, pitch, dist) = (*yaw, *pitch, *dist);
                for mut c in &mut cams {
                    c.yaw_offset = yaw.to_radians();
                    c.pitch = pitch;
                    c.distance = dist;
                }
            }
            Action::Look(yaw, pitch) => {
                let (yaw, pitch) = (*yaw, *pitch);
                for mut c in &mut cams {
                    c.helm_yaw = -yaw.to_radians();
                    c.helm_pitch = pitch;
                }
            }
            Action::Quit => {
                exit.write(AppExit::Success);
            }
        }
    }
}

/// Testlauf: echte Tastatur und Maus ignorieren (der Nutzer arbeitet nebenher am Rechner).
fn drop_real_input(
    mut keys: ResMut<Events<bevy::input::keyboard::KeyboardInput>>,
    mut buttons: ResMut<Events<bevy::input::mouse::MouseButtonInput>>,
    mut motion: ResMut<Events<bevy::input::mouse::MouseMotion>>,
    mut wheel: ResMut<Events<MouseWheel>>,
) {
    keys.clear();
    buttons.clear();
    motion.clear();
    wheel.clear();
}
