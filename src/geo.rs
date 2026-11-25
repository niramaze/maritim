//! Geokoordinaten.
//!
//! Spielwelt: x = Osten, -z = Norden, y = oben (Meter).
//! Aktuell einfache lokale Projektion um einen Ursprung. Fuer ganz Europa
//! kommt spaeter ein "Floating Origin" mit Kacheln (f64-Weltkoordinaten) dazu.

/// Ursprung = Startpunkt: Kieler Foerde vor Holtenau.
pub const ORIGIN_LAT: f64 = 54.370;
pub const ORIGIN_LON: f64 = 10.165;

const EARTH_RADIUS: f64 = 6_371_000.0;

/// (Breite, Laenge) in Grad -> lokale Spielkoordinaten (x, z) in Metern.
pub fn latlon_to_local(lat: f64, lon: f64) -> (f32, f32) {
    let north = (lat - ORIGIN_LAT).to_radians() * EARTH_RADIUS;
    let east = (lon - ORIGIN_LON).to_radians() * EARTH_RADIUS * ORIGIN_LAT.to_radians().cos();
    (east as f32, -north as f32)
}

/// Lokale Spielkoordinaten (Meter) -> (Breite, Laenge) in Grad.
pub fn local_to_latlon(x: f32, z: f32) -> (f64, f64) {
    let north = -(z as f64);
    let east = x as f64;
    let lat = ORIGIN_LAT + (north / EARTH_RADIUS).to_degrees();
    let lon = ORIGIN_LON + (east / (EARTH_RADIUS * ORIGIN_LAT.to_radians().cos())).to_degrees();
    (lat, lon)
}

/// Formatiert eine Position seemaennisch, z. B. "54 28.200' N  010 15.000' E".
pub fn format_position(lat: f64, lon: f64) -> String {
    fn part(v: f64, pos: char, neg: char, deg_width: usize) -> String {
        let hemi = if v >= 0.0 { pos } else { neg };
        let v = v.abs();
        let deg = v.floor();
        let min = (v - deg) * 60.0;
        format!("{:0w$} {:06.3}' {}", deg as u32, min, hemi, w = deg_width)
    }
    format!("{}  {}", part(lat, 'N', 'S', 2), part(lon, 'E', 'W', 3))
}
