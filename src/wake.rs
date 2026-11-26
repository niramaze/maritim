//! Bug- und Heckwelle, Schaumspur (fuer das eigene Schiff).
//!
//! Alle 0,25 s merkt sich das Schiff Position, Fahrt und Breite (Spur der letzten 40 s). Beim Aufbau
//! der Wasseroberflaeche (ocean.rs) ergibt das:
//! - Schaum: weisse Spur, die mit dem Alter breiter wird und verblasst (folgt auch Kurven)
//! - Kelvin-Wellenfeld hinter dem Heck: Querwellen (Wellenlaenge 2 pi v^2 / g) im 19,5-Grad-Keil und
//!   divergierende Kaemme an den Keilraendern
//! - Bugwelle: Aufstau vor und neben dem Bug
//! Amplituden wachsen mit Fahrt und Schiffsgroesse.

use std::collections::VecDeque;

use bevy::prelude::*;

use crate::boat::Boat;
use crate::ocean::G;

const SAMPLE: f32 = 0.25;
const KEEP: f32 = 40.0;
/// Kelvin-Halbwinkel (19,47 Grad)
const KELVIN_TAN: f32 = 0.3535;

#[derive(Clone, Copy)]
pub struct TrailPoint {
    pub pos: Vec2,
    pub age: f32,
    pub speed: f32,
    pub beam: f32,
}

#[derive(Resource, Default)]
pub struct Wake {
    pub trail: VecDeque<TrailPoint>,
    timer: f32,
    /// aktuelle Lage
    pub stern: Vec2,
    pub bow: Vec2,
    pub dir: Vec2,
    pub speed: f32,
    pub length: f32,
    pub beam: f32,
}

pub fn record_wake(
    time: Res<Time>,
    mut wake: ResMut<Wake>,
    boat: Query<(&Transform, &Boat)>,
    player: Res<crate::ships::PlayerShip>,
) {
    let Ok((tf, b)) = boat.single() else {
        return;
    };
    let dt = time.delta_secs();
    let (length, beam) = player.current.as_ref().map(|t| (t.length, t.beam)).unwrap_or((6.5, 2.4));
    let f = tf.forward();
    let dir = Vec2::new(f.x, f.z).normalize_or(Vec2::NEG_Y);
    let p = Vec2::new(tf.translation.x, tf.translation.z);
    let v = Vec2::new(b.velocity.x, b.velocity.z);
    // nur Fahrt voraus erzeugt Wellen (rueckwaerts kaum)
    let speed = v.dot(dir).max(0.0);
    wake.stern = p - dir * length * 0.5;
    wake.bow = p + dir * length * 0.5;
    wake.dir = dir;
    wake.speed = speed;
    wake.length = length;
    wake.beam = beam;
    for t in wake.trail.iter_mut() {
        t.age += dt;
    }
    while wake.trail.front().is_some_and(|t| t.age > KEEP) {
        wake.trail.pop_front();
    }
    wake.timer += dt;
    if wake.timer >= SAMPLE {
        wake.timer = 0.0;
        if speed > 0.5 {
            let stern = wake.stern;
            wake.trail.push_back(TrailPoint { pos: stern, age: 0.0, speed, beam });
        }
    }
}

impl Wake {
    /// Hoehenaenderung und Schaumanteil (0..1) am Punkt (x, z).
    pub fn sample(&self, x: f32, z: f32, time: f32) -> (f32, f32) {
        if self.speed < 0.3 && self.trail.is_empty() {
            return (0.0, 0.0);
        }
        let p = Vec2::new(x, z);
        let mut h = 0.0;
        let mut foam: f32 = 0.0;
        let size = (self.length / 20.0).clamp(0.3, 3.0);
        // Kelvin-Feld hinter dem Heck (gerade Fahrt angenommen)
        let rel = p - self.stern;
        let s = -rel.dot(self.dir); // Abstand hinter dem Heck
        let y = rel.perp_dot(self.dir).abs();
        if self.speed > 0.5 && s > 0.0 && s < 400.0 {
            let lambda = (std::f32::consts::TAU * self.speed * self.speed / G).max(0.5);
            let k = std::f32::consts::TAU / lambda;
            let amp = (0.06 * self.speed * size.sqrt()).min(1.0);
            let edge = s * KELVIN_TAN;
            let decay = (-s / (25.0 * lambda + 30.0)).exp();
            if y < edge + 3.0 {
                // Querwellen innerhalb des Keils
                let inside = 1.0 - (y / (edge + 1.0)).clamp(0.0, 1.0).powi(2);
                h += amp * 0.6 * inside * decay * (k * s - time * 0.0).cos();
                // divergierende Kaemme am Keilrand
                let w = 2.0 + 0.08 * s;
                let ridge = (-((y - edge) * (y - edge)) / (w * w)).exp();
                let crest = (k * (s + y) * 0.7).cos();
                h += amp * ridge * decay * crest;
                // leichte Schaumkaemme auf den Keilraendern nahe am Heck
                if crest > 0.6 {
                    foam = foam.max(ridge * (crest - 0.6) * 2.0 * (-s / 60.0).exp() * (self.speed / 10.0).min(1.0) * 0.6);
                }
            }
        }
        // Bugwelle: Aufstau am Bug, seitlich nach hinten auslaufend
        if self.speed > 0.5 {
            let rb = p - self.bow;
            let along = rb.dot(self.dir);
            let side = rb.perp_dot(self.dir).abs();
            let r = self.beam * 0.6 + 1.0;
            let d2 = along * along + (side - self.beam * 0.5).max(0.0).powi(2);
            h += (0.04 * self.speed * size).min(1.0) * (-d2 / (r * r)).exp();
        }
        // Schaumspur
        for t in self.trail.iter().rev() {
            let w = t.beam * 0.5 + t.age * 0.6;
            let d2 = p.distance_squared(t.pos);
            if d2 > (w * 3.0) * (w * 3.0) {
                continue;
            }
            // hell direkt am Heck, nach ~5 s nur noch Schlieren
            let fade = (-t.age / 5.0).exp() * 0.85 + 0.15 * (1.0 - t.age / KEEP).max(0.0);
            let strength = (t.speed / 8.0).min(1.0);
            // Streifen/Schlieren statt gleichmaessiger Flaeche
            let streak = 0.55 + 0.45 * ((x * 0.9 + z * 0.37).sin() * (x * 0.23 - z * 0.81).cos() + (x * 2.1 - z * 1.7).sin() * 0.5);
            foam = foam.max((-d2 / (w * w)).exp() * fade * strength * streak.clamp(0.0, 1.0));
        }
        (h, foam.min(1.0))
    }

    /// Ausdehnung, in der sich die Berechnung lohnt (Mitte, Radius).
    pub fn bounds(&self) -> (Vec2, f32) {
        let r = 60.0 + self.speed * 40.0 + self.length * 3.0;
        let mut lo = self.bow.min(self.stern);
        let mut hi = self.bow.max(self.stern);
        for t in &self.trail {
            lo = lo.min(t.pos);
            hi = hi.max(t.pos);
        }
        let c = (lo + hi) * 0.5;
        (c, (hi - lo).length() * 0.5 + r)
    }
}
