//! Tageszeit: Sonne, Mond, Himmel, Nebel, Umgebungslicht.
//!
//! Echter Sonnenstand aus Datum, Uhrzeit (MEZ/MESZ) und Position (NOAA-Naeherung,
//! Genauigkeit etwa 0.5 Grad). Datum = heutiges Datum des Rechners.
//!
//! Tasten: N = Tageszeit weiterschalten (Mittag, Sonnenuntergang, Nacht, Sonnenaufgang)
//!         T = Zeitraffer an/aus (1 Spielminute pro 0.5 s)
//! Umgebungsvariablen: MARITIM_UHRZEIT (z. B. "22" oder "18.5"), MARITIM_DATUM ("TT.MM.")

use bevy::pbr::DistanceFog;
use bevy::prelude::*;

use crate::geo;
use crate::ocean::smoothstep;

const TIMELAPSE: f32 = 120.0; // Spielsekunden pro Echtsekunde

#[derive(Resource)]
pub struct DayTime {
    /// gesetzliche Uhrzeit in Deutschland (MEZ bzw. MESZ)
    pub hour: f32,
    pub running: bool,
    /// Tag im Jahr (1 = 1. Januar)
    pub day_of_year: u32,
    pub year: i32,
}

/// Kalenderdatum aus Tagen seit 1.1.1970 (Algorithmus von H. Hinnant).
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = (yoe + era * 400 + i64::from(m <= 2)) as i32;
    (y, m, d)
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Tag im Jahr des letzten Sonntags eines Monats
fn last_sunday(year: i32, month: u32) -> u32 {
    let first_next = if month == 12 {
        days_from_civil(year + 1, 1, 1)
    } else {
        days_from_civil(year, month + 1, 1)
    };
    let last = first_next - 1;
    // 1.1.1970 war ein Donnerstag -> Wochentag 0 = Sonntag
    let weekday = (last + 4).rem_euclid(7);
    (last - weekday - days_from_civil(year, 1, 1) + 1) as u32
}

impl Default for DayTime {
    fn default() -> Self {
        let hour = std::env::var("MARITIM_UHRZEIT")
            .ok()
            .and_then(|v| v.replace(',', ".").parse::<f32>().ok())
            .map(|h| h.rem_euclid(24.0))
            .unwrap_or(12.0);
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let (mut year, mut month, mut day) = civil_from_days(secs.div_euclid(86_400));
        if let Ok(v) = std::env::var("MARITIM_DATUM") {
            let p: Vec<u32> = v.split('.').filter_map(|s| s.trim().parse().ok()).collect();
            if p.len() >= 2 && (1..=31).contains(&p[0]) && (1..=12).contains(&p[1]) {
                (day, month) = (p[0], p[1]);
                if let Some(y) = p.get(2) {
                    year = *y as i32;
                }
            }
        }
        let day_of_year = (days_from_civil(year, month, day) - days_from_civil(year, 1, 1) + 1) as u32;
        Self {
            hour,
            running: false,
            day_of_year,
            year,
        }
    }
}

impl DayTime {
    /// Abstand der gesetzlichen Zeit zu UTC (Sommerzeit: letzter Sonntag Maerz bis letzter Sonntag Oktober).
    pub fn utc_offset(&self) -> f32 {
        let start = last_sunday(self.year, 3);
        let end = last_sunday(self.year, 10);
        if self.day_of_year > start && self.day_of_year < end
            || (self.day_of_year == start && self.hour >= 3.0)
            || (self.day_of_year == end && self.hour < 3.0)
        {
            2.0
        } else {
            1.0
        }
    }

    /// Sonnenhoehe und Azimut (Grad, Azimut von Norden ueber Osten) fuer eine Uhrzeit.
    pub fn sun_at(&self, hour: f32) -> (f32, f32) {
        let (lat, lon) = geo::origin();
        let (lat, lon) = ((lat as f32).to_radians(), lon as f32);
        let utc = hour - self.utc_offset();
        let g = std::f32::consts::TAU / 365.0 * (self.day_of_year as f32 - 1.0 + (utc - 12.0) / 24.0);
        let eqtime = 229.18
            * (0.000075 + 0.001868 * g.cos() - 0.032077 * g.sin() - 0.014615 * (2.0 * g).cos()
                - 0.040849 * (2.0 * g).sin());
        let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos()
            + 0.000907 * (2.0 * g).sin()
            - 0.002697 * (3.0 * g).cos()
            + 0.00148 * (3.0 * g).sin();
        let true_solar_min = utc * 60.0 + eqtime + 4.0 * lon;
        let ha = (true_solar_min / 4.0 - 180.0).to_radians();
        let cos_zen = lat.sin() * decl.sin() + lat.cos() * decl.cos() * ha.cos();
        let el = 90.0 - cos_zen.clamp(-1.0, 1.0).acos().to_degrees();
        let az = (ha.sin().atan2(ha.cos() * lat.sin() - decl.tan() * lat.cos()).to_degrees() + 180.0).rem_euclid(360.0);
        (el, az)
    }

