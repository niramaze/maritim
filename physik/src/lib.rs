//! # Maritim – Schiffsphysik
//!
//! Eigenständige Bibliothek ohne Spiel-Abhängigkeiten. Alle Grössen in SI-Einheiten (m, kg, s, N, rad).
//!
//! ## Koordinatensysteme
//! * **Planrahmen** (Hydrostatik, Pläne): x ab Heck nach vorn, y nach Backbord, z nach oben ab Basis.
//! * **Körperrahmen** (Manövrieren, nach SNAME/Fossen): x nach vorn, y nach Steuerbord, z nach unten,
//!   Ursprung mittschiffs (L/2) auf der Wasserlinie. u, v, w Geschwindigkeiten; p, q, r Drehraten.
//!   Positive Ruderlage δ dreht das Schiff nach Steuerbord (r > 0), wie in der MMG-Standardmethode.
//! * **Erdrahmen** (NED): x Nord, y Ost, z unten; Kurs ψ von Nord im Uhrzeigersinn.
//!
//! ## Quellen (Auswahl, Details in den Modulen und in PHYSIK.md)
//! * Holtrop & Mennen (1982), Int. Shipbuilding Progress 29; Holtrop (1984), ISP 31 – Widerstand, Propulsion
//! * ITTC (1957) Reibungslinie; ITTC 7.5-04-01-01.1 (STAWAVE-1) – Zusatzwiderstand im Seegang
//! * Yasukawa & Yoshimura (2015), J. Mar. Sci. Technol. 20 – MMG-Standardmethode, KVLCC2-Daten
//! * Oosterveld & van Oossanen (1975), ISP 22 – Wageningen B-Serie K_T/K_Q
//! * Isherwood (1972), RINA 115; Blendermann (1994) – Windlasten (Tabellen nach Fossen, MSS-Toolbox, MIT)
//! * Clarke, Gedling & Hine (1983), RINA – lineare Manövrierbeiwerte
//! * Savitsky (1964), Marine Technology 1 – Gleitboote
//! * Lackenby (1963) – Flachwasser-Geschwindigkeitsverlust; Barrass (1979/2004), PIANC/ICORELS (1980) – Squat
//! * Minorsky (1959) – Kollisionsenergie; Hasselmann et al. (1973) – JONSWAP-Spektrum
//! * Fujii & Tsuda (1961) – Ruder-Auftriebsgradient

pub mod konst;
pub mod wasser;
pub mod geometrie;
pub mod hydrostatik;
pub mod seegang;
pub mod widerstand;
pub mod flachwasser;
pub mod wind;
pub mod propeller;
pub mod ruder;
pub mod manoever;
pub mod antrieb;
pub mod segel;
pub mod kollision;
pub mod schiff;
