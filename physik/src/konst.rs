//! Physikalische Konstanten.

/// Normfallbeschleunigung (CGPM 1901), m/s²
pub const G: f64 = 9.80665;
/// Luftdichte bei 15 °C, 1013,25 hPa (ISA), kg/m³ – Isherwood/Blendermann rechnen mit 1,224
pub const RHO_LUFT: f64 = 1.225;
/// Knoten in m/s (exakt, 1852 m / 3600 s)
pub const KNOTEN: f64 = 1852.0 / 3600.0;
pub const PI: f64 = std::f64::consts::PI;

#[inline]
pub fn grad(x: f64) -> f64 { x.to_radians() }
#[inline]
pub fn sq(x: f64) -> f64 { x * x }