    /// Sonnenhoehe in Grad (negativ = unter dem Horizont).
    pub fn sun_elevation_deg(&self) -> f32 {
        self.sun_at(self.hour).0
    }

    /// Uhrzeit, zu der die Sonne den Horizont kreuzt (aufgehend oder untergehend).
    fn horizon_crossing(&self, rising: bool) -> Option<f32> {
        let mut prev = self.sun_at(0.0).0;
        let mut h = 0.05;
        while h <= 24.0 {
            let e = self.sun_at(h).0;
            if rising && prev < 0.0 && e >= 0.0 || !rising && prev >= 0.0 && e < 0.0 {
                return Some(h);
            }
            prev = e;
            h += 0.05;
        }
        None
    }

    /// Voreinstellungen fuer N: Mittag, kurz nach Sonnenuntergang, Nacht, kurz vor Sonnenaufgang
    fn presets(&self) -> [f32; 4] {
        let sunset = self.horizon_crossing(false).unwrap_or(18.0);
        let sunrise = self.horizon_crossing(true).unwrap_or(6.0);
        // Nacht = Mitte zwischen Sonnenuntergang und -aufgang (im Sommer sonst Daemmerung)
        let night = ((sunset + sunrise + 24.0) * 0.5).rem_euclid(24.0);
        [12.5, sunset + 0.25, night, sunrise - 0.3]
    }

    pub fn date_text(&self) -> String {
        let (_, m, d) = civil_from_days(days_from_civil(self.year, 1, 1) + i64::from(self.day_of_year) - 1);
        format!("{d:02}.{m:02}.")
    }

    /// Dunkel genug, dass Leuchtfeuer und Lichterfuehrung an sind.
    pub fn is_dark(&self) -> bool {
        self.sun_elevation_deg() < 3.0
    }

