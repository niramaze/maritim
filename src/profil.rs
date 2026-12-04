//! Zeitmessung: MARITIM_PROFIL=1 gibt alle 3 s die mittlere Dauer je Abschnitt (ms) aus.
//! MARITIM_AUS=spiegel,... schaltet einzelne Teile zum Vergleich ab.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

type Sums = (Instant, BTreeMap<&'static str, (f64, u32)>);
static DATA: Mutex<Option<Sums>> = Mutex::new(None);

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("MARITIM_PROFIL").is_ok())
}

pub fn off(name: &str) -> bool {
    static LIST: OnceLock<String> = OnceLock::new();
    LIST.get_or_init(|| std::env::var("MARITIM_AUS").unwrap_or_default()).split(',').any(|s| s == name)
}

/// Misst bis zum Ende des Gueltigkeitsbereichs.
pub struct Span(&'static str, Instant);

pub fn span(name: &'static str) -> Span {
    Span(name, Instant::now())
}

impl Drop for Span {
    fn drop(&mut self) {
        if !enabled() {
            return;
        }
        let ms = self.1.elapsed().as_secs_f64() * 1e3;
        let Ok(mut g) = DATA.lock() else { return };
        let (since, map) = g.get_or_insert_with(|| (Instant::now(), BTreeMap::new()));
        let e = map.entry(self.0).or_default();
        e.0 += ms;
        e.1 += 1;
        if since.elapsed().as_secs_f32() > 3.0 {
            let line: Vec<String> = map.iter().map(|(k, (s, n))| format!("{k} {:.2}", s / *n as f64)).collect();
            println!("PROFIL ms: {}", line.join(" | "));
            map.clear();
            *since = Instant::now();
        }
    }
}
