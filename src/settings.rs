//! Einstellungen (Esc oeffnet/schliesst das Fenster).
//!
//! Aktuell: Gamma-Regler fuer die Helligkeit. Wird in `einstellungen.txt`
//! gespeichert und beim naechsten Start wieder geladen.
//! Gamma > 1 hellt dunkle Bereiche auf (Bevy: Farbe^(1/Gamma)), 1.0 = neutral.

use bevy::prelude::*;
use bevy::render::view::ColorGrading;
use bevy::ui::RelativeCursorPosition;

const FILE: &str = "einstellungen.txt";
const GAMMA_MIN: f32 = 0.5;
const GAMMA_MAX: f32 = 2.5;
const GAMMA_DEFAULT: f32 = 1.0;
const SAVE_DELAY: f32 = 0.5;

#[derive(Resource)]
pub struct Settings {
    pub gamma: f32,
    dirty_at: Option<f32>,
}

#[derive(Resource, Default)]
pub struct SettingsOpen(pub bool);

impl Settings {
    pub fn load() -> Self {
        let mut gamma = GAMMA_DEFAULT;
        if let Ok(text) = std::fs::read_to_string(FILE) {
            for line in text.lines() {
                if let Some((key, value)) = line.split_once('=') {
                    if key.trim() == "gamma" {
                        if let Ok(v) = value.trim().parse::<f32>() {
                            gamma = v.clamp(GAMMA_MIN, GAMMA_MAX);
                        }
                    }
                }
            }
        }
        Self { gamma, dirty_at: None }
    }

    fn set_gamma(&mut self, g: f32, now: f32) {
        let g = ((g.clamp(GAMMA_MIN, GAMMA_MAX)) * 100.0).round() / 100.0;
        if (g - self.gamma).abs() > f32::EPSILON {
            self.gamma = g;
            self.dirty_at = Some(now);
        }
    }

    fn save(&self) {
        let text = format!("# Maritim Einstellungen\ngamma = {:.2}\n", self.gamma);
        if let Err(e) = std::fs::write(FILE, text) {
            eprintln!("Einstellungen nicht gespeichert: {e}");
        }
    }
}

#[derive(Component)]
pub struct SettingsPanel;
#[derive(Component)]
pub struct GammaTrack;
#[derive(Component)]
pub struct GammaFill;
#[derive(Component)]
pub struct GammaLabel;
#[derive(Component)]
pub struct StepButton(f32);
#[derive(Component)]
pub struct ResetButton;

const BUTTON: Color = Color::srgb(0.18, 0.24, 0.32);
const BUTTON_HOVER: Color = Color::srgb(0.26, 0.34, 0.45);

fn button(parent: &mut ChildSpawnerCommands, label: &str, width: f32, marker: impl Bundle) {
    parent
        .spawn((
            Button,
            Node {
                width: Val::Px(width),
                height: Val::Px(30.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(BUTTON),
            marker,
        ))
        .with_children(|b| {
            b.spawn((Text::new(label), TextFont { font_size: 16.0, ..default() }));
        });
}

pub fn spawn_settings(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                right: Val::Px(12.0),
                width: Val::Px(340.0),
                padding: UiRect::all(Val::Px(14.0)),
                row_gap: Val::Px(10.0),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.05, 0.1, 0.88)),
            GlobalZIndex(10),
            SettingsPanel,
        ))
        .with_children(|p| {
            p.spawn((Text::new("EINSTELLUNGEN"), TextFont { font_size: 18.0, ..default() }));
            p.spawn((Text::new(""), TextFont { font_size: 15.0, ..default() }, GammaLabel));

            // Zeile: [-] [=====Regler=====] [+]
            p.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|row| {
                button(row, "-", 30.0, StepButton(-0.05));
                row.spawn((
                    Button,
                    RelativeCursorPosition::default(),
                    Node {
                        flex_grow: 1.0,
                        height: Val::Px(20.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.12, 0.14, 0.18)),
                    GammaTrack,
                ))
                .with_children(|t| {
                    t.spawn((
                        Node {
                            width: Val::Percent(25.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.35, 0.65, 0.95)),
                        GammaFill,
                    ));
                });
                button(row, "+", 30.0, StepButton(0.05));
            });

            button(p, "Standard (1.00)", 150.0, ResetButton);
            p.spawn((
                Text::new("Regler ziehen oder +/- klicken.\nEsc schliesst. Wird automatisch gespeichert."),
                TextFont { font_size: 12.0, ..default() },
                TextColor(Color::srgb(0.7, 0.75, 0.8)),
            ));
        });
}

pub fn toggle_settings(
    keys: Res<ButtonInput<KeyCode>>,
    mut open: ResMut<SettingsOpen>,
    mut panel: Query<&mut Node, With<SettingsPanel>>,
) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    open.0 = !open.0;
    if let Ok(mut node) = panel.single_mut() {
        node.display = if open.0 { Display::Flex } else { Display::None };
    }
}

#[allow(clippy::type_complexity)]
pub fn settings_input(
    time: Res<Time>,
    open: Res<SettingsOpen>,
    mut settings: ResMut<Settings>,
    track: Query<(&Interaction, &RelativeCursorPosition), With<GammaTrack>>,
    steps: Query<(&Interaction, &StepButton), Changed<Interaction>>,
    reset: Query<&Interaction, (Changed<Interaction>, With<ResetButton>)>,
    mut buttons: Query<(&Interaction, &mut BackgroundColor), (With<Button>, Without<GammaTrack>)>,
) {
    if !open.0 {
        return;
    }
    let now = time.elapsed_secs();
    // Ziehen: solange gedrueckt, folgt der Wert der Maus (auch ausserhalb des Reglers)
    if let Ok((Interaction::Pressed, rel)) = track.single() {
        if let Some(n) = rel.normalized {
            let g = GAMMA_MIN + n.x.clamp(0.0, 1.0) * (GAMMA_MAX - GAMMA_MIN);
            settings.set_gamma(g, now);
        }
    }
    for (interaction, step) in &steps {
        if *interaction == Interaction::Pressed {
            let g = settings.gamma + step.0;
            settings.set_gamma(g, now);
        }
    }
    if reset.iter().any(|i| *i == Interaction::Pressed) {
        settings.set_gamma(GAMMA_DEFAULT, now);
    }
    for (interaction, mut bg) in &mut buttons {
        let c = if *interaction == Interaction::None { BUTTON } else { BUTTON_HOVER };
        if bg.0 != c {
            bg.0 = c;
        }
    }
}

pub fn apply_settings(
    time: Res<Time>,
    mut settings: ResMut<Settings>,
    mut grading: Query<&mut ColorGrading>,
    mut label: Query<&mut Text, With<GammaLabel>>,
    mut fill: Query<&mut Node, With<GammaFill>>,
) {
    // Speichern kurz nach der letzten Aenderung (nicht bei jedem Pixel Ziehen)
    if let Some(t) = settings.dirty_at {
        if time.elapsed_secs() - t > SAVE_DELAY {
            settings.save();
            settings.bypass_change_detection().dirty_at = None;
        }
    }
    if !settings.is_changed() {
        return;
    }
    let g = settings.gamma;
    for mut cg in &mut grading {
        cg.shadows.gamma = g;
        cg.midtones.gamma = g;
        cg.highlights.gamma = g;
    }
    if let Ok(mut text) = label.single_mut() {
        text.0 = format!("Helligkeit (Gamma): {g:.2}");
    }
    if let Ok(mut node) = fill.single_mut() {
        node.width = Val::Percent((g - GAMMA_MIN) / (GAMMA_MAX - GAMMA_MIN) * 100.0);
    }
}