    pub fn phase_name(&self) -> &'static str {
        match self.sun_elevation_deg() {
            e if e >= 6.0 => "Tag",
            e if e >= -6.0 => "Daemmerung",
            _ => "Nacht",
        }
    }

    pub fn clock(&self) -> String {
        let h = self.hour.rem_euclid(24.0);
        format!(
            "{} {:02}:{:02}",
            self.date_text(),
            h.floor() as u32,
            ((h.fract()) * 60.0).floor() as u32
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: u32, m: u32) -> DayTime {
        let doy = (days_from_civil(2026, m, d) - days_from_civil(2026, 1, 1) + 1) as u32;
        DayTime {
            hour: 12.0,
            running: false,
            day_of_year: doy,
            year: 2026,
        }
    }

    #[test]
    fn kalender_hin_und_zurueck() {
        for days in [-1000i64, 0, 20_000, 20_782] {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
        // 25.11.2026 = Tag 329
        assert_eq!(day(25, 11).day_of_year, 329);
    }

    #[test]
    fn sonnenauf_und_untergang_kiel() {
        // Bekannte Werte Kiel (ohne Refraktion, +-15 min): 21.6. ca. 04:51 / 21:49, 25.11. ca. 08:12 / 15:59
        let s = day(21, 6);
        let up = s.horizon_crossing(true).unwrap();
        let down = s.horizon_crossing(false).unwrap();
        assert!((up - 4.85).abs() < 0.25, "Sommer Aufgang {up}");
        assert!((down - 21.82).abs() < 0.25, "Sommer Untergang {down}");
        let w = day(25, 11);
        assert!((w.horizon_crossing(true).unwrap() - 8.2).abs() < 0.25);
        assert!((w.horizon_crossing(false).unwrap() - 15.98).abs() < 0.25);
        // Sommerzeit-Umstellung 2026: 29.3. und 25.10.
        assert_eq!(day(21, 6).utc_offset(), 2.0);
        assert_eq!(day(25, 11).utc_offset(), 1.0);
    }
}

#[derive(Component)]
pub struct Sun;

/// Lichter, die nur bei Dunkelheit leuchten (z. B. Lichterfuehrung am Boot).
#[derive(Component)]
pub struct NavLight;

pub fn spawn_sun(mut commands: Commands) {
    // Schatten scharf und bis 2,5 km (Gebaeude/Baeume am Ufer). Laptop: Standard 2048 px / 1 km reichte
    // nicht fuer die Ferne, kostet hier ~4 x 4096^2 x 4 Byte = 256 MB Grafikspeicher (RTX 5060: genug).
    commands.insert_resource(bevy::pbr::DirectionalLightShadowMap { size: 4096 });
    commands.spawn((
        DirectionalLight {
            illuminance: 6_000.0,
            shadows_enabled: true,
            ..default()
        },
        bevy::pbr::CascadeShadowConfigBuilder {
            num_cascades: 4,
            minimum_distance: 0.1,
            first_cascade_far_bound: 25.0,
            maximum_distance: 2_500.0,
            overlap_proportion: 0.2,
        }
        .build(),
        Transform::from_xyz(-40.0, 60.0, 30.0).looking_at(Vec3::ZERO, Vec3::Y),
        Sun,
    ));
}

pub fn daytime_input(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, mut dt: ResMut<DayTime>) {
    if keys.just_pressed(KeyCode::KeyN) {
        // naechste Voreinstellung nach der aktuellen Uhrzeit
        let h = dt.hour.rem_euclid(24.0);
        let presets = dt.presets();
        let idx = presets
            .iter()
            .position(|p| (p - h).abs() < 0.05)
            .map(|i| (i + 1) % presets.len())
            .unwrap_or(0);
        dt.hour = presets[idx].rem_euclid(24.0);
    }
    if keys.just_pressed(KeyCode::KeyT) {
        dt.running = !dt.running;
    }
    if dt.running {
        dt.hour = (dt.hour + time.delta_secs() * TIMELAPSE / 3600.0).rem_euclid(24.0);
    }
}

fn sky_colour(el: f32) -> Vec3 {
    let day = Vec3::new(0.62, 0.74, 0.86);
    let dusk = Vec3::new(0.78, 0.52, 0.40);
    let night = Vec3::new(0.010, 0.016, 0.040);
    if el >= 10.0 {
        day
    } else if el >= 0.0 {
        dusk.lerp(day, el / 10.0)
    } else if el >= -8.0 {
        night.lerp(dusk, (el + 8.0) / 8.0)
    } else {
        night
    }
}

pub fn update_lighting(
    dt: Res<DayTime>,
    mut sun_q: Query<(&mut DirectionalLight, &mut Transform), With<Sun>>,
    mut clear: ResMut<ClearColor>,
    mut ambient: ResMut<AmbientLight>,
    mut fog_q: Query<&mut DistanceFog>,
    mut navs: Query<&mut Visibility, With<NavLight>>,
) {
    let (el, az_deg) = dt.sun_at(dt.hour);
    let az = az_deg.to_radians(); // Kompass: 0 = Nord, 90 = Ost

    if let Ok((mut light, mut tf)) = sun_q.single_mut() {
        // Ueber dem Horizont: Sonne. Darunter: Mond gegenueber, schwach und blaeulich.
        let (dir_el, dir_az, illum, colour) = if el > -3.0 {
            let warm = smoothstep(0.0, 20.0, el);
            let c = Vec3::new(1.0, 0.62, 0.38).lerp(Vec3::new(1.0, 0.97, 0.92), warm);
            (el.max(2.0), az, 6_000.0 * smoothstep(-3.0, 15.0, el) + 60.0, c)
        } else {
            // Mondlicht aus der echten Mondrichtung, Staerke nach Phase (sky.rs); Mond unter dem
            // Horizont: schwaches Himmelslicht von oben
            let (mel, maz) = crate::sky::moon_position(&dt);
            let lit = crate::sky::moon_illumination(&dt);
            if mel > 2.0 {
                (mel.max(8.0), maz.to_radians(), 40.0 + 160.0 * lit, Vec3::new(0.62, 0.72, 1.0))
            } else {
                (60.0, az + std::f32::consts::PI, 40.0, Vec3::new(0.55, 0.62, 0.9))
            }
        };
        let e = dir_el.to_radians();
        let to_light = Vec3::new(e.cos() * dir_az.sin(), e.sin(), -e.cos() * dir_az.cos());
        *tf = Transform::from_translation(to_light * 100.0).looking_at(Vec3::ZERO, Vec3::Y);
        light.illuminance = illum;
        light.color = Color::srgb(colour.x, colour.y, colour.z);
    }

    let sky = sky_colour(el);
    let sky_c = Color::srgb(sky.x, sky.y, sky.z);
    // Mit Atmosphaere zeichnet die Streuung den Himmel ueber den (schwarzen) Hintergrund
    clear.0 = if crate::camera::atmosphere_enabled() { Color::BLACK } else { sky_c };
    for mut fog in &mut fog_q {
        fog.color = sky_c;
    }

    let day = smoothstep(-8.0, 15.0, el);
    ambient.brightness = 25.0 + 475.0 * day;
    let amb = Vec3::new(0.45, 0.55, 0.85).lerp(Vec3::new(0.8, 0.88, 1.0), day);
    ambient.color = Color::srgb(amb.x, amb.y, amb.z);

    let want = if dt.is_dark() { Visibility::Inherited } else { Visibility::Hidden };
    for mut vis in &mut navs {
        vis.set_if_neq(want);
    }
}
