//! Synthetischer Klang (keine Tondateien noetig): Motor und Wasserrauschen.
//! Ein eigener Bevy-Audioquellen-Typ berechnet die Abtastwerte live.
//! Gas und Fahrt kommen ueber atomare Variablen in den Audio-Thread.
//! Taste L: Ton an/aus.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bevy::audio::{AddAudioSource, Decodable, Source};
use bevy::prelude::*;

use crate::boat::Boat;

const RATE: u32 = 44_100;

#[derive(Asset, TypePath, Clone)]
pub struct EngineSound {
    throttle: Arc<AtomicU32>,
    speed: Arc<AtomicU32>,
    volume: Arc<AtomicU32>,
}

pub struct EngineDecoder {
    throttle: Arc<AtomicU32>,
    speed: Arc<AtomicU32>,
    volume: Arc<AtomicU32>,
    phase: f32,
    rpm: f32,
    rng: u32,
    lp: f32,
    lp2: f32,
    vol: f32,
}

impl Iterator for EngineDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let thr = f32::from_bits(self.throttle.load(Ordering::Relaxed)).abs().min(1.0);
        let spd = f32::from_bits(self.speed.load(Ordering::Relaxed));
        let target_vol = f32::from_bits(self.volume.load(Ordering::Relaxed));
        // Drehzahl folgt dem Gas traege (ca. 1 s), Lautstaerke weich (kein Knacken)
        self.rpm += (0.22 + 0.78 * thr - self.rpm) * 0.000_03;
        self.vol += (target_vol - self.vol) * 0.000_5;

        // Zuendfrequenz mit Obertoenen und leichter Unregelmaessigkeit
        let f = 26.0 + 92.0 * self.rpm;
        self.phase = (self.phase + f / RATE as f32).fract();
        let p = self.phase * std::f32::consts::TAU;
        let engine = (p.sin() * 0.5 + (2.0 * p).sin() * 0.3 + (3.0 * p).sin() * 0.12 + (0.5 * p).sin() * 0.3)
            * (0.12 + 0.38 * self.rpm);

        // Rauschen (xorshift) zweimal tiefpassgefiltert: Wasser am Rumpf
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        let n = (x as f32 / u32::MAX as f32) * 2.0 - 1.0;
        self.lp += (n - self.lp) * 0.06;
        self.lp2 += (self.lp - self.lp2) * 0.06;
        let water = self.lp2 * (0.25 + 1.6 * (spd / 12.0).min(1.0));

        Some(((engine * 0.55 + water) * 0.45 * self.vol).clamp(-1.0, 1.0))
    }
}

impl Source for EngineDecoder {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        1
    }
    fn sample_rate(&self) -> u32 {
        RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Decodable for EngineSound {
    type DecoderItem = f32;
    type Decoder = EngineDecoder;

    fn decoder(&self) -> Self::Decoder {
        EngineDecoder {
            throttle: self.throttle.clone(),
            speed: self.speed.clone(),
            volume: self.volume.clone(),
            phase: 0.0,
            rpm: 0.22,
            rng: 0x1234_5678,
            lp: 0.0,
            lp2: 0.0,
            vol: 0.0,
        }
    }
}

#[derive(Resource)]
struct SoundState {
    sound: EngineSound,
    on: bool,
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<EngineSound>()
            .add_systems(Startup, start_sound)
            .add_systems(Update, update_sound.after(crate::boat::boat_physics));
    }
}

fn start_sound(mut commands: Commands, mut assets: ResMut<Assets<EngineSound>>) {
    let sound = EngineSound {
        throttle: Arc::new(AtomicU32::new(0f32.to_bits())),
        speed: Arc::new(AtomicU32::new(0f32.to_bits())),
        volume: Arc::new(AtomicU32::new(1f32.to_bits())),
    };
    let handle = assets.add(sound.clone());
    commands.spawn((AudioPlayer::<EngineSound>(handle), PlaybackSettings::LOOP));
    commands.insert_resource(SoundState { sound, on: true });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(throttle: f32) -> EngineSound {
        EngineSound {
            throttle: Arc::new(AtomicU32::new(throttle.to_bits())),
            speed: Arc::new(AtomicU32::new(5f32.to_bits())),
            volume: Arc::new(AtomicU32::new(1f32.to_bits())),
        }
    }

    /// Grundperiode (Abtastwerte) per Autokorrelation nach dem Einschwingen.
    /// (Nulldurchgaenge taugen nicht: das Rauschen erzeugt zusaetzliche.)
    fn period(throttle: f32) -> usize {
        let mut d = sound(throttle).decoder();
        // 3 s einschwingen (Drehzahl und Lautstaerke sind traege)
        for _ in 0..RATE * 3 {
            d.next();
        }
        let s: Vec<f32> = (0..RATE / 2).map(|_| d.next().unwrap()).collect();
        assert!(s.iter().all(|v| v.abs() <= 1.0), "Abtastwerte ausserhalb -1..1");
        assert!(s.iter().any(|v| v.abs() > 0.01), "Ton ist stumm");
        // Suche zwischen 5 und 60 ms
        let (lo, hi) = ((RATE / 200) as usize, (RATE * 6 / 100) as usize);
        let n = s.len() - hi;
        (lo..hi)
            .max_by(|&a, &b| {
                let ca: f32 = (0..n).map(|i| s[i] * s[i + a]).sum();
                let cb: f32 = (0..n).map(|i| s[i] * s[i + b]).sum();
                ca.total_cmp(&cb)
            })
            .unwrap()
    }

    #[test]
    fn motor_klingt_hoeher_mit_gas() {
        let idle = period(0.0);
        let full = period(1.0);
        assert!(full < idle, "Vollgas-Periode ({full}) muss kuerzer sein als Leerlauf ({idle})");
    }
}

fn update_sound(keys: Res<ButtonInput<KeyCode>>, mut state: ResMut<SoundState>, boat: Query<&Boat>) {
    if keys.just_pressed(KeyCode::KeyL) {
        state.on = !state.on;
        let v = if state.on { 1.0f32 } else { 0.0 };
        state.sound.volume.store(v.to_bits(), Ordering::Relaxed);
    }
    if let Ok(b) = boat.single() {
        state.sound.throttle.store(b.throttle.to_bits(), Ordering::Relaxed);
        state.sound.speed.store(b.velocity.length().to_bits(), Ordering::Relaxed);
    }
}
