// Kenterfall der Linux-Sitzung (4.12.): Vollgas, ab t = 20 s Ruder +35 Grad, Wind 4,5 m/s aus 240 Grad; dazu alle Gleitboote
use maritim_physik::{schiff::*, wasser::*, konst::*};
fn main(){
 for id in ["motorboot_65","feuerloeschboot_16","lotsenboot_17","motoryacht_24","polizei_see_11","sportboot_mahagoni_68","sportboot_mahagoni_75","zollkreuzer_28"] {
  let p=std::fs::read_to_string(format!("../Bootsplaene/daten/{id}.txt")).unwrap();
  for ruder in [35f64, -35.] {
   let mut s=Schiff::aus_plan(&p,&Umgebung::default()).unwrap();
   let w=Umwelt{wind_u10:4.5,wind_aus:240f64.to_radians(),..Default::default()};
   let (mut pmin, mut pmax, mut vmax)=(0f64,0f64,0f64);
   for i in 0..9000 { let t=i as f64*0.01; let st=Steuer{hebel:((t-2.)*0.25).clamp(0.,1.),ruder:if t>=20. {ruder.to_radians()} else {0.},..Default::default()};
    s.schritt(0.01,&st,&w); vmax=vmax.max(s.zustand.u); if t>=20. { pmin=pmin.min(s.zustand.phi); pmax=pmax.max(s.zustand.phi);} }
   let z=&s.zustand; println!("{id:22} Ruder {ruder:4}: max {:5.1} kn, Ende {:5.1} kn r {:5.1} gr/s, Kraengung {:6.1}..{:6.1} Ende {:6.1} (innen = Vorzeichen Ruder) beta {:.0} Stoer {}", vmax/KNOTEN, z.u/KNOTEN, z.r.to_degrees(), pmin.to_degrees(), pmax.to_degrees(), z.phi.to_degrees(), s.aufkimmung.to_degrees(), s.stoerungen);
  }
 }
}
