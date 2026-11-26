//! Fahrgebiete (Regionen): Kieler Förde, Seen, Häfen in ganz Europa.
//!
//! Jede Region liegt in `assets/regions/<id>/region.txt` (erzeugt von `tools/region_bauen.py`).
//! Auswahl: Umgebungsvariable `MARITIM_REGION=<id>`, sonst die zuletzt gewählte (`region_aktiv.txt`),
//! sonst `kiel`. Die Region bestimmt den Ursprung der Spielkoordinaten (Startpunkt im Wasser), die
//! Datendateien und den Wasserspiegel (Seen liegen über NN; die Dateien sind schon relativ dazu).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub struct Region {
    pub id: String,
    pub name: String,
    pub origin_lat: f64,
    pub origin_lon: f64,
    /// Süd, West, Nord, Ost
    pub bbox: [f64; 4],
    /// Meter über NN (nur zur Anzeige; die Daten sind relativ dazu)
    pub water_level: f32,
    prefix: String,
    dop_index: Option<String>,
    content: String,
    /// meer / see / fluss
    pub kind: String,
}

static REGION: OnceLock<Region> = OnceLock::new();

/// Datei, die sich die zuletzt gewählte Region merkt
pub const ACTIVE_FILE: &str = "region_aktiv.txt";

/// Datei relativ zum Arbeitsordner oder zum Projektordner finden.
pub fn find_file(file: &str) -> Option<PathBuf> {
    [PathBuf::from(file), Path::new(env!("CARGO_MANIFEST_DIR")).join(file)]
        .into_iter()
        .find(|p| p.exists())
}

fn wanted_id() -> String {
    if let Ok(id) = std::env::var("MARITIM_REGION") {
        return id.trim().to_string();
    }
    find_file(ACTIVE_FILE)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "kiel".to_string())
}

impl Region {
    fn load(id: &str) -> Result<Self, String> {
        let rel = format!("assets/regions/{id}/region.txt");
        let path = find_file(&rel).ok_or_else(|| format!("{rel} fehlt (tools/region_bauen.py)"))?;
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut r = Region {
            id: id.to_string(),
            name: id.to_string(),
            origin_lat: f64::NAN,
            origin_lon: f64::NAN,
            bbox: [f64::NAN; 4],
            water_level: 0.0,
            prefix: format!("assets/regions/{id}/{id}"),
            dop_index: None,
            content: String::new(),
            kind: "meer".into(),
        };
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            let nums: Vec<f64> = v.split_whitespace().filter_map(|s| s.parse().ok()).collect();
            match k {
                "name" => r.name = v.to_string(),
                "ursprung" if nums.len() == 2 => (r.origin_lat, r.origin_lon) = (nums[0], nums[1]),
                "ausschnitt" if nums.len() == 4 => r.bbox = [nums[0], nums[1], nums[2], nums[3]],
                "wasserspiegel" if nums.len() == 1 => r.water_level = nums[0] as f32,
                "praefix" => r.prefix = v.to_string(),
                "luftbilder" => r.dop_index = Some(v.to_string()),
                "inhalt" => r.content = v.to_string(),
                "art" => r.kind = v.to_string(),
                _ => {}
            }
        }
        if r.origin_lat.is_nan() || r.bbox[0].is_nan() {
            return Err(format!("{}: 'ursprung' oder 'ausschnitt' fehlt", path.display()));
        }
        Ok(r)
    }

    /// Datendatei der Region, z. B. `file("coast")` -> `<praefix>.coast`; `file("sat")` -> `<praefix>_sat.png`.
    pub fn file(&self, kind: &str) -> String {
        match kind {
            "sat" => format!("{}_sat.png", self.prefix),
            "fern_sat" => format!("{}_fern.png", self.prefix),
            "dop" => self.dop_index.clone().unwrap_or_default(),
            k => format!("{}.{k}", self.prefix),
        }
    }

    /// Wie `file`, aber nur wenn vorhanden.
    pub fn find(&self, kind: &str) -> Option<PathBuf> {
        let f = self.file(kind);
        if f.is_empty() {
            return None;
        }
        find_file(&f)
    }

    /// Binnengewaesser (See/Fluss): ausserhalb der Daten ist Land, nicht offenes Meer.
    pub fn inland(&self) -> bool {
        self.kind != "meer"
    }

    /// Eigene Inhalte (feste Aufträge, Schiffsrouten) gibt es bisher nur für Kiel.
    pub fn is_kiel(&self) -> bool {
        self.content == "kiel"
    }
}

/// Die aktive Region (beim ersten Aufruf geladen; bei Fehler Kiel).
pub fn region() -> &'static Region {
    REGION.get_or_init(|| {
        let id = wanted_id();
        match Region::load(&id) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("Region '{id}' nicht ladbar ({e}) - starte Kieler Förde");
                Region::load("kiel").unwrap_or_else(|e| panic!("Region kiel fehlt: {e}"))
            }
        }
    })
}

/// Alle vorhandenen Regionen (id, Name, Ursprung) - für die Auswahl auf der Europa-Karte.
pub fn list() -> Vec<(String, String, f64, f64)> {
    let mut out = Vec::new();
    let Some(dir) = find_file("assets/regions") else {
        return out;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in entries.flatten() {
        let id = e.file_name().to_string_lossy().to_string();
        if let Ok(r) = Region::load(&id) {
            out.push((r.id, r.name, r.origin_lat, r.origin_lon));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}
